# Folio Multi-Platform Deployment Guide

Folio's web workbench (`web/index.html`) is a zero-dependency static site (`< 60 KiB` without WASM, `< 250 KiB` with compiled `.wasm`). Every deployment target below runs on a **$0 free tier** with strict security headers.

## 1. Cloudflare Pages (Primary — Unlimited Bandwidth, $0)

### Option A: Drag-and-Drop Zip
1. Open Cloudflare Dashboard -> **Workers & Pages** -> **Create** -> **Pages** -> **Upload assets**.
2. Name the project `folio` and drop `folio-cloudflare.zip` (contains `index.html` and `_headers`).

### Option B: Wrangler CLI
```bash
cp deploy/cloudflare/_headers web/_headers
npx wrangler pages deploy web --project-name folio
```

### Option C: GitHub Integration
- **Build command:** *(leave empty)*
- **Build output directory:** `web`

## 2. GitHub Pages ($0)
The repository ships `.github/workflows/pages.yml`. In your GitHub repo:
1. Go to **Settings -> Pages -> Build and deployment -> Source: GitHub Actions**.
2. Push to `main` to deploy `web/` automatically.

## 3. Netlify ($0)
Copy `deploy/netlify.toml` to the repository root (or point Netlify publish directory to `web`). Security headers are applied automatically.

## 4. Vercel ($0)
Copy `deploy/vercel.json` to the repository root and run:
```bash
npx vercel --prod
```

## 5. Local Offline / Native CLI ($0, Zero Network)
- **Browser:** Double-click `web/index.html` in Chrome, Edge, Firefox, or Safari.
- **Native CLI:** Run `cargo build --workspace --release` and invoke `target/release/folio`.
