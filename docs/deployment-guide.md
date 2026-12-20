# Folio Deployment Guide

Folio's web app is a static Rust/WebAssembly bundle built by Trunk from `crates/folio-ui` into `crates/folio-ui/dist`. Fonts and assets are bundled locally; the bundle makes no third-party requests.

```bash
rustup target add wasm32-unknown-unknown
cargo install --locked trunk
cd crates/folio-ui && trunk build --release
```

`dist/` includes `_headers` (CSP with `'wasm-unsafe-eval'`, COOP/COEP/CORP, HSTS) and `_redirects` (SPA fallback for `/workbench`, `/docs`, `/security`).

## 1. GitHub Pages
`.github/workflows/pages.yml` builds with `FOLIO_BASE=/folio trunk build --release --public-url /folio/`, copies `index.html` to `404.html` for deep links, and deploys on every push to `main`. Set **Settings → Pages → Source: GitHub Actions**.

## 2. Cloudflare Pages
- **Wrangler:** `npx wrangler pages deploy crates/folio-ui/dist --project-name folio`
- **Git integration:** build command `rustup target add wasm32-unknown-unknown && cargo install --locked trunk && cd crates/folio-ui && trunk build --release`, output directory `crates/folio-ui/dist`.

## 3. Netlify
Use `deploy/netlify.toml` (base `crates/folio-ui`, publish `dist`).

## 4. Vercel
Use `deploy/vercel.json` (output `crates/folio-ui/dist`, SPA rewrite).

## 5. Native apps
`.github/workflows/release.yml` runs on any `v*` tag (or manually) and attaches to the GitHub release:

| Platform | Output |
| :--- | :--- |
| Windows x64 | NSIS `.exe` installer, `.msi` |
| macOS arm64 / x64 | `.dmg` |
| Linux x64 | `.AppImage`, `.deb`, `.rpm` |
| Android | universal signed `.apk` |
| All desktop OSes | standalone `folio` CLI binary |

iOS is not built: installing an iPhone app requires a paid Apple Developer account and code signing.
