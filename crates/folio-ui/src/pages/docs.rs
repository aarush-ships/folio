//! Documentation & CLI reference (port of `app/docs/page.tsx`).

use leptos::prelude::*;
use leptos_router::components::A;

use crate::icons::ArrowUpRight;
use crate::site::GITHUB_REPO;

struct ExitCode {
    code: &'static str,
    status: &'static str,
    meaning: &'static str,
}

const EXIT_CODES: [ExitCode; 3] = [
    ExitCode { code: "0", status: "Clean / Verified", meaning: "Inspection passed or redaction completed with 0 remaining secret bytes and intact xref offsets." },
    ExitCode { code: "1", status: "Audit Failed / Match Found", meaning: "Post-redaction byte audit found remaining secret bytes, or folio audit detected an unredacted pattern." },
    ExitCode { code: "2", status: "Unsupported / Blocked", meaning: "Fail-closed rejection: InvalidPdf, EncryptedPdf (/Encrypt), UnsupportedObjStm (/ObjStm), or UnsupportedFilter (/FlateDecode, /LZWDecode, /ASCII85Decode, /ASCIIHexDecode)." },
];

struct DeployTarget {
    platform: &'static str,
    command: &'static str,
    notes: &'static str,
}

const DEPLOY_TARGETS: [DeployTarget; 5] = [
    DeployTarget { platform: "Cloudflare Pages (Static Only)", command: "cd crates/folio-ui && trunk build --release && npx wrangler pages deploy dist --project-name=folio", notes: "Deploys the static HTML/CSS/WebAssembly dist/ with _headers (CSP/COOP/COEP/CORP/HSTS). No Worker runtime." },
    DeployTarget { platform: "GitHub Pages", command: "FOLIO_BASE=/folio trunk build --release --public-url /folio/ · upload dist/ via actions/deploy-pages", notes: "The pages workflow copies index.html to 404.html so /workbench, /docs and /security deep links resolve." },
    DeployTarget { platform: "Netlify", command: "Build command: cd crates/folio-ui && trunk build --release · Publish directory: crates/folio-ui/dist", notes: "Reads dist/_headers automatically with identical COOP/COEP/CSP security policy." },
    DeployTarget { platform: "Vercel", command: "Framework: Other · Output directory: crates/folio-ui/dist", notes: "Pure static output: zero serverless functions." },
    DeployTarget { platform: "Desktop & Android (Tauri 2)", command: "cd crates/folio-desktop && cargo tauri build · cargo tauri android build --apk", notes: "The release workflow builds .exe/.msi, .dmg, .AppImage/.deb and .apk on every v* tag and attaches them to a GitHub Release." },
];

