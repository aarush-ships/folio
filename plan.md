# Folio (`aarush-ships/folio`) — Master Architecture, Design & Red-Team Plan

**Product:** Folio — a quiet, zero-upload PDF viewer and byte-verified redactor built in pure Rust (`std`-only core) with a native CLI, a `wasm-bindgen` browser bridge, and a static zero-dependency web workbench deployable to Cloudflare Pages (\$0 free tier) and other static hosts.

**Core Product Invariant:** Never draw a cosmetic black box over live PDF text. Excise matching secrets deterministically from PDF content streams (`Tj`/`TJ` operators), Info dictionary metadata (`/Title`, `/Author`, `/Subject`, `/Keywords`, `/Creator`, `/Producer`), and embedded XMP packets (`<xmp>`, `<x:xmpmeta`, `<?xpacket`) using equal-length ASCII space substitution (preserving xref byte offsets and stream `/Length` values), then run a mandatory post-redaction byte audit that fails closed (`AuditFailed { remaining }` or `UnsupportedFilter`) on any surviving match or unsupported stream filter.

---

## 1. Skill Orchestration Matrix

Every phase of Folio is governed by a dedicated skill so architecture, code hygiene, visual craft, adversarial security testing, and multi-platform packaging stay disciplined without overlap.

| Phase | Active Skills | Exact Responsibility in Folio |
| :--- | :--- | :--- |
| **Phase 1: Plan & Architecture** | `work-os`, `code-craft` | Lock invariants, trust boundaries, 4 GB RAM / zero-Docker limits, crate dependency graph, shared helper registry, and CLI/WASM contracts before writing code. |
| **Phase 2: Core Rust & WASM Build** | `code-craft`, `work-os`, `agent-swarm` | Build `folio-core` (`std`-only), `folio-cli`, and `folio-wasm` with zero `.unwrap()`/`.expect()` on untrusted input, cyclomatic complexity `<= 10`, reuse-first helpers in `lib.rs`, and mutation-grade unit tests. |
| **Phase 3: Web Workbench UI** | `design-ui`, `anti-slop`, `web-app-generation` | Build `web/index.html` under `OPERATE` mode, Hallmark 16-Gate Hard Floor (`G01`–`G16`), 1st/2nd-order AI slop quarantine, OKLCH 60-30-10 tokens, 6-state controls, and zero placebo UI. |
| **Phase 4: Multi-Round Red-Team Blitz** | `red-team`, `agent-swarm` | Execute 2–3 adversarial rounds across 5–15 parallel subagents + offline SAST (`redteam_static_scan.py --tier 3`). Pass gate: score `>= 92/100`, `0 Critical`, `0 High`. |
| **Phase 5: Verification & Diagrams** | `code-craft`, `diagram-design`, `flow-diagram` | Run `scripts/smoke_verify.py` (zero-Rust structural + byte-math verification), CI lint/test specs, and generate clean editorial SVG architecture diagrams for `docs/`. |
| **Phase 6: Multi-Platform Packaging** | `app-shipper` | Debloat audit, deterministic `folio.zip` (strictly excluding `instruction.md`), external `instruction.md` for local agents (Antigravity / OpenCode / Crush), Cloudflare/GitHub/Vercel/Netlify deploy configs, and OSS launch kit. |
| **Optional Post-v1 Launch** | `idea-grill`, `deep-research`, `pdf-studio`, `video-studio` | Optional post-v1 positioning stress-test, PDF 2.0/FlateDecode v2 roadmap research, printable PDF spec sheet, and 9:16 launch reel (kept strictly out of v1 core scope). |

---

## 2. Hard Constraints & Hardware Guardrails

- **Local Workstation Envelope:** Windows 64-bit, Intel Core i3-1005G1, 4 GB RAM, zero Docker. Local builds and web workbench must stay lightweight (`< 150 MB` RAM) with zero background daemons or `node_modules` bloat.
- **Crate Dependency Ceiling:**
  - `crates/folio-core`: Rust 2021, **`std` ONLY** (zero external crates).
  - `crates/folio-cli`: Depends only on `folio-core` (zero extra crates; parse CLI args via `std::env::args`).
  - `crates/folio-wasm`: Depends only on `folio-core` and `wasm-bindgen = "0.2"`. Explicitly excluded from default `[workspace].members` so `cargo test --workspace` succeeds without `wasm32-unknown-unknown` installed locally.
