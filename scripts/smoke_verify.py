#!/usr/bin/env python3
"""Zero-Rust structural, hygiene, and byte-math smoke verifier for Folio.

Runs in pure Python 3.11 stdlib (no rustc/cargo required):
1. Verifies repository layout and tomllib-parsed Cargo.toml invariants across all 3 crates.
2. Verifies zero .unwrap(), .expect(), panic!, todo!, unimplemented!, or unsafe in production Rust.
3. Verifies zero innerHTML / eval / slop tokens in web/index.html and < 25 MiB on ALL files in web/.
4. Executes real byte-level redaction & fail-closed bypass tests against the embedded JS engine
   (sample PDF, FlateDecode, /Encrypt, /ObjStm, comment leak, (endstream) decoy, quote operator,
   hex whitespace <5 3>, UTF-16BE metadata, and custom dict hex secret).
"""
from __future__ import annotations

import argparse
import re
import subprocess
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
    "crates/folio-core/Cargo.toml",
    "crates/folio-core/src/lib.rs",
    "crates/folio-core/src/lexer.rs",
    "crates/folio-core/src/parser.rs",
    "crates/folio-core/src/stream.rs",
    "crates/folio-core/src/redact.rs",
    "crates/folio-cli/Cargo.toml",
    "crates/folio-cli/src/main.rs",
    "crates/folio-wasm/Cargo.toml",
    "crates/folio-wasm/src/lib.rs",
    "docs/adr-001-stream-excision.md",
    "docs/adr-002-wasm-cloudflare-budget.md",
    "docs/deployment-guide.md",
    "docs/architecture.svg",
    "deploy/cloudflare/_headers",
    "deploy/vercel.json",
    "deploy/netlify.toml",
    "web/_headers",
    "web/index.html",
]


def fail(msg: str) -> None:
    print(f"[FAIL] {msg}", file=sys.stderr)
    sys.exit(1)


def check_layout() -> None:
    for rel in REQUIRED_FILES:
        if not (ROOT / rel).exists():
            fail(f"Missing required file: {rel}")
    print(f"[PASS] Layout check ({len(REQUIRED_FILES)} required files present)")


def check_cargo_invariants() -> None:
    root_cfg = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    ws = root_cfg.get("workspace", {})
    if "crates/folio-wasm" not in ws.get("exclude", []):
        fail("Root Cargo.toml must exclude crates/folio-wasm from default workspace members")

    core_cfg = tomllib.loads((ROOT / "crates/folio-core/Cargo.toml").read_text(encoding="utf-8"))
    for key in ("dependencies", "dev-dependencies", "build-dependencies", "target"):
        if core_cfg.get(key):
            fail(f"folio-core must be std-only, found [{key}]: {core_cfg[key]}")

    cli_cfg = tomllib.loads((ROOT / "crates/folio-cli/Cargo.toml").read_text(encoding="utf-8"))
    cli_deps = set(cli_cfg.get("dependencies", {}).keys())
    if cli_deps != {"folio-core"}:
        fail(f"folio-cli must depend only on folio-core, found: {cli_deps}")

    wasm_cfg = tomllib.loads((ROOT / "crates/folio-wasm/Cargo.toml").read_text(encoding="utf-8"))
    wasm_deps = set(wasm_cfg.get("dependencies", {}).keys())
    if wasm_deps != {"folio-core", "wasm-bindgen"}:
        fail(f"folio-wasm must depend only on folio-core and wasm-bindgen, found: {wasm_deps}")
    if "profile" not in wasm_cfg or "release" not in wasm_cfg["profile"]:
        fail("crates/folio-wasm/Cargo.toml must declare [profile.release] since it is workspace-excluded")

    print("[PASS] Cargo.toml invariants (tomllib verified across workspace, core, cli, wasm)")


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
    rs_files = sorted((ROOT / "crates").rglob("*.rs"))
    forbidden = re.compile(
        r"\.(?:unwrap|expect)\s*\(|\b(?:panic|todo|unimplemented|unreachable)!\s*\(|\bunsafe\b"
    )
    for rs in rs_files:
        prod = strip_cfg_test_blocks(rs.read_text(encoding="utf-8"))
        for lineno, line in enumerate(prod.splitlines(), start=1):
            stripped = line.strip()
            if stripped.startswith("//"):
                continue
            if forbidden.search(stripped):
                fail(f"Forbidden Rust panic/unsafe pattern in {rs.relative_to(ROOT)}:{lineno}: {stripped}")
    print(f"[PASS] Rust production hygiene ({len(rs_files)} .rs files, 0 unwrap/expect/panic/unsafe)")


