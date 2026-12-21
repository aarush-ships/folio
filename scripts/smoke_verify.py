#!/usr/bin/env python3
"""Structural, hygiene and bundle-budget smoke verifier for Folio.

Runs in pure Python 3.11 stdlib:
1. Verifies repository layout and Cargo.toml invariants (std-only core, lean CLI,
   Rust-only UI, standalone Tauri shell).
2. Verifies zero .unwrap(), .expect(), panic!, todo!, unimplemented! or unsafe in
   production Rust across every crate.
3. Verifies the app source is 100% Rust: no TypeScript/JavaScript sources in the repo.
4. When crates/folio-ui/dist exists (after `trunk build`), verifies the static bundle
   has no third-party origins, ships the CSP headers, and stays far under 25 MiB.
"""
from __future__ import annotations

import json
import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

REQUIRED_FILES = [
    "Cargo.toml",
    "LICENSE",
    "README.md",
    "llms.txt",
    ".github/workflows/ci.yml",
    ".github/workflows/pages.yml",
    ".github/workflows/release.yml",
    "crates/folio-core/Cargo.toml",
    "crates/folio-core/src/lib.rs",
    "crates/folio-core/src/lexer.rs",
    "crates/folio-core/src/parser.rs",
    "crates/folio-core/src/stream.rs",
    "crates/folio-core/src/redact.rs",
    "crates/folio-core/src/report.rs",
    "crates/folio-core/src/fixtures.rs",
    "crates/folio-core/src/sha256.rs",
    "crates/folio-cli/Cargo.toml",
    "crates/folio-cli/src/main.rs",
    "crates/folio-ui/Cargo.toml",
    "crates/folio-ui/Trunk.toml",
    "crates/folio-ui/index.html",
    "crates/folio-ui/style/input.css",
    "crates/folio-ui/src/main.rs",
    "crates/folio-ui/src/components/workbench.rs",
    "crates/folio-ui/assets/_headers",
    "crates/folio-desktop/Cargo.toml",
    "crates/folio-desktop/tauri.conf.json",
    "crates/folio-desktop/src/lib.rs",
    "crates/folio-desktop/capabilities/default.json",
    "crates/folio-desktop/icons/icon.png",
    "docs/deployment-guide.md",
    "deploy/cloudflare/_headers",
    "deploy/vercel.json",
    "deploy/netlify.toml",
]

FORBIDDEN_SOURCE_SUFFIXES = {".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs"}
SKIP_DIRS = {"target", "dist", "gen", ".git", "node_modules"}
BUNDLE_LIMIT = 25 * 1024 * 1024


def fail(msg: str) -> None:
    print(f"[FAIL] {msg}", file=sys.stderr)
    sys.exit(1)


def check_layout() -> None:
    for rel in REQUIRED_FILES:
        if not (ROOT / rel).exists():
            fail(f"Missing required file: {rel}")
    print(f"[PASS] Layout check ({len(REQUIRED_FILES)} required files present)")


def load_toml(rel: str) -> dict:
    return tomllib.loads((ROOT / rel).read_text(encoding="utf-8"))


def check_cargo_invariants() -> None:
    ws = load_toml("Cargo.toml").get("workspace", {})
    members = set(ws.get("members", []))
    for crate in ("crates/folio-core", "crates/folio-cli", "crates/folio-ui"):
        if crate not in members:
            fail(f"Workspace must include {crate}")
    if "crates/folio-desktop" not in ws.get("exclude", []):
        fail("crates/folio-desktop must stay excluded (it needs WebKitGTK / platform SDKs)")

    core = load_toml("crates/folio-core/Cargo.toml")
    for key in ("dependencies", "dev-dependencies", "build-dependencies", "target"):
        if core.get(key):
            fail(f"folio-core must be std-only, found [{key}]: {core[key]}")

    cli_deps = set(load_toml("crates/folio-cli/Cargo.toml").get("dependencies", {}))
    if cli_deps != {"folio-core"}:
        fail(f"folio-cli must depend only on folio-core, found: {cli_deps}")

    ui_deps = set(load_toml("crates/folio-ui/Cargo.toml").get("dependencies", {}))
    if "folio-core" not in ui_deps or "leptos" not in ui_deps:
        fail(f"folio-ui must run folio-core through Leptos, found: {ui_deps}")

    desktop = load_toml("crates/folio-desktop/Cargo.toml")
    if "workspace" not in desktop:
        fail("crates/folio-desktop/Cargo.toml must declare its own [workspace]")
    conf = json.loads((ROOT / "crates/folio-desktop/tauri.conf.json").read_text(encoding="utf-8"))
    if conf.get("build", {}).get("frontendDist") != "../folio-ui/dist":
        fail("Tauri frontendDist must point at the Rust UI bundle ../folio-ui/dist")
    print("[PASS] Cargo.toml invariants (core std-only, cli, Rust UI, standalone Tauri shell)")


