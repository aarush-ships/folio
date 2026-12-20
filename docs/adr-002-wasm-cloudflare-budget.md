# ADR-002: WASM Size Budget, Zero-Upload Privacy, and $0 Cloudflare Hosting

- **Status:** Accepted
- **Date:** 2026-12-19

## Context

Users redacting sensitive PDFs (SSNs, tokens, contracts, medical/financial records) should never have to upload those files to a remote server. At the same time, hosting must stay strictly on `$0` free-tier static infrastructure (Cloudflare Pages, GitHub Pages, Netlify, Vercel) and run smoothly on low-RAM hardware (4 GB RAM, zero Docker).

## Decision

1. **Zero-Upload Browser Execution:** `web/index.html` processes files strictly inside browser memory (`ArrayBuffer` / `Uint8Array`). No `fetch()` or `XMLHttpRequest` calls ever transmit document bytes, enforced by a strict `Content-Security-Policy` (`default-src 'none'; connect-src 'self'`).
2. **Ultra-Small WASM Bridge:** `crates/folio-wasm` depends only on `folio-core` (`std`-only) and `wasm-bindgen = "0.2"`, with no `serde` or `serde_json` dependency. Release profile uses `opt-level = "s"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, keeping the entire static bundle well under `250 KiB` (far below Cloudflare Pages' `25 MiB` per-file ceiling).
3. **Deterministic JS-Local Parity Fallback:** `web/index.html` dynamically checks for `./pkg/folio_wasm.js`. If WASM has not been compiled yet, it seamlessly activates an identical pure-JS byte-excision and fail-closed audit engine and clearly indicates the active runtime (`Engine: WASM` vs `Engine: JS-Local`).

## Consequences

- **Positive:** `$0` hosting with unlimited Cloudflare Pages bandwidth, instant offline usability by opening `web/index.html`, and zero third-party telemetry.
- **Trade-off:** Maintaining strict parity between the Rust core and the JS-Local fallback requires automated parity tests (`scripts/smoke_verify.py`).