- **Hosting Budget (\$0 Free Tier):** Static `web/index.html` + compiled `.wasm` on Cloudflare Pages (unlimited bandwidth, every single asset `< 25 MiB`; target `< 250 KiB` total).
- **CI Pipeline (`.github/workflows/ci.yml`):** Runs `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and `cargo build --workspace --release` on `ubuntu-latest`.

---

## 3. Repository Layout

```text
folio/
├── Cargo.toml                            # Workspace manifest (folio-wasm excluded from default members)
├── LICENSE                               # MIT, Copyright (c) 2026 Aarush Gupta
├── README.md                             # Problem hook, 30s quickstart, honest "Where v1 Stops"
├── llms.txt                              # Machine-readable project summary for AI coding assistants
├── plan.md                               # This architecture, design, and verification plan
├── .github/
│   └── workflows/
│       ├── ci.yml                        # fmt, clippy -D warnings, test, release build
│       └── pages.yml                     # Optional GitHub Pages static deployment workflow
├── crates/
│   ├── folio-core/
│   │   ├── Cargo.toml                    # Zero dependencies (std-only)
│   │   └── src/
│   │       ├── lib.rs                    # Public API + FolioError + shared helpers
│   │       ├── lexer.rs                  # Byte-level PDF tokenizer (strings, hex, names, arrays, dicts)
│   │       ├── parser.rs                 # Header, xref/startxref, indirect objects, Info dict, page count
│   │       ├── stream.rs                 # Stream boundary detection, filter check, Tj/TJ extraction
│   │       └── redact.rs                 # Equal-length excision, Info/XMP scrub, fail-closed byte audit
│   ├── folio-cli/
│   │   ├── Cargo.toml                    # Depends only on folio-core
│   │   └── src/main.rs                   # inspect | redact | audit (exit codes 0, 1, 2)
│   └── folio-wasm/
│       ├── Cargo.toml                    # folio-core + wasm-bindgen = "0.2"
│       └── src/lib.rs                    # inspect_pdf_json, redact_pdf_bytes, audit_pdf_json
├── docs/
│   ├── adr-001-stream-excision.md        # Equal-length in-place byte excision & fail-closed invariant
│   ├── adr-002-wasm-cloudflare-budget.md # WASM size budget, zero-upload privacy, $0 Cloudflare hosting
│   └── deployment-guide.md               # Cloudflare Pages, GitHub Pages, Netlify, Vercel, Offline local
├── scripts/
│   └── smoke_verify.py                   # Zero-Rust structural + byte-math smoke check
├── deploy/
│   ├── cloudflare/_headers               # Strict CSP, COOP/COEP, X-Content-Type-Options, Referrer-Policy
│   ├── vercel.json                       # Static headers & routing for Vercel
│   └── netlify.toml                      # Static headers & publish dir for Netlify
└── web/
    └── index.html                        # Self-contained interactive PDF viewer & redaction workbench
