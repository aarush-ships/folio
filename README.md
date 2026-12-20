# Folio

**A quiet, zero-upload PDF inspector and byte-verified redactor in pure Rust.**

Most PDF redaction tools draw an opaque black rectangle over live text—leaving the underlying bytes intact for anyone who presses `Ctrl+A` or runs `strings`. Folio never draws cosmetic boxes. It excises matching secrets deterministically from uncompressed PDF content streams (`Tj` / `TJ`, including split kerning arrays and hex strings), Info dictionary metadata (`/Title`, `/Author`, `/Subject`, `/Keywords`, `/Creator`, `/Producer`), and embedded XMP packets (`<?xpacket` / `<x:xmpmeta>`) using equal-length ASCII space substitution (`0x20`), preserving `xref` byte offsets and stream `/Length` values, then runs a mandatory **fail-closed post-redaction byte audit**.

![Folio Workbench Light Mode](docs/screenshot-light.png)

## Get Folio

| Platform | Download |
| :--- | :--- |
| Web (no install) | https://aarush-ships.github.io/folio/ |
| Windows | `Folio_*_x64-setup.exe` or `Folio_*_x64_en-US.msi` |
| macOS (Apple Silicon / Intel) | `Folio_*_aarch64.dmg` / `Folio_*_x64.dmg` |
| Linux | `Folio_*_amd64.AppImage`, `.deb`, `.rpm` |
| Android | `Folio-android-universal.apk` |
| CLI | `folio-windows-x64.exe`, `folio-macos-arm64`, `folio-macos-x64`, `folio-linux-x64` |

All installers are on the [latest release](https://github.com/aarush-ships/folio/releases/latest). The Windows and macOS builds are unsigned, so the first launch shows a SmartScreen / Gatekeeper warning (macOS: right-click → Open).

## Everything is Rust

| Crate | Dependencies | Role |
| :--- | :--- | :--- |
| `crates/folio-core` | **`std` only (0 crates)** | Lexer, structural gate, equal-length excision, fail-closed audit, xref/diff reports, SHA-256, built-in fixtures |
| `crates/folio-cli` | `folio-core` only | Native CLI (`inspect`, `redact`, `audit`), exit codes `0`/`1`/`2` |
| `crates/folio-ui` | `folio-core`, Leptos 0.8 (CSR) | The full site + workbench, compiled to WebAssembly with Trunk. Same bundle runs on the web and inside the native apps |
| `crates/folio-desktop` | Tauri 2 | Native shell for Windows, macOS, Linux and Android; adds a native save dialog |

There is no TypeScript or JavaScript source in the repo; `scripts/smoke_verify.py` enforces it.

## Build locally

```bash
# Engine + CLI
cargo test -p folio-core -p folio-cli
cargo build -p folio-cli --release
./target/release/folio redact document.pdf redacted.pdf --pattern "123-45-6789"

# Web app (Rust → WebAssembly)
rustup target add wasm32-unknown-unknown
cargo install --locked trunk
cd crates/folio-ui && trunk serve          # http://localhost:8080

# Desktop app (after `trunk build --release` in crates/folio-ui)
cargo install tauri-cli --version "^2" --locked
cd crates/folio-desktop && cargo tauri build

# Android APK (needs Android SDK + NDK, NDK_HOME set)
cd crates/folio-desktop && cargo tauri android init && cargo tauri android build --apk
```

Pushing a `v*` tag runs `.github/workflows/release.yml`, which builds every installer above and attaches it to the GitHub release. Set `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD` and `ANDROID_KEY_ALIAS` secrets to sign the APK with a stable key; otherwise each release is signed with a one-off key, so a new APK must be installed fresh rather than as an update.

## Where v1 Stops (Honest Limitations)

Folio v1 **fails closed** (`UnsupportedFilter`, `EncryptedDocument`, or `AuditFailed`) rather than silently skipping or emitting a false pass on:

- **Compressed content streams** (`/FlateDecode`, `/LZWDecode`, `/ASCII85Decode`, `/ASCIIHexDecode`, `/Crypt`, etc.) — planned for v2.
- **Encrypted PDFs** (`/Encrypt`) and PDF 1.5+ compressed Object Streams (`/ObjStm`).
- **Rasterized / scanned image text** (OCR) and custom CID / `ToUnicode` CMap glyph remappings where characters are not stored as ASCII/WinAnsi literals or hex bytes.
- **Hidden secrets in non-stream structures** (e.g., PDF `%` comments or custom annotation dictionaries): Folio refuses to silently pass and triggers `AuditFailed { remaining }` so you know bytes survived.

## Screenshots

| Dark Mode | Byte-Hex Diff Inspector |
| :---: | :---: |
| ![Folio Dark Mode](docs/screenshot-dark.png) | ![Folio Byte-Hex Diff](docs/screenshot-diff.png) |

## Verification & Security

- `cargo fmt --all -- --check`
- `cargo clippy -p folio-core -p folio-cli --all-targets -- -D warnings`
- `cargo clippy -p folio-ui --target wasm32-unknown-unknown -- -D warnings`
- `cargo test -p folio-core -p folio-cli`
- `python3 scripts/smoke_verify.py`
- Offline SAST & multi-agent Red-Team verified (`0 Critical`, `0 High`).

## License

MIT — Copyright (c) 2026 Aarush Gupta. See [LICENSE](LICENSE).
