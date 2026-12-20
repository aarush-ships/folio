//! Landing page (port of `app/page.tsx`).

use leptos::prelude::*;
use leptos_router::components::A;

use crate::components::architecture::ArchitectureDiagram;
use crate::components::hero_diff::HeroDiffPreview;
use crate::components::workbench_preview::WorkbenchPreview;
use crate::icons::{ArrowRight, ArrowUpRight, ChevronDown, Download};
use crate::site::{GITHUB_REPO, RELEASES_URL};

struct UseCase {
    number: &'static str,
    title: &'static str,
    body: &'static str,
    detail: &'static str,
}

struct Faq {
    q: &'static str,
    a: &'static str,
}

const USE_CASES: [UseCase; 3] = [
    UseCase { number: "01", title: "Legal & HR PII scrubbing", body: "Strip SSNs, routing numbers, and employee names from uncompressed filings without leaving selectable text underneath drawn rectangles. Every Info dictionary entry and XMP tag is overwritten in-place.", detail: "Audit JSON records exact byte offsets and SHA-256 checksums before and after excision." },
    UseCase { number: "02", title: "Journalist source protection", body: "Inspect PDF metadata (including UTF-16BE /Author tags and embedded <?xpacket> XML) directly in a local browser tab. Zero files touch a remote API, proxy, or analytics endpoint.", detail: "Works offline after initial load with strict CSP connect-src 'self' isolation." },
    UseCase { number: "03", title: "Offline CI & CLI document gating", body: "Drop the zero-crate std-only Rust CLI into a release pipeline to block documents containing secrets or unsupported compressed streams before publication.", detail: "Deterministic exit codes: 0 clean, 1 audit failed or secret found, 2 unsupported structure." },
];

const FAQ_ITEMS: [Faq; 6] = [
    Faq { q: "Why do black boxes drawn in PDF editors fail?", a: "Most PDF viewers draw a dark rectangle annotation or path on top of the existing content stream. The original character bytes remain intact inside Tj/TJ text operators, copy-paste works straight through the box, and /Title, /Author, or XMP packets are untouched." },
    Faq { q: "Why overwrite with 0x20 space bytes instead of deleting bytes?", a: "PDF cross-reference (xref) tables store exact byte offsets from the beginning of the file to every object header, and every stream declares a fixed /Length integer. Replacing matching target bytes 1-for-1 with ASCII 0x20 (or hex 20 / UTF-16BE 0020) destroys the secret permanently without shifting a single offset." },
    Faq { q: "What happens if I load a compressed or encrypted PDF?", a: "Folio v1 refuses to guess. Compressed streams (/FlateDecode, /LZWDecode, /ASCII85Decode, /ASCIIHexDecode), /Encrypt dictionaries, and PDF 1.5+ /ObjStm object streams immediately halt with a fail-closed error (UnsupportedFilter, EncryptedPdf, or UnsupportedObjStm) instead of emitting a falsely clean file." },
    Faq { q: "Does the browser workbench upload my PDF anywhere?", a: "No. The site is exported as pure static HTML, CSS, and a Rust WebAssembly bundle hosted on Cloudflare Pages with zero server endpoints, zero Worker routes, and a CSP connect-src 'self' header. File reading, inspection, excision, SHA-256 hashing, and audit verification execute exclusively in your browser memory." },
    Faq { q: "Can I audit and build the native Rust CLI myself?", a: "Yes. The repository is MIT licensed at github.com/aarush-ships/folio with a std-only Rust core (zero third-party crates in the parsing/redaction core). Clone the repo and run cargo build --release to produce the native binary." },
    Faq { q: "Is there a desktop or mobile app?", a: "Yes. The same Rust interface is packaged with Tauri 2 into native apps built by GitHub Actions: Windows (.exe installer and .msi), macOS (.dmg), Linux (.AppImage and .deb), and Android (.apk). Files are read and redacted on the device; the apps make no network requests." },
];