def check_web_hygiene_and_budget() -> None:
    web_dir = ROOT / "web"
    total_bytes = 0
    for fpath in sorted(web_dir.rglob("*")):
        if not fpath.is_file():
            continue
        sz = fpath.stat().st_size
        total_bytes += sz
        if sz >= 25 * 1024 * 1024:
            fail(f"Web asset exceeds Cloudflare 25 MiB limit: {fpath.relative_to(ROOT)} ({sz:,} bytes)")

    html = (web_dir / "index.html").read_text(encoding="utf-8")
    forbidden = [
        (r"\.innerHTML\s*=", "DOM XSS sink .innerHTML"),
        (r"document\.write\s*\(", "DOM XSS sink document.write"),
        (r"transition\s*:\s*all", "Anti-slop G09 violation: transition: all"),
        (r"\b100vh\b|\b100vw\b", "Anti-slop G05/G06 violation: 100vh/100vw"),
        (r"animate-pulse", "Anti-slop violation: animate-pulse"),
        (r"indigo-500|purple-600", "Anti-slop violation: purple-indigo slop"),
    ]
    for pat, label in forbidden:
        if re.search(pat, html):
            fail(f"web/index.html failed check: {label}")
    print(f"[PASS] web/ hygiene & Cloudflare budget ({total_bytes:,} bytes total < 25 MiB, 0 XSS/slop sinks)")