#[component]
pub fn DocsPage() -> impl IntoView {
    view! {
        <article class="folio-section pt-12 md:pt-16">
            <div class="folio-wrap">
                <div class="folio-grid-12 gap-y-12">
                    <aside class="col-span-12 lg:col-span-3 min-w-0">
                        <nav aria-label="Documentation sections" class="lg:sticky lg:top-24 flex flex-row lg:flex-col flex-wrap gap-x-5 gap-y-2 text-sm">
                            <a href="#quickstart" class="folio-nav-link px-0 justify-start">
                                "Quickstart"
                            </a>
                            <a href="#cli" class="folio-nav-link px-0 justify-start">
                                "CLI Reference"
                            </a>
                            <a href="#exit-codes" class="folio-nav-link px-0 justify-start">
                                "Exit Codes"
                            </a>
                            <a href="#adr-001" class="folio-nav-link px-0 justify-start">
                                "ADR-001"
                            </a>
                            <a href="#adr-002" class="folio-nav-link px-0 justify-start">
                                "ADR-002"
                            </a>
                            <a href="#deployment" class="folio-nav-link px-0 justify-start">
                                "Deployment"
                            </a>
                        </nav>
                    </aside>
                    <div class="col-span-12 lg:col-span-9 flex flex-col gap-12 min-w-0" style="max-width: 68ch">
                        <header class="flex flex-col gap-4 pb-8 folio-hairline-b">
                            <p class="text-sm font-mono-tabular" style="color: var(--muted)">
                                "Documentation · v1 contract"
                            </p>
                            <h1 class="folio-heading-xl" style="font-size: clamp(2rem, 1.4rem + 2.5vw, 3.25rem); color: var(--ink)">
                                "Folio CLI & architecture reference"
                            </h1>
                            <p class="folio-prose" style="color: var(--muted)">
                                "Everything required to build the std-only Rust CLI, gate PDFs inside offline CI pipelines, and host the static browser workbench on Cloudflare Pages."
                            </p>
                            <div class="flex flex-wrap items-center gap-3 pt-1">
                                <a href=GITHUB_REPO target="_blank" rel="noopener noreferrer" class="folio-btn-secondary">
                                    <span>
                                        "Source on GitHub"
                                    </span>
                                    <ArrowUpRight class="h-4 w-4"/>
                                </a>
                                <A href="/workbench" attr:class="folio-btn-primary">
                                    "Open Workbench"
                                </A>
                            </div>
                        </header>
                        <section id="quickstart" class="flex flex-col gap-4 pb-10 folio-hairline-b scroll-mt-24">
                            <h2 class="folio-heading-lg" style="color: var(--ink); font-size: 1.75rem">
                                "Quickstart"
                            </h2>
                            <p class="folio-prose" style="color: var(--muted)">
                                "Clone the repository and compile the release binary with Cargo. Folio's parsing, redaction, and audit core uses only Rust's standard library ("
                                <span class="font-mono-tabular">
                                    "std"
                                </span>
                                ")."
                            </p>
                            <pre class="p-4 rounded-lg text-xs sm:text-sm folio-code-wrap overflow-x-auto" style="background-color: var(--surface); border: 1px solid var(--line); color: var(--ink)">
                                {format!("git clone {GITHUB_REPO}\ncd folio\ncargo build --release\n./target/release/folio --help")}
                            </pre>
                        </section>
                        <section id="cli" class="flex flex-col gap-6 pb-10 folio-hairline-b scroll-mt-24">
                            <h2 class="folio-heading-lg" style="color: var(--ink); font-size: 1.75rem">
                                "CLI commands"
                            </h2>
                            <div class="flex flex-col gap-2">
                                <h3 class="folio-heading-md font-mono-tabular" style="font-size: 1.0625rem; color: var(--ink)">
                                    "folio inspect <input.pdf>"
                                </h3>
                                <p class="folio-prose text-sm" style="color: var(--muted)">
                                    "Runs the structural gate and stream filter gate. Prints xref byte offsets, stream declared vs. actual lengths, detected filters, Info dictionary metadata, XMP packet status, and extracted text without modifying the file."
                                </p>
                                <pre class="p-3 rounded-lg text-xs folio-code-wrap overflow-x-auto" style="background-color: var(--surface); border: 1px solid var(--line); color: var(--ink)">
                                    "folio inspect sample-hr-memo.pdf --json"
                                </pre>
                            </div>
                            <div class="flex flex-col gap-2">
                                <h3 class="folio-heading-md font-mono-tabular" style="font-size: 1.0625rem; color: var(--ink)">
                                    "folio redact <input.pdf> --out <clean.pdf> --term <secret>"
                                </h3>
                                <p class="folio-prose text-sm" style="color: var(--muted)">
                                    "Overwrites every matching secret across uncompressed content streams ("
                                    <span class="font-mono-tabular">
                                        "Tj"
                                    </span>
                                    ", split "
                                    <span class="font-mono-tabular">
                                        "TJ"
                                    </span>
                                    ", "
                                    <span class="font-mono-tabular">
                                        "'"
                                    </span>
                                    ", "
                                    <span class="font-mono-tabular">
                                        "\""
                                    </span>
                                    ", hex), Info metadata (ASCII and UTF-16BE), and embedded XMP packets using equal-length "
                                    <span class="font-mono-tabular">
                                        "0x20"
                                    </span>
                                    " bytes. Runs a mandatory post-redaction audit before writing output."
                                </p>
                                <pre class="p-3 rounded-lg text-xs folio-code-wrap overflow-x-auto" style="background-color: var(--surface); border: 1px solid var(--line); color: var(--ink)">
                                    {"folio redact draft.pdf --out draft.redacted.pdf \\\n  --term \"123-45-6789\" \\\n  --term \"Elena Rostova\" \\\n  --audit-json audit.json"}
                                </pre>
                            </div>
                            <div class="flex flex-col gap-2">
                                <h3 class="folio-heading-md font-mono-tabular" style="font-size: 1.0625rem; color: var(--ink)">
                                    "folio audit <file.pdf> --term <secret>"
                                </h3>
                                <p class="folio-prose text-sm" style="color: var(--muted)">
                                    "Verifies that none of the forbidden byte sequences appear in raw bytes, decoded streams, hex strings, UTF-16BE metadata, or XMP packets. Designed for offline CI gates."
                                </p>
                                <pre class="p-3 rounded-lg text-xs folio-code-wrap overflow-x-auto" style="background-color: var(--surface); border: 1px solid var(--line); color: var(--ink)">
                                    "folio audit draft.redacted.pdf --term \"123-45-6789\""
                                </pre>
                            </div>
                        </section>
                        <section id="exit-codes" class="flex flex-col gap-4 pb-10 folio-hairline-b scroll-mt-24">
                            <h2 class="folio-heading-lg" style="color: var(--ink); font-size: 1.75rem">
                                "Exit codes"
                            </h2>
                            <div class="overflow-x-auto" style="border-top: 1px solid var(--line)">
                                <table class="w-full text-left border-collapse text-sm">
                                    <thead>
                                        <tr class="folio-hairline-b" style="color: var(--muted)">
                                            <th class="py-3 pr-4 font-medium">
                                                "Code"
                                            </th>
                                            <th class="py-3 pr-4 font-medium">
                                                "State"
                                            </th>
                                            <th class="py-3 font-medium">
                                                "Meaning"
                                            </th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {EXIT_CODES.iter().map(|row| view! {
                                                <tr class="folio-hairline-b">
                                                    <td class="py-3 pr-4 font-mono-tabular font-semibold" style=if row.code == "0" { "color: var(--earth)" } else { "color: var(--focal-red)" }>
                                                        {row.code}
                                                    </td>
                                                    <td class="py-3 pr-4 whitespace-nowrap font-medium" style="color: var(--ink)">
                                                        {row.status}
                                                    </td>
                                                    <td class="py-3 text-sm" style="color: var(--muted)">
                                                        {row.meaning}
                                                    </td>
                                                </tr>
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            </div>
                        </section>
                        <section id="adr-001" class="flex flex-col gap-4 pb-10 folio-hairline-b scroll-mt-24">
                            <h2 class="folio-heading-lg" style="color: var(--ink); font-size: 1.75rem">
                                "ADR-001: Equal-length stream excision"
                            </h2>
                            <p class="folio-prose text-sm" style="color: var(--muted)">
                                <strong style="color: var(--ink)">
                                    "Context:"
                                </strong>
                                " Re-writing a PDF from scratch requires full serialization of every object dictionary, font table, graphics state, and cross-reference stream—widening the parser attack surface and breaking subtle viewer tolerances."
                            </p>
                            <p class="folio-prose text-sm" style="color: var(--muted)">
                                <strong style="color: var(--ink)">
                                    "Decision:"
                                </strong>
                                " Mutate matched secret bytes in-place inside uncompressed streams, Info dictionaries, and XMP packets by replacing ASCII bytes with "
                                <span class="font-mono-tabular">
                                    "0x20"
                                </span>
                                ", hex pairs with "
                                <span class="font-mono-tabular">
                                    "20"
                                </span>
                                ", and UTF-16BE code units with "
                                <span class="font-mono-tabular">
                                    "0020"
                                </span>
                                ". Every object offset in "
                                <span class="font-mono-tabular">
                                    "xref"
                                </span>
                                " and every stream "
                                <span class="font-mono-tabular">
                                    "/Length"
                                </span>
                                " integer remains byte-for-byte identical."
                            </p>
                            <p class="folio-prose text-sm" style="color: var(--muted)">
                                <strong style="color: var(--ink)">
                                    "Consequence:"
                                </strong>
                                " Compressed filters ("
                                <span class="font-mono-tabular">
                                    "/FlateDecode"
                                </span>
                                ", "
                                <span class="font-mono-tabular">
                                    "/LZWDecode"
                                </span>
                                ", "
                                <span class="font-mono-tabular">
                                    "/ASCII85Decode"
                                </span>
                                ", "
                                <span class="font-mono-tabular">
                                    "/ASCIIHexDecode"
                                </span>
                                "), encrypted PDFs, and "
                                <span class="font-mono-tabular">
                                    "/ObjStm"
                                </span>
                                " streams cannot satisfy equal-length raw excision safely in v1 and therefore fail closed."
                            </p>
                        </section>
                        <section id="adr-002" class="flex flex-col gap-4 pb-10 folio-hairline-b scroll-mt-24">
                            <h2 class="folio-heading-lg" style="color: var(--ink); font-size: 1.75rem">
                                "ADR-002: Static Cloudflare Pages budget"
                            </h2>
                            <p class="folio-prose text-sm" style="color: var(--muted)">
                                <strong style="color: var(--ink)">
                                    "Context:"
                                </strong>
                                " Sensitive documents should never transit a server, Worker function, or edge proxy. The hosting bill must remain $0 on Cloudflare Pages free tier and run comfortably on 4 GB RAM laptops without Docker."
                            </p>
                            <p class="folio-prose text-sm" style="color: var(--muted)">
                                <strong style="color: var(--ink)">
                                    "Decision:"
                                </strong>
                                " Export strictly as static assets ("
                                <span class="font-mono-tabular">
                                    "trunk build --release"
                                </span>
                                " into "
                                <span class="font-mono-tabular">
                                    "dist/"
                                </span>
                                ") with "
                                <span class="font-mono-tabular">
                                    "wrangler.toml"
                                </span>
                                " declaring "
                                <span class="font-mono-tabular">
                                    "pages_build_output_dir = \"crates/folio-ui/dist\""
                                </span>
                                " and no Worker "
                                <span class="font-mono-tabular">
                                    "main"
                                </span>
                                " entrypoint. Every file stays far under Cloudflare Pages' 25 MiB per-file ceiling."
                            </p>
                        </section>
                        <section id="deployment" class="flex flex-col gap-4 scroll-mt-24">
                            <h2 class="folio-heading-lg" style="color: var(--ink); font-size: 1.75rem">
                                "Multi-platform static deployment"
                            </h2>
                            <div class="flex flex-col" style="border-top: 1px solid var(--line)">
                                {DEPLOY_TARGETS.iter().map(|target| view! {
                                        <div class="py-5 folio-hairline-b flex flex-col gap-2">
                                            <h3 class="text-base font-semibold" style="color: var(--ink)">
                                                {target.platform}
                                            </h3>
                                            <pre class="p-3 rounded-lg text-xs folio-code-wrap overflow-x-auto" style="background-color: var(--surface); border: 1px solid var(--line); color: var(--ink)">
                                                {target.command}
                                            </pre>
                                            <p class="text-sm" style="color: var(--muted)">
                                                {target.notes}
                                            </p>
                                        </div>
                                }).collect_view()}
                            </div>
                        </section>
                    </div>
                </div>
            </div>
        </article>

    }
}