```

---

## 4. Core Engine Architecture & Contracts (`crates/folio-core`)

### 4.1 Shared Helpers & Error Registry (`lib.rs`)
To enforce `code-craft` reuse-first discipline, all shared primitives live in `crates/folio-core/src/lib.rs` and are imported across `lexer.rs`, `parser.rs`, `stream.rs`, and `redact.rs`:

- `FolioError` (typed enum implementing `Display` and `std::error::Error`):
  - `InvalidHeader` — missing or malformed `%PDF-x.y` header.
  - `MissingStartXref` — missing `startxref` or `%%EOF` trailer anchor.
  - `MalformedObject { offset: usize, detail: &'static str }` — truncated or invalid indirect object/dictionary.
  - `UnsupportedFilter { filter: String }` — encounter of `/FlateDecode`, `/LZWDecode`, `/ASCII85Decode`, `/ASCIIHexDecode`, `/Crypt`, or `/ObjStm` (fail-closed, never silently skip).
  - `EncryptedDocument` — `/Encrypt` dictionary detected in trailer (fail-closed).
  - `EmptyPattern` — empty or whitespace-only redaction target rejected before mutation.
  - `AuditFailed { remaining: usize }` — post-redaction raw byte + decoded stream re-scan found surviving occurrences.
  - `Io(std::io::Error)` — CLI file read/write error wrapper.
- Shared byte-slice utilities:
  - `find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize>`
  - `find_subslice_ci(haystack: &[u8], needle: &[u8]) -> Option<usize>`
  - `parse_ascii_int(bytes: &[u8]) -> Option<i64>`

### 4.2 Deterministic Excision & Audit Pipeline
1. **Structural Validation (`parser.rs`):** Verify `%PDF-` header within the first 1024 bytes, locate `startxref`, reject `/Encrypt` and `/ObjStm`, count `/Type /Page` objects (excluding `/Type /Pages`), and locate indirect objects and Info metadata keys.
2. **Stream & Filter Gate (`stream.rs`):** For every `stream ... endstream` block, parse the enclosing dictionary's `/Filter` entry. If any unsupported filter is present, return `Err(FolioError::UnsupportedFilter { filter })` immediately. Extract literal strings inside `Tj` and `TJ` operators while tracking exact byte spans in the original buffer.
3. **Byte-Preserving Excision (`redact.rs`):**
   - Overwrite every matching secret span inside `Tj` / `TJ` literal strings (handling PDF escape sequences `\(`, `\)`, `\\`) with equal-length ASCII space bytes (`0x20`).
   - Overwrite matching values in Info metadata keys (`/Title`, `/Author`, `/Subject`, `/Keywords`, `/Creator`, `/Producer`) with equal-length ASCII spaces.
   - Locate and zero/space-fill embedded XMP metadata packets (`<xmp`, `<x:xmpmeta`, `<?xpacket` through closing tag `</x:xmpmeta>` / `<?xpacket end=...?>`) with equal-length ASCII spaces so `xref` byte offsets and `/Length` integers remain 100% valid without rewriting the xref table.
4. **Fail-Closed Byte Audit (`redact.rs`):** Re-scan the entire output byte buffer (case-sensitive or case-insensitive per option, plus literal-unescaped stream view) for every target pattern. If `remaining > 0`, return `Err(FolioError::AuditFailed { remaining })` and never emit a false pass.

### 4.3 Honest "Where v1 Stops"
Folio v1 explicitly rejects (fail-closed) rather than silently passing:
- Compressed content streams (`/FlateDecode`, `/LZWDecode`, `/ASCII85Decode`, `/ASCIIHexDecode`) — planned for v2.
- Encrypted PDFs (`/Encrypt`) and PDF 1.5+ compressed Object Streams (`/ObjStm`).
- Rasterized/scanned image text (OCR) and custom CID/ToUnicode CMap glyph remappings where characters do not appear as ASCII/WinAnsi literals.
- Secrets split across multiple `TJ` kerning array fragments (e.g., `[(Se) -15 (cret)] TJ`) — **red-team priority**: v1 will explicitly detect split-`TJ` sequences during audit and either excise across array spans or fail closed with `AuditFailed`.

### 4.4 CLI & WASM Contracts
- **CLI (`folio-cli`) Commands & Exit Codes:**
  - `folio inspect <file.pdf>` — prints JSON/summary with PDF version, page count, stream filter status, Info keys, XMP presence, and extracted text preview.
  - `folio redact <in.pdf> <out.pdf> --pattern <secret> [--pattern <secret>...] [--case-insensitive]` — writes byte-verified redacted PDF only if audit passes; removes/avoids partial output on failure.
  - `folio audit <file.pdf> --pattern <secret> [--pattern <secret>...]` — scans raw bytes, decoded `Tj`/`TJ` strings, Info keys, and XMP packets.
  - **Exit Codes:** `0` = verified pass (0 remaining matches), `1` = audit/redaction failed (`AuditFailed` or unsupported filter), `2` = CLI usage, IO, or malformed PDF error.
- **WASM (`folio-wasm`) Exports:**
  - `inspect_pdf_json(bytes: &[u8]) -> Result<String, JsValue>`
  - `redact_pdf_bytes(bytes: &[u8], patterns_json: &str, case_insensitive: bool) -> Result<Vec<u8>, JsValue>`
  - `audit_pdf_json(bytes: &[u8], patterns_json: &str, case_insensitive: bool) -> Result<String, JsValue>`

---

## 5. `design-ui` & `anti-slop` Specification (`web/index.html`)

### 5.1 Pre-Code Design Read (Locked Contract)
```text
MODE:      OPERATE (Task-first zero-upload PDF inspection & byte-redaction workbench; zero marketing hero)
PALETTE:   Gallery Stone (Light: --bg #F7F7F5, --surface #FFFFFF, --ink #141518, --muted #525660, --accent #1D4ED8, --border #DCDFE4)
           + Obsidian Terminal (Dark: --bg #0E1117, --surface #161B22, --elevated #1F2631, --ink #E6EDF3, --muted #8B949E, --accent #F97316, --border #2D333B)
TYPE:      Bricolage Grotesque (600/700 display) + Instrument Sans (400/500 UI) + JetBrains Mono (hex/offsets/audit) | Scale 1.150 | Offline system-font fallbacks
HIERARCHY: Focal point = Split PDF Document & Byte-Audit Inspector; Single Primary CTA = "Redact & Verify Bytes"
DIALS:     ENERGY=1 (Quiet) | RHYTHM=2 (Compact 4/8px grid) | MOTION=1 (Functional 140ms state transitions, 0 scroll reveals)
WAIVERS:   None (Full Hallmark 16-Gate Hard Floor enforced)
```

### 5.2 Hallmark 16-Gate Hard Floor & Anti-Slop Enforcement
- **G01–G03 (Tokens & Contrast):** 100% `:root` CSS variables (zero raw hexes in component rules); no pure `#000000`/`#FFFFFF` ink on digital surfaces; body contrast `>= 7:1` (AAA target), controls/focus rings `>= 3:1`.
- **G04–G06 (Targets, Overflow, Viewport):** `44x44px` interactive controls (`>= 16px` mobile inputs), `overflow-x: clip`, `minmax(0, 1fr)`, `min-width: 0`, `100dvh` workspace shell (never `100vh` or `100vw`).
- **G07–G09 (Focus, 6-State Controls, GPU Motion):** Instant `2px` `:focus-visible` outline (`outline-offset: 2px`), complete 6-state buttons (`default`, `@media (hover: hover)`, `:focus-visible`, `:active { transform: scale(0.98) }`, `:disabled`, fixed-width loading), GPU-only transitions (`transform`, `opacity`), and `@media (prefers-reduced-motion: reduce)`.
- **G10–G16 (Resilience & Honesty):** Visible semantic HTML if JS fails; `tabular-nums` on every byte offset, length, and match count; single elevation mechanism (`1px` hairline borders in light mode, lightness elevation `+0.04 L` in dark mode—zero wide shadows); zero DOM XSS sinks (`textContent` / `createElement` only, zero `innerHTML` with untrusted PDF text); zero placebo buttons or fake metrics.
- **Slop Quarantine:** Zero purple-indigo gradients, zero `Inter`-only monoculture, zero 3-column icon-card marketing grids, zero card-in-card nesting, zero `animate-pulse` status dots, zero emoji icons, zero Claude cream+terracotta clones, zero Gemini pill overload.

### 5.3 Workbench Functional Architecture (`web/index.html`)
- **Zero-Upload Guarantee:** All PDF parsing, byte excision, and audit run 100% in browser memory. Loads compiled `folio_wasm.js` / `.wasm` when present, and includes a strictly faithful, deterministic in-browser JS fallback engine (with a clear engine badge: `Engine: WASM` vs `Engine: JS-Local`) so the static page works immediately out of the box even before `wasm-pack build`.
- **Built-in Sample PDF Generator:** One-click "Load Sample Uncompressed PDF" generates a real, spec-valid PDF in memory containing sample PII (`SSN 123-45-6789`, `CONFIDENTIAL-TOKEN-9941`, Info `/Author`, and an `<x:xmpmeta>` packet) so anyone can test redaction and byte-level verification in 5 seconds without uploading a personal file.
- **3-Pane Responsive Layout (collapses cleanly at `768px` and `390px`):**
  1. **Left Rail (Input & Pattern Queue):** File dropzone (`<input type="file" accept=".pdf">`), sample generator, secret pattern chips (add/remove, case-sensitivity toggle), and primary CTA **"Redact & Verify Bytes"**.
  2. **Center Canvas (Document & Stream Inspector):** Tabs for **Extracted Text View** (highlighting exact matches before/after), **Byte-Hex Diff View** (showing exact byte offsets replaced with `0x20`), and **Metadata & XMP Audit** (Info dict keys + XMP packet status).
  3. **Right Rail (Fail-Closed Audit Ledger):** Deterministic pass/fail banner (`VERIFIED: 0 BYTES REMAINING` or `BLOCKED: UnsupportedFilter / AuditFailed`), exact byte-size invariant check (`Original bytes === Redacted bytes`), xref offset preservation check, and one-click **Download Redacted PDF** + **Export Audit JSON**.

---

## 6. Multi-Round Red-Team Swarm Protocol (2–3 Rounds, 5–15 Parallel Subagents)

Because Folio is a **security-critical untrusted-file parser and redactor**, it triggers **Tier 3 (Boss Mode)** red-teaming with **2–3 sequential adversarial rounds** totaling **10–15 parallel subagent audits** plus offline SAST (`scripts/redteam_static_scan.py --tier 3`).

### Round 1 — Core Security & Structural Attack (5 Parallel Subagents)
1. **PDF Parser & Memory DoS Attacker:** Malformed headers, integer overflow in `/Length`, negative lengths, cyclic/truncated `startxref`, deeply nested parentheses `((((...`, giant stream bombs, and panic/unwrap hunting across `folio-core`.
2. **Redaction-Bypass Specialist:** Escaped PDF literals (`\(`, `\)`, `\\`, octal `\101`), split `TJ` kerning arrays (`[(Sec) -10 (ret)] TJ`), hex strings (`<536563726574>`), case/encoding tricks, incremental PDF updates (multiple `%%EOF`), and residual secrets in Info/XMP/comments.
3. **WASM & Browser UI/XSS Attacker:** Untrusted PDF strings injected into DOM (verifying zero `innerHTML` / XSS), filename injection, Blob URL memory leaks, CSP bypasses, and WASM boundary validation.
4. **CLI & Filesystem Security Attacker:** Path traversal, symlink/TOCTOU overwrite on `<out.pdf>`, same-file in-place corruption (`in == out`), flag injection, and exit code consistency (`0`, `1`, `2`).
5. **Code-Craft & Supply-Chain Auditor:** Enforces `std`-only `folio-core`, zero slopsquatted crates, CC `<= 10`, zero silent fallbacks, zero dead code, and mutation-strength of unit tests.

### Round 2 — Deep Remediation Verification & Edge-Case Fuzzing (5 Parallel Subagents)
After patching every Round 1 finding:
6. **PDF Spec Edge-Case Fuzzer:** Tests CRLF vs LF stream boundaries, multiple Info dicts, split XMP packets, UTF-16BE BOM metadata (`FE FF`), and non-ASCII bytes.
7. **Bypass Regression Hunter:** Attempts to defeat every Round 1 patch with mutated payloads (octal escapes, nested parens inside `Tj`, uppercase/mixed-case `/Filter` arrays like `[/FlateDecode]`).
8. **Design-UI & Anti-Slop Auditor:** Audits `web/index.html` against all 16 Hallmark Hard Floor gates (`G01`–`G16`), WCAG/APCA contrast, `390px`/`768px`/`1440px` layout integrity, and slop grep.
9. **Deployment & Header Hardening Auditor:** Audits `_headers` (Cloudflare), `vercel.json`, `netlify.toml`, `.github/workflows/ci.yml` (pinned actions, least-privilege `permissions: contents: read`), and `< 25 MiB` asset budget.
10. **Smoke-Script & Packaging Auditor:** Audits `scripts/smoke_verify.py` for false positives/tautological assertions and verifies `app-shipper` Packaging Law compliance.

### Round 3 — Independent Proof Verification (3–5 Parallel Subagents, Final Sign-Off)
11. **Independent Proof Verifier (Rust Core):** Verifies every Round 1 & 2 patch directly against source lines and confirms zero regressions.
12. **Independent Proof Verifier (Web & JS Parity):** Confirms JS fallback engine and Rust core share identical redaction and fail-closed semantics.
13. **Final SAST & Release Gate Verifier:** Re-runs `redteam_static_scan.py --tier 3`, `check_web_app.py`, and `smoke_verify.py` to confirm **Score >= 92/100, 0 Critical, 0 High**.

---

## 7. Verification & Testing Strategy

- **Rust Unit Tests (Mutation-Grade):** In `lib.rs`, `lexer.rs`, `parser.rs`, `stream.rs`, and `redact.rs`, asserting:
  - Exact extracted text and exact page counts (never `len() > 0`).
  - Exact pre-redaction match counts and physical byte absence (`find_subslice == None`) after redaction.
  - Preservation of non-secret text, exact byte length (`before.len() == after.len()`), and intact `xref` offsets.
  - Explicit `Err(FolioError::InvalidHeader)`, `Err(FolioError::MissingStartXref)`, `Err(FolioError::UnsupportedFilter { .. })`, `Err(FolioError::EncryptedDocument)`, and `Err(FolioError::AuditFailed { .. })`.
- **Zero-Rust Smoke Check (`scripts/smoke_verify.py`):** Runs in Python 3.11 without `rustc` installed—verifies repo layout, `Cargo.toml` zero-dependency invariants, zero `.unwrap()`/`.expect()` outside `#[cfg(test)]`, JS/web workbench byte-math parity on synthetic PDF fixtures, and Cloudflare `< 25 MiB` asset limits.
- **Stop-After-2-Failures Circuit Breaker:** If any test or check fails twice on the same issue, halt patching, diagnose root cause from primary output, and never weaken assertions.

---

## 8. Multi-Platform Deployment & Packaging Deliverables

When we execute the build, we will ship ready-to-deploy bundles for every target platform:

| Target Platform | Artifact / Config | Cost & Constraints | Deployment Flow |
| :--- | :--- | :--- | :--- |
| **Cloudflare Pages (Primary)** | `web/` + `deploy/cloudflare/_headers` + `folio-cloudflare.zip` | \$0 free tier, unlimited bandwidth, `< 25 MiB`/file | Drag-and-drop `folio-cloudflare.zip` in Cloudflare Pages dashboard, connect GitHub (`web` build output dir), or run `npx wrangler pages deploy web --project-name folio`. |
| **GitHub Repository & Pages** | Clean `folio-github.zip` + `.github/workflows/ci.yml` + `.github/workflows/pages.yml` | \$0 public OSS repo (`aarush-ships/folio`) | Push via external `instruction.md` (`git init`, `gh repo create aarush-ships/folio --public --source=. --push`); CI validates Rust + deploys `web/` to GitHub Pages. |
| **Netlify (Alternative)** | `deploy/netlify.toml` (`publish = "web"`) | \$0 starter tier | Connect GitHub repo or drop `web/` folder; security headers applied automatically. |
| **Vercel (Alternative)** | `deploy/vercel.json` | \$0 hobby tier | `npx vercel --prod` with static `web/` root and strict security headers. |
| **Local Offline / Native CLI** | `crates/folio-cli` + `web/index.html` | \$0, 0 network, `< 150 MB` RAM | `cargo build --release` for native binary, or open `web/index.html` directly in any browser. |
| **Local Agent Handoff** | External `instruction.md` (strictly outside `.zip`) | Tailored for 4 GB RAM Windows laptop | Ready for Google Antigravity, OpenCode Desktop (`DeepSeek V4.1 Flash`), or Termux Crush with embedded `code-craft` rules. |

---

## 9. Execution Roadmap

1. **Step 1 — Lock Plan & Review:** Approve `plan.md` (this file).
2. **Step 2 — Build Core + CLI + WASM + Docs + Scripts:** Write all Rust crates (`folio-core`, `folio-cli`, `folio-wasm`), ADRs, `README.md`, `llms.txt`, `.github/workflows/ci.yml`, `scripts/smoke_verify.py`, and multi-platform deploy configs.
3. **Step 3 — Build `web/index.html` (`design-ui` + `anti-slop`):** Craft the self-contained `OPERATE` workbench, run `check_web_app.py`, and visually inspect rendered output.
4. **Step 4 — Run 2–3 Red-Team Swarm Rounds (5–15 Subagents):** Execute Round 1, patch all findings, execute Round 2, patch edge cases, and run Round 3 Independent Proof Verification + `redteam_static_scan.py --tier 3`.
5. **Step 5 — Package & Ship (`app-shipper`):** Generate clean `folio-github.zip`, `folio-cloudflare.zip` (ready-to-drop Cloudflare Pages bundle), standalone `instruction.md` outside the zips, and `web/index.html` preview.