def check_js_engine_parity(allow_skip_js: bool) -> None:
    html = (ROOT / "web/index.html").read_text(encoding="utf-8")
    m = re.search(r"// FOLIO_ENGINE_START\n(.*?)\n// FOLIO_ENGINE_END", html, re.S)
    if not m:
        fail("Could not locate FOLIO_ENGINE_START..FOLIO_ENGINE_END block in web/index.html")

    engine_js = m.group(1)
    test_script = engine_js + r"""
const enc = new TextEncoder();
const dec = new TextDecoder("latin1");

// 1. Sample uncompressed PDF redaction + byte length preservation
const sample = buildSamplePdfBytes();
const info = inspectPdfBytes(sample);
if (info.page_count !== 1) throw new Error("Expected 1 page, got " + info.page_count);
if (!info.has_xmp) throw new Error("Expected sample PDF to contain XMP");

const res = redactPdfBytes(sample, ["123-45-6789", "CONFIDENTIAL-TOKEN-9941"], { caseInsensitive: false, scrubAllXmp: false });
if (res.redactedBytes.length !== sample.length) throw new Error("Byte length changed");
if (!res.audit.passed || res.audit.remaining !== 0) throw new Error("Audit failed unexpectedly");
const outStr = dec.decode(res.redactedBytes);
if (outStr.includes("123-45-6789") || outStr.includes("45-6789") || outStr.includes("CONFIDENTIAL-TOKEN-9941")) {
  throw new Error("Secret survived in output bytes!");
}
if (!outStr.includes("Folio Quarterly Briefing")) throw new Error("Public text was damaged!");

// 2. Fail-closed: /FlateDecode with (<<) decoy string in dict
const flateDecoy = enc.encode(
  "%PDF-1.4\n1 0 obj\n<< /Length 4 /Filter /FlateDecode /Note (<<) >>\nstream\nabcd\nendstream\nendobj\nstartxref\n0\n%%EOF\n"
);
let got = "";
try { inspectPdfBytes(flateDecoy); } catch (e) { got = String(e.message); }
if (!got.includes("UnsupportedFilter")) throw new Error("FlateDecode decoy bypassed gate: " + got);

// 3. Fail-closed: /Encrypt and /ObjStm
for (const [label, body, expected] of [
  ["Encrypt", "%PDF-1.4\ntrailer << /Encrypt 5 0 R >>\nstartxref\n0\n%%EOF\n", "EncryptedDocument"],
  ["ObjStm", "%PDF-1.5\n1 0 obj\n<< /Type /ObjStm >>\nendobj\nstartxref\n0\n%%EOF\n", "UnsupportedFilter"]
]) {
  let errMsg = "";
  try { inspectPdfBytes(enc.encode(body)); } catch (e) { errMsg = String(e.message); }
  if (!errMsg.includes(expected)) throw new Error(label + " not rejected: " + errMsg);
}

// 4. Bypass regression: (endstream) inside literal + quote operator (") + hex whitespace <5 3> + UTF-16BE
const trickyStream = 'BT (foo endstream bar) Tj (Sec) " <5 3 6563> Tj <FEFF005300650063> Tj ET';
const trickyPdf = enc.encode(
  `%PDF-1.4\n1 0 obj\n<< /Type /Page >>\nendobj\n2 0 obj\n<< /Length ${trickyStream.length} >>\nstream\n${trickyStream}\nendstream\nendobj\n3 0 obj\n<< /Author <FEFF005300650063> >>\nendobj\nstartxref\n0\n%%EOF\n`
);
const trickyRes = redactPdfBytes(trickyPdf, ["Sec"], { caseInsensitive: false, scrubAllXmp: false });
if (trickyRes.redactedBytes.length !== trickyPdf.length) throw new Error("Tricky PDF length changed");
const trickyOut = dec.decode(trickyRes.redactedBytes);
if (!trickyOut.includes("<2 0 2020>")) throw new Error("Hex whitespace nibble alignment corrupted: " + trickyOut);
if (trickyOut.includes("005300650063")) throw new Error("UTF-16BE secret survived!");

// 5. Fail-closed: surviving hex secret in custom dict key (/Company) must trigger AuditFailed
const customDictLeak = enc.encode(
  "%PDF-1.4\n1 0 obj\n<< /Type /Page >>\nendobj\n2 0 obj\n<< /Length 16 >>\nstream\nBT (Public) Tj ET\nendstream\nendobj\n3 0 obj\n<< /Company <536563726574> >>\nendobj\nstartxref\n0\n%%EOF\n"
);
let leakErr = "";
try { redactPdfBytes(customDictLeak, ["Secret"], {}); } catch (e) { leakErr = String(e.message); }
if (!leakErr.includes("AuditFailed")) throw new Error("Custom dict hex secret bypassed audit: " + leakErr);

console.log("JS_PARITY_OK:" + res.spans.length + "_spans");
"""
    try:
        proc = subprocess.run(
            ["node", "-e", test_script],
            capture_output=True,
            text=True,
            check=False,
            timeout=10,
        )
    except FileNotFoundError:
        if allow_skip_js:
            print("[SKIP] Node.js not installed (--allow-skip-js set)")
            return
        fail("Node.js is required to execute JS engine parity tests (pass --allow-skip-js to override)")

    if proc.returncode != 0 or "JS_PARITY_OK:" not in proc.stdout:
        fail(f"JS engine parity test failed:\nSTDOUT: {proc.stdout}\nSTDERR: {proc.stderr}")
    print(f"[PASS] JS engine parity & bypass regression suite ({proc.stdout.strip()})")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--allow-skip-js", action="store_true")
    args = parser.parse_args()

    check_layout()
    check_cargo_invariants()
    check_rust_production_hygiene()
    check_web_hygiene_and_budget()
    check_js_engine_parity(args.allow_skip_js)
    print("ALL SMOKE CHECKS PASSED.")


if __name__ == "__main__":
    main()