def check_rust_only_sources() -> None:
    offenders = []
    for path in ROOT.rglob("*"):
        if any(part in SKIP_DIRS for part in path.relative_to(ROOT).parts):
            continue
        if path.is_file() and path.suffix in FORBIDDEN_SOURCE_SUFFIXES:
            offenders.append(str(path.relative_to(ROOT)))
    if offenders:
        fail(f"Non-Rust app sources found: {offenders}")
    print("[PASS] Rust-only sources (0 TypeScript/JavaScript files)")


def check_bundle() -> None:
    dist = ROOT / "crates/folio-ui/dist"
    if not dist.is_dir():
        print("[SKIP] crates/folio-ui/dist not built (run `trunk build --release` to check the bundle)")
        return
    files = [p for p in dist.rglob("*") if p.is_file()]
    total = sum(p.stat().st_size for p in files)
    if total >= BUNDLE_LIMIT:
        fail(f"Static bundle is {total:,} bytes, over the 25 MiB Cloudflare Pages budget")
    if not any(p.suffix == ".wasm" for p in files):
        fail("Static bundle has no .wasm file")
    html = (dist / "index.html").read_text(encoding="utf-8")
    for origin in ("fonts.googleapis.com", "fonts.gstatic.com", "cdn.", "unpkg.com"):
        if origin in html:
            fail(f"index.html references third-party origin: {origin}")
    headers = (dist / "_headers").read_text(encoding="utf-8")
    if "wasm-unsafe-eval" not in headers or "connect-src 'self'" not in headers:
        fail("_headers CSP must allow WebAssembly and restrict connect-src to 'self'")
    print(f"[PASS] Static bundle ({len(files)} files, {total:,} bytes, no third-party origins)")


def strip_cfg_test_blocks(src: str) -> str:
    """Remove #[cfg(test)] mod ... { ... } blocks using brace counting."""
    out_parts: list[str] = []
    idx = 0
    pat = re.compile(r"#\s*\[\s*cfg\s*\(\s*test\s*\)\s*\]")
    while idx < len(src):
        m = pat.search(src, idx)
        if not m:
            out_parts.append(src[idx:])
            break
        out_parts.append(src[idx : m.start()])
        brace = src.find("{", m.end())
        if brace < 0:
            break
        depth = 0
        j = brace
        while j < len(src):
            if src[j] == "{":
                depth += 1
            elif src[j] == "}":
                depth -= 1
                if depth == 0:
                    j += 1
                    break
            j += 1
        idx = j
    return "".join(out_parts)


def check_rust_production_hygiene() -> None:
    # Cargo integration tests (crates/*/tests/) are test-only code, like #[cfg(test)] blocks.
    rs_files = sorted(
        rs for rs in (ROOT / "crates").rglob("*.rs") if "tests" not in rs.relative_to(ROOT).parts[2:3]
    )
    forbidden = re.compile(
        r"\.(?:unwrap|expect)\s*\(|\b(?:panic|todo|unimplemented|unreachable)!\s*\(|\bunsafe\b"
    )
    for rs in rs_files:
        prod = strip_cfg_test_blocks(rs.read_text(encoding="utf-8"))
        for lineno, line in enumerate(prod.splitlines(), start=1):
            stripped = line.strip()
            if stripped.startswith("//"):
                continue
            code = re.sub(r'"(?:\\.|[^"\\])*"', '""', stripped)
            if forbidden.search(code):
                fail(f"Forbidden Rust panic/unsafe pattern in {rs.relative_to(ROOT)}:{lineno}: {stripped}")
    print(f"[PASS] Rust production hygiene ({len(rs_files)} .rs files, 0 unwrap/expect/panic/unsafe)")


def main() -> None:
    check_layout()
    check_cargo_invariants()
    check_rust_production_hygiene()
    check_rust_only_sources()
    check_bundle()
    print("ALL SMOKE CHECKS PASSED.")


if __name__ == "__main__":
    main()