#[component]
pub fn HomePage() -> impl IntoView {
    view! {
        <div>
            <section class="folio-section pt-12 md:pt-16 pb-16 md:pb-24">
                <div class="folio-wrap">
                    <div class="folio-grid-12 items-start gap-y-10">
                        <div class="col-span-12 lg:col-span-6 flex flex-col gap-6 min-w-0">
                            <p class="text-sm font-mono-tabular" style="color: var(--muted)">
                                "Pure Rust core · Static zero-upload workbench · MIT"
                            </p>
                            <h1 class="folio-heading-xl" style="color: var(--ink)">
                                "Excise PDF secrets at the byte level."
                            </h1>
                            <p class="folio-prose text-lg" style="color: var(--muted); max-width: 50ch">
                                "Black boxes hide live text behind ink. Folio overwrites matching bytes in-place with equal-length 0x20 spaces, preserves exact xref offsets, and runs a fail-closed audit before releasing the file."
                            </p>
                            <div class="flex flex-wrap items-center gap-4 pt-2">
                                <A href="/workbench" attr:class="folio-btn-primary folio-cta-mobile-full">
                                    <span>
                                        "Open Workbench"
                                    </span>
                                    <ArrowRight class="h-4 w-4"/>
                                </A>
                                <a href=GITHUB_REPO target="_blank" rel="noopener noreferrer" class="folio-btn-secondary folio-cta-mobile-full">
                                    <span>
                                        "Install CLI / View Source"
                                    </span>
                                    <ArrowUpRight class="h-4 w-4"/>
                                </a>
                            </div>
                            <div class="flex flex-wrap items-center gap-x-5 gap-y-2 pt-2 text-xs font-mono-tabular" style="color: var(--muted)">
                                <span>
                                    "$0 forever"
                                </span>
                                <span aria-hidden="true">
                                    "·"
                                </span>
                                <span>
                                    "Cloudflare Pages static"
                                </span>
                                <span aria-hidden="true">
                                    "·"
                                </span>
                                <span>
                                    "0 uploads"
                                </span>
                            </div>
                        </div>
                        <div class="col-span-12 lg:col-span-6 min-w-0">
                            <HeroDiffPreview />
                        </div>
                    </div>
                </div>
            </section>
            <section class="folio-section folio-hairline-t" style="background-color: var(--bg)">
                <div class="folio-wrap flex flex-col gap-8">
                    <div class="flex flex-col md:flex-row md:items-end md:justify-between gap-4">
                        <div class="flex flex-col gap-3 max-w-2xl">
                            <h2 class="folio-heading-lg" style="color: var(--ink)">
                                "Real output from the Rust engine"
                            </h2>
                            <p class="folio-prose" style="color: var(--muted)">
                                "Every byte offset, hex pair, and metadata field below is computed live on a built-in uncompressed PDF fixture containing split kerning arrays, hex whitespace, UTF-16BE Info tags, and XMP packets."
                            </p>
                        </div>
                        <A href="/workbench" attr:class="folio-nav-link px-0 underline underline-offset-4 w-fit" attr:style="color: var(--ink)">
                            "Drop your own PDF"
                        </A>
                    </div>
                    <WorkbenchPreview />
                </div>
            </section>
            <section class="folio-section folio-hairline-t">
                <div class="folio-wrap">
                    <div class="folio-grid-12 gap-y-10">
                        <div class="col-span-12 lg:col-span-4 flex flex-col gap-3 min-w-0">
                            <h2 class="folio-heading-lg" style="color: var(--ink)">
                                "Built for files that cannot leave your machine"
                            </h2>
                            <p class="folio-prose" style="color: var(--muted)">
                                "When a document contains tax IDs, source names, or internal records, uploading it to a third-party redaction API defeats the point."
                            </p>
                        </div>
                        <div class="col-span-12 lg:col-span-8 flex flex-col min-w-0">
                            {USE_CASES.iter().enumerate().map(|(idx, item)| view! {
                                    <article class=if idx == 0 { "grid grid-cols-1 md:grid-cols-12 gap-4 py-6 folio-hairline-t folio-hairline-b" } else { "grid grid-cols-1 md:grid-cols-12 gap-4 py-6 folio-hairline-b" }>
                                        <div class="md:col-span-2 font-mono-tabular text-sm" style="color: var(--earth)">
                                            {item.number}
                                        </div>
                                        <div class="md:col-span-10 flex flex-col gap-2">
                                            <h3 class="folio-heading-md" style="color: var(--ink)">
                                                {item.title}
                                            </h3>
                                            <p class="folio-prose" style="color: var(--muted)">
                                                {item.body}
                                            </p>
                                            <p class="text-xs font-mono-tabular pt-1" style="color: var(--muted)">
                                                {item.detail}
                                            </p>
                                        </div>
                                    </article>
                            }).collect_view()}
                        </div>
                    </div>
                </div>
            </section>
            <section class="folio-section folio-hairline-t">
                <div class="folio-wrap flex flex-col gap-8">
                    <div class="flex flex-col gap-3 max-w-2xl">
                        <h2 class="folio-heading-lg" style="color: var(--ink)">
                            "Four-stage equal-length excision"
                        </h2>
                        <p class="folio-prose" style="color: var(--muted)">
                            "Instead of re-serializing the whole document and hoping viewers interpret it cleanly, Folio mutates only verified target bytes inside a strict structural boundary."
                        </p>
                    </div>
                    <ArchitectureDiagram />
                </div>
            </section>
            <section class="folio-section folio-hairline-t">
                <div class="folio-wrap flex flex-col gap-8">
                    <div class="flex flex-col gap-3 max-w-2xl">
                        <h2 class="folio-heading-lg" style="color: var(--ink)">
                            "Where v1 stops, stated plainly"
                        </h2>
                        <p class="folio-prose" style="color: var(--muted)">
                            "Silent partial redaction is worse than no tool at all. When Folio encounters compressed or encrypted structures outside its v1 contract, it fails closed and blocks output release."
                        </p>
                    </div>
                    <div class="overflow-x-auto folio-surface">
                        <table class="w-full text-left border-collapse text-sm">
                            <thead>
                                <tr class="folio-hairline-b" style="background-color: var(--elevated)">
                                    <th class="px-5 py-4 font-semibold" style="color: var(--earth)">
                                        "What v1 verifies and excises"
                                    </th>
                                    <th class="px-5 py-4 font-semibold" style="color: var(--focal-red)">
                                        "What v1 rejects fail-closed"
                                    </th>
                                </tr>
                            </thead>
                            <tbody>
                                <tr class="folio-hairline-b">
                                    <td class="px-5 py-4 align-top">
                                        "Uncompressed content streams ("
                                        <span class="font-mono-tabular">
                                            "Tj"
                                        </span>
                                        ", split kerning "
                                        <span class="font-mono-tabular">
                                            "TJ"
                                        </span>
                                        " arrays, "
                                        <span class="font-mono-tabular">
                                            "'"
                                        </span>
                                        ", "
                                        <span class="font-mono-tabular">
                                            "\""
                                        </span>
                                        ")"
                                    </td>
                                    <td class="px-5 py-4 align-top">
                                        "Compressed streams ("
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
                                        ")"
                                    </td>
                                </tr>
                                <tr class="folio-hairline-b">
                                    <td class="px-5 py-4 align-top">
                                        "Hex strings (including intra-hex whitespace alignment like "
                                        <span class="font-mono-tabular">
                                            "<5 3>"
                                        </span>
                                        ")"
                                    </td>
                                    <td class="px-5 py-4 align-top">
                                        "Encrypted PDFs containing "
                                        <span class="font-mono-tabular">
                                            "/Encrypt"
                                        </span>
                                        " dictionaries ("
                                        <span class="font-mono-tabular">
                                            "EncryptedPdf"
                                        </span>
                                        ")"
                                    </td>
                                </tr>
                                <tr class="folio-hairline-b">
                                    <td class="px-5 py-4 align-top">
                                        "Info dictionary metadata ("
                                        <span class="font-mono-tabular">
                                            "/Title"
                                        </span>
                                        ", "
                                        <span class="font-mono-tabular">
                                            "/Author"
                                        </span>
                                        ", "
                                        <span class="font-mono-tabular">
                                            "/Subject"
                                        </span>
                                        ", "
                                        <span class="font-mono-tabular">
                                            "/Keywords"
                                        </span>
                                        ", "
                                        <span class="font-mono-tabular">
                                            "/Creator"
                                        </span>
                                        ", "
                                        <span class="font-mono-tabular">
                                            "/Producer"
                                        </span>
                                        ") including UTF-16BE"
                                    </td>
                                    <td class="px-5 py-4 align-top">
                                        "PDF 1.5+ compressed object streams ("
                                        <span class="font-mono-tabular">
                                            "/ObjStm"
                                        </span>
                                        ")"
                                    </td>
                                </tr>
                                <tr>
                                    <td class="px-5 py-4 align-top">
                                        "Embedded XMP metadata packets ("
                                        <span class="font-mono-tabular">
                                            "<?xpacket"
                                        </span>
                                        ", "
                                        <span class="font-mono-tabular">
                                            "<x:xmpmeta>"
                                        </span>
                                        ") with post-redaction byte audit"
                                    </td>
                                    <td class="px-5 py-4 align-top">
                                        "Scanned or rasterized image text (OCR pixels without live PDF text operators)"
                                    </td>
                                </tr>
                            </tbody>
                        </table>
                    </div>
                </div>
            </section>
            <section class="folio-section folio-hairline-t">
                <div class="folio-wrap">
                    <div class="folio-grid-12 gap-y-8 items-start">
                        <div class="col-span-12 lg:col-span-5 flex flex-col gap-3 min-w-0">
                            <h2 class="folio-heading-lg" style="color: var(--ink)">
                                "$0 forever. MIT licensed."
                            </h2>
                            <p class="folio-prose" style="color: var(--muted)">
                                "No accounts, no seat pricing, no usage quotas. Host the static export on Cloudflare Pages free tier or run the native binary on a 4 GB RAM laptop with zero Docker."
                            </p>
                        </div>
                        <div class="col-span-12 lg:col-span-7 grid grid-cols-1 sm:grid-cols-2 gap-6 min-w-0">
                            <div class="folio-surface p-6 flex flex-col gap-4">
                                <h3 class="folio-heading-md" style="color: var(--ink)">
                                    "Browser Workbench"
                                </h3>
                                <p class="text-sm" style="color: var(--muted)">
                                    "Pure static site deployed directly to Cloudflare Pages ("
                                    <span class="font-mono-tabular">
                                        "out/"
                                    </span>
                                    "). Open the workbench, load the built-in fixture or drop your own PDF."
                                </p>
                                <div class="mt-auto pt-2">
                                    <A href="/workbench" attr:class="folio-btn-primary w-full">
                                        "Open Workbench"
                                    </A>
                                </div>
                            </div>
                            <div class="folio-surface p-6 flex flex-col gap-4">
                                <h3 class="folio-heading-md" style="color: var(--ink)">
                                    "Native Rust CLI"
                                </h3>
                                <pre class="p-3 rounded-lg text-xs folio-code-wrap overflow-x-auto" style="background-color: var(--bg); border: 1px solid var(--line); color: var(--ink)">
                                    {format!("git clone {GITHUB_REPO}
    cd folio && cargo build --release")}
                                </pre>
                                <div class="mt-auto pt-2">
                                    <a href=GITHUB_REPO target="_blank" rel="noopener noreferrer" class="folio-btn-secondary w-full">
                                        <span>
                                            "View Source on GitHub"
                                        </span>
                                        <ArrowUpRight class="h-4 w-4"/>
                                    </a>
                                </div>
                            </div>
                            <div class="folio-surface p-6 flex flex-col gap-4 sm:col-span-2">
                                <div class="flex flex-col gap-1">
                                    <h3 class="folio-heading-md" style="color: var(--ink)">
                                        "Desktop & Android apps"
                                    </h3>
                                    <p class="text-sm" style="color: var(--muted)">
                                        "The same Rust workbench, packaged natively. Windows .exe / .msi, macOS .dmg, Linux .AppImage / .deb, Android .apk."
                                    </p>
                                </div>
                                <div>
                                    <a href=RELEASES_URL target="_blank" rel="noopener noreferrer" class="folio-btn-secondary folio-cta-mobile-full">
                                        <Download class="h-4 w-4"/>
                                        <span>"Download latest release"</span>
                                    </a>
                                </div>
                            </div>
                        </div>
                    </div>
                </div>
            </section>
            <section class="folio-section folio-hairline-t">
                <div class="folio-wrap">
                    <div class="folio-grid-12 gap-y-8">
                        <div class="col-span-12 lg:col-span-4 min-w-0">
                            <h2 class="folio-heading-lg" style="color: var(--ink)">
                                "Technical FAQ"
                            </h2>
                        </div>
                        <div class="col-span-12 lg:col-span-8 flex flex-col min-w-0">
                            {FAQ_ITEMS.iter().enumerate().map(|(idx, item)| view! {
                                    <details class=if idx == 0 { "folio-faq folio-hairline-t folio-hairline-b" } else { "folio-faq folio-hairline-b" }>
                                        <summary class="py-5 text-base font-medium" style="color: var(--ink)">
                                            <span>
                                                {item.q}
                                            </span>
                                            <ChevronDown class="h-4 w-4 shrink-0"/>
                                        </summary>
                                        <p class="folio-prose pb-5 text-sm" style="color: var(--muted)">
                                            {item.a}
                                        </p>
                                    </details>
                            }).collect_view()}
                        </div>
                    </div>
                </div>
            </section>
            <section class="folio-section folio-hairline-t">
                <div class="folio-wrap flex flex-col items-start gap-6">
                    <h2 class="folio-heading-lg" style="color: var(--ink); max-width: 22ch">
                        "Verify every redacted byte before you send the file."
                    </h2>
                    <div class="flex flex-wrap items-center gap-4">
                        <A href="/workbench" attr:class="folio-btn-primary folio-cta-mobile-full">
                            <span>
                                "Open Workbench"
                            </span>
                            <ArrowRight class="h-4 w-4"/>
                        </A>
                        <A href="/docs" attr:class="folio-btn-secondary folio-cta-mobile-full">
                            "Read CLI Docs"
                        </A>
                    </div>
                </div>
            </section>
        </div>

    }
}
