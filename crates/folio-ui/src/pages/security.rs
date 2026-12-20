//! Security & threat model (port of `app/security/page.tsx`).

use leptos::prelude::*;
use leptos_router::components::A;

use crate::icons::ArrowUpRight;
use crate::site::GITHUB_REPO;

struct Header {
    name: &'static str,
    value: &'static str,
}

const HEADERS: [Header; 8] = [
    Header { name: "Content-Security-Policy", value: "default-src 'self'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; connect-src 'self'; object-src 'none'; base-uri 'self'; frame-ancestors 'none'; form-action 'self'" },
    Header { name: "Cross-Origin-Opener-Policy", value: "same-origin" },
    Header { name: "Cross-Origin-Embedder-Policy", value: "credentialless" },
    Header { name: "Cross-Origin-Resource-Policy", value: "same-origin" },
    Header { name: "Strict-Transport-Security", value: "max-age=31536000; includeSubDomains; preload" },
    Header { name: "X-Frame-Options", value: "DENY" },
    Header { name: "Referrer-Policy", value: "no-referrer" },
    Header { name: "X-Content-Type-Options", value: "nosniff" },
];

struct Defense {
    vector: &'static str,
    defense: &'static str,
    outcome: &'static str,
}

const BYPASS_DEFENSES: [Defense; 6] = [
    Defense { vector: "(endstream) literal decoy", defense: "Stream extraction honours the declared /Length integer and ignores literal (endstream) bytes inside text operators rather than stopping prematurely.", outcome: "Verified intact" },
    Defense { vector: "/Filter /Note (<< /Filter /FlateDecode >>) decoy", defense: "Dictionary token scanning masks out balanced parenthesized literal strings and % comments before checking /Filter, /Encrypt, or /ObjStm.", outcome: "No false bypass" },
    Defense { vector: "UTF-16BE metadata & streams", defense: "Detects FEFF byte-order-mark hex strings inside /Title, /Author, /Subject, /Keywords, /Creator, /Producer and content operators; overwrites matched code units with 0020.", outcome: "Equal-length clean" },
    Defense { vector: "Double-quote (\") & single-quote (') text operators", defense: "Content stream tokenizer handles aw ac (string) \" and (string) ' alongside Tj and split kerning [(a) -40 (b)] TJ arrays.", outcome: "Excised in-place" },
    Defense { vector: "Intra-hex whitespace alignment (<5 3>)", defense: "Hex parser records exact source nibble positions while ignoring whitespace bytes inside angle brackets, replacing only hex digit nibbles with 20 and leaving spaces intact.", outcome: "Exact byte count" },
    Defense { vector: "Non-stream dictionary secret residue", defense: "Mandatory fail-closed post-redaction audit scans raw bytes across the entire output buffer—not just recognized text streams—and emits AuditFailed if any secret byte survives.", outcome: "Fail-closed halt" },
];

