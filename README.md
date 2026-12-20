# Folio

**A quiet, zero-upload PDF inspector and byte-verified redactor in pure Rust.**

Most PDF redaction tools draw an opaque black rectangle over live text—leaving the underlying bytes intact for anyone who presses `Ctrl+A` or runs `strings`. Folio never draws cosmetic boxes. It excises matching secrets deterministically from uncompressed PDF content streams (`Tj` / `TJ`, including split kerning arrays and hex strings), Info dictionary metadata (`/Title`, `/Author`, `/Subject`, `/Keywords`, `/Creator`, `/Producer`), and embedded XMP packets (`<?xpacket` / `<x:xmpmeta>`) using equal-length ASCII space substitution (`0x20`), preserving `xref` byte offsets and stream `/Length` values, then runs a mandatory **fail-closed post-redaction byte audit**.

![Folio Workbench Light Mode](docs/screenshot-light.png)

## Quickstart (30 seconds)

### 1. Browser Workbench (Zero Install, Zero Upload)
Open `web/index.html` directly in any modern browser, or deploy `web/` to Cloudflare Pages (`$0` free tier). Click **Load Sample Uncompressed PDF**, review the detected secrets, and click **Redact & Verify Bytes**.

### 2. Native CLI (`std`-only Rust)
```bash
# Build & test (zero external crates in folio-core and folio-cli)
cargo test --workspace
cargo build --workspace --release

# Inspect structure, metadata, XMP, and extracted text
./target/release/folio inspect document.pdf

# Redact secrets with mandatory fail-closed byte audit
./target/release/folio redact document.pdf redacted.pdf \
  --pattern "123-45-6789" \
  --pattern "CONFIDENTIAL-TOKEN-9941"

# Independently audit any PDF (exit code 0 = 0 matches, 1 = surviving match or unsupported filter)
./target/release/folio audit redacted.pdf --pattern "123-45-6789"
```

### 3. Optional WASM Build
`folio-wasm` is intentionally excluded from default `[workspace].members` so `cargo test --workspace` works without `wasm32-unknown-unknown` installed:
```bash
wasm-pack build crates/folio-wasm --target web --out-dir ../../web/pkg
```
When `web/pkg/folio_wasm.js` is present, `web/index.html` automatically switches from `Engine: JS-Local` to `Engine: WASM`.

## Architecture

![Folio Architecture](docs/architecture.svg)

| Crate / Path | Dependencies | Role |
| :--- | :--- | :--- |
| `crates/folio-core` | **`std` only (0 crates)** | Byte-level PDF lexer, structural parser, stream filter gate, equal-length excision, fail-closed byte audit |
| `crates/folio-cli` | `folio-core` only | Native CLI (`inspect`, `redact`, `audit`) with atomic output writes and exit codes `0`, `1`, `2` |
| `crates/folio-wasm` | `folio-core`, `wasm-bindgen 0.2` | Browser bridge (`inspect_pdf_json`, `redact_pdf_bytes`, `audit_pdf_json`) |
| `web/index.html` | Zero runtime dependencies | Self-contained 3-pane workbench with Gallery Stone (light) & Obsidian Terminal (dark) themes |
| `scripts/smoke_verify.py` | Python 3.11 stdlib only | Zero-Rust structural, hygiene, and byte-parity verification script |

## Where v1 Stops (Honest Limitations)

Folio v1 **fails closed** (`UnsupportedFilter`, `EncryptedDocument`, or `AuditFailed`) rather than silently skipping or emitting a false pass on:

- **Compressed content streams** (`/FlateDecode`, `/LZWDecode`, `/ASCII85Decode`, `/ASCIIHexDecode`, `/Crypt`, etc.) — planned for v2.
- **Encrypted PDFs** (`/Encrypt`) and PDF 1.5+ compressed Object Streams (`/ObjStm`).
- **Rasterized / scanned image text** (OCR) and custom CID / `ToUnicode` CMap glyph remappings where characters are not stored as ASCII/WinAnsi literals or hex bytes.
- **Hidden secrets in non-stream structures** (e.g., PDF `%` comments or custom annotation dictionaries): Folio refuses to silently pass and triggers `AuditFailed { remaining }` so you know bytes survived.

## Screenshots

| Dark Mode (Obsidian Terminal) | Byte-Hex Diff Inspector |
| :---: | :---: |
| ![Folio Dark Mode](docs/screenshot-dark.png) | ![Folio Byte-Hex Diff](docs/screenshot-diff.png) |

## Verification & Security

- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`
- `python3 scripts/smoke_verify.py`
- Offline SAST & multi-agent Red-Team verified (`0 Critical`, `0 High`).

## License

MIT — Copyright (c) 2026 Aarush Gupta. See [LICENSE](LICENSE).