#[component]
pub fn SecurityPage() -> impl IntoView {
    view! {
        <article class="folio-section pt-12 md:pt-16">
            <div class="folio-wrap">
                <div class="folio-grid-12 gap-y-12">
                    <aside class="col-span-12 lg:col-span-3 min-w-0">
                        <nav aria-label="Security sections" class="lg:sticky lg:top-24 flex flex-row lg:flex-col flex-wrap gap-x-5 gap-y-2 text-sm">
                            <a href="#guarantees" class="folio-nav-link px-0 justify-start">
                                "Fail-Closed Model"
                            </a>
                            <a href="#headers" class="folio-nav-link px-0 justify-start">
                                "HTTP Headers"
                            </a>
                            <a href="#supply-chain" class="folio-nav-link px-0 justify-start">
                                "Supply Chain"
                            </a>
                            <a href="#red-team" class="folio-nav-link px-0 justify-start">
                                "Bypass Defenses"
                            </a>
                        </nav>
                    </aside>
                    <div class="col-span-12 lg:col-span-9 flex flex-col gap-12 min-w-0" style="max-width: 68ch">
                        <header class="flex flex-col gap-4 pb-8 folio-hairline-b">
                            <p class="text-sm font-mono-tabular" style="color: var(--muted)">
                                "Threat model & red-team verification"
                            </p>
                            <h1 class="folio-heading-xl" style="font-size: clamp(2rem, 1.4rem + 2.5vw, 3.25rem); color: var(--ink)">
                                "Fail closed before a single secret leaves the browser"
                            </h1>
                            <p class="folio-prose" style="color: var(--muted)">
                                "Redaction tools fail silently when they skip compressed streams, miss metadata encodings, or upload sensitive files to remote servers. Folio documents its exact trust boundaries and verifies every output byte."
                            </p>
                            <div class="flex flex-wrap items-center gap-3 pt-1">
                                <a href=GITHUB_REPO target="_blank" rel="noopener noreferrer" class="folio-btn-secondary">
                                    <span>
                                        "Audit source on GitHub"
                                    </span>
                                    <ArrowUpRight class="h-4 w-4"/>
                                </a>
                                <A href="/workbench" attr:class="folio-btn-primary">
                                    "Test fail-closed fixtures"
                                </A>
                            </div>
                        </header>
                        <section id="guarantees" class="flex flex-col gap-4 pb-10 folio-hairline-b scroll-mt-24">
                            <h2 class="folio-heading-lg" style="color: var(--ink); font-size: 1.75rem">
                                "Fail-closed guarantees"
                            </h2>
                            <ul class="flex flex-col gap-3 text-sm" style="color: var(--muted)">
                                <li class="py-2 folio-hairline-b">
                                    <strong style="color: var(--ink)">
                                        "Zero silent skips:"
                                    </strong>
                                    " Compressed streams ("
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
                                    "), encrypted PDFs ("
                                    <span class="font-mono-tabular">
                                        "/Encrypt"
                                    </span>
                                    "), and "
                                    <span class="font-mono-tabular">
                                        "/ObjStm"
                                    </span>
                                    " streams halt with "
                                    <span class="font-mono-tabular" style="color: var(--focal-red)">
                                        "UnsupportedFilter"
                                    </span>
                                    " / "
                                    <span class="font-mono-tabular" style="color: var(--focal-red)">
                                        "EncryptedPdf"
                                    </span>
                                    " / "
                                    <span class="font-mono-tabular" style="color: var(--focal-red)">
                                        "UnsupportedObjStm"
                                    </span>
                                    "."
                                </li>
                                <li class="py-2 folio-hairline-b">
                                    <strong style="color: var(--ink)">
                                        "Mandatory post-redaction audit:"
                                    </strong>
                                    " After overwriting target bytes, Folio re-parses the output buffer and sweeps raw bytes, decoded streams, hex strings, Info metadata, and XMP packets. Any surviving byte triggers "
                                    <span class="font-mono-tabular" style="color: var(--focal-red)">
                                        "AuditFailed"
                                    </span>
                                    " and blocks download release."
                                </li>
                                <li class="py-2 folio-hairline-b">
                                    <strong style="color: var(--ink)">
                                        "Zero uploads & zero Workers:"
                                    </strong>
                                    " Deployed strictly as static files on Cloudflare Pages ("
                                    <span class="font-mono-tabular">
                                        "dist/"
                                    </span>
                                    "). No server route, Worker function, external font CDN, or analytics script receives user PDFs."
                                </li>
                            </ul>
                        </section>
                        <section id="headers" class="flex flex-col gap-4 pb-10 folio-hairline-b scroll-mt-24">
                            <h2 class="folio-heading-lg" style="color: var(--ink); font-size: 1.75rem">
                                "Zero-upload HTTP header policy"
                            </h2>
                            <p class="folio-prose text-sm" style="color: var(--muted)">
                                "Applied globally by Cloudflare Pages via "
                                <span class="font-mono-tabular">
                                    "public/_headers"
                                </span>
                                " to prevent outbound network exfiltration, cross-origin framing, and speculative side-channel leaks."
                            </p>
                            <div class="overflow-x-auto" style="border-top: 1px solid var(--line)">
                                <table class="w-full text-left border-collapse text-xs">
                                    <thead>
                                        <tr class="folio-hairline-b" style="color: var(--muted)">
                                            <th class="py-3 pr-4 font-medium">
                                                "Header"
                                            </th>
                                            <th class="py-3 font-medium">
                                                "Value"
                                            </th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {HEADERS.iter().map(|h| view! {
                                                <tr class="folio-hairline-b">
                                                    <td class="py-3 pr-4 align-top whitespace-nowrap font-mono-tabular font-medium" style="color: var(--ink)">
                                                        {h.name}
                                                    </td>
                                                    <td class="py-3 align-top folio-code-wrap" style="color: var(--muted)">
                                                        {h.value}
                                                    </td>
                                                </tr>
                                        }).collect_view()}
                                    </tbody>
                                </table>
                            </div>
                        </section>
                        <section id="supply-chain" class="flex flex-col gap-4 pb-10 folio-hairline-b scroll-mt-24">
                            <h2 class="folio-heading-lg" style="color: var(--ink); font-size: 1.75rem">
                                "std-only supply-chain posture"
                            </h2>
                            <p class="folio-prose text-sm" style="color: var(--muted)">
                                "The Rust parsing, equal-length excision, and fail-closed audit core depends solely on "
                                <span class="font-mono-tabular">
                                    "std"
                                </span>
                                "—zero third-party PDF, compression, regex, or XML crates inside the security boundary. The browser engine never calls "
                                <span class="font-mono-tabular">
                                    "innerHTML"
                                </span>
                                ", "
                                <span class="font-mono-tabular">
                                    "document.write"
                                </span>
                                ", or "
                                <span class="font-mono-tabular">
                                    "eval"
                                </span>
                                ", verified automatically on every build by "
                                <span class="font-mono-tabular">
                                    "scripts/smoke_verify.py"
                                </span>
                                "."
                            </p>
                        </section>
                        <section id="red-team" class="flex flex-col gap-4 scroll-mt-24">
                            <h2 class="folio-heading-lg" style="color: var(--ink); font-size: 1.75rem">
                                "Verified bypass defenses"
                            </h2>
                            <div class="flex flex-col" style="border-top: 1px solid var(--line)">
                                {BYPASS_DEFENSES.iter().map(|item| view! {
                                        <div class="py-5 folio-hairline-b flex flex-col gap-1.5">
                                            <div class="flex flex-wrap items-baseline justify-between gap-2">
                                                <h3 class="text-sm font-semibold font-mono-tabular" style="color: var(--ink)">
                                                    {item.vector}
                                                </h3>
                                                <span class="text-xs font-mono-tabular" style="color: var(--earth)">
                                                    {item.outcome}
                                                </span>
                                            </div>
                                            <p class="text-sm" style="color: var(--muted)">
                                                {item.defense}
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
