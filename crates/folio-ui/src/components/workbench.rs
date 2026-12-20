//! Zero-upload PDF workbench (port of `pdf-workbench.tsx`) running the Rust
//! `folio-core` engine directly in WebAssembly / the native webview.

use std::sync::Arc;

use folio_core::fixtures::{encrypted_pdf, flate_pdf, sample_pdf};
use folio_core::report::{
    hex_spaced, inspect_report, redact_report, InspectionReport, RedactionReport, RedactionStatus,
};
use folio_core::RedactOptions;
use leptos::ev;
use leptos::html;
use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;

use crate::components::workbench_preview::TabButton;
use crate::icons::{Download, FileJson, FileText, Plus, RotateCcw, Trash2, Upload};
use crate::model::{
    base_name, default_targets, extracted_lines, inspection_json, meta_display, meta_rows,
    numbered, stream_count, xmp_text,
};
use crate::platform;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Extracted,
    HexDiff,
    Metadata,
}

/// All workbench state, `Copy` so closures can share it freely.
#[derive(Clone, Copy)]
struct Wb {
    file_name: RwSignal<String>,
    source: RwSignal<Option<Arc<Vec<u8>>>>,
    inspection: RwSignal<Option<Arc<InspectionReport>>>,
    redaction: RwSignal<Option<Arc<RedactionReport>>>,
    targets: RwSignal<Vec<String>>,
    target_input: RwSignal<String>,
    tab: RwSignal<Tab>,
    dragging: RwSignal<bool>,
    working: RwSignal<bool>,
    notice: RwSignal<String>,
}

impl Wb {
    fn new() -> Self {
        Self {
            file_name: RwSignal::new(String::new()),
            source: RwSignal::new(None),
            inspection: RwSignal::new(None),
            redaction: RwSignal::new(None),
            targets: RwSignal::new(default_targets()),
            target_input: RwSignal::new(String::new()),
            tab: RwSignal::new(Tab::Extracted),
            dragging: RwSignal::new(false),
            working: RwSignal::new(false),
            notice: RwSignal::new(String::new()),
        }
    }

    fn load(self, name: &str, bytes: Vec<u8>, targets: Option<Vec<String>>) {
        self.inspection.set(Some(Arc::new(inspect_report(&bytes))));
        self.file_name.set(name.to_string());
        self.source.set(Some(Arc::new(bytes)));
        self.redaction.set(None);
        self.notice.set(String::new());
        if let Some(t) = targets {
            self.targets.set(t);
        }
        self.tab.set(Tab::Extracted);
    }

    fn reset(self) {
        self.file_name.set(String::new());
        self.source.set(None);
        self.inspection.set(None);
        self.redaction.set(None);
        self.target_input.set(String::new());
        self.targets.set(default_targets());
        self.notice.set(String::new());
    }

    fn load_file(self, file: web_sys::File) {
        spawn_local(async move {
            match platform::read_file(&file).await {
                Ok(bytes) => self.load(&file.name(), bytes, None),
                Err(_) => self
                    .notice
                    .set("Unable to read the selected local file.".to_string()),
            }
        });
    }

    fn add_target(self) {
        let cleaned = self.target_input.get_untracked().trim().to_string();
        if cleaned.is_empty() {
            return;
        }
        self.target_input.set(String::new());
        if self.targets.with_untracked(|t| t.contains(&cleaned)) {
            self.notice.set(format!(
                "\"{cleaned}\" is already in the redaction target list."
            ));
            return;
        }
        self.targets.update(|t| t.push(cleaned));
        self.redaction.set(None);
        self.notice.set(String::new());
    }

    fn remove_target(self, term: &str) {
        self.targets.update(|t| t.retain(|x| x != term));
        self.redaction.set(None);
    }

    fn redact(self) {
        let Some(source) = self.source.get_untracked() else {
            self.notice
                .set("Load the sample PDF or drop a local PDF first.".to_string());
            return;
        };
        let targets = self.targets.get_untracked();
        if targets.is_empty() {
            self.notice
                .set("Add at least one target string to excise.".to_string());
            return;
        }
        self.working.set(true);
        self.notice.set(String::new());
        spawn_local(async move {
            platform::next_frame().await;
            let report = redact_report(&source, &targets, RedactOptions::default());
            if report.status == RedactionStatus::VerifiedClean {
                self.tab.set(Tab::HexDiff);
            }
            self.redaction.set(Some(Arc::new(report)));
            self.working.set(false);
        });
    }

    fn save(self, name: String, bytes: Vec<u8>, mime: &'static str) {
        spawn_local(async move {
            let message = match platform::save_bytes(&name, &bytes, mime).await {
                Ok(msg) => msg,
                Err(err) => format!("Could not save {name}: {err}"),
            };
            self.notice.set(message);
        });
    }

    fn download_pdf(self) {
        let Some(red) = self.redaction.get_untracked() else {
            return;
        };
        if red.status != RedactionStatus::VerifiedClean {
            return;
        }
        let name = format!(
            "{}.redacted.pdf",
            base_name(&self.file_name.get_untracked())
        );
        self.save(name, red.redacted.clone(), "application/pdf");
    }

    fn export_json(self) {
        let file = self.file_name.get_untracked();
        let now = platform::now_iso();
        let json = match (
            self.redaction.get_untracked(),
            self.inspection.get_untracked(),
        ) {
            (Some(red), _) => red.to_json(&file, &now),
            (None, Some(insp)) => inspection_json(&file, &insp, &now),
            (None, None) => return,
        };
        let name = format!("{}.folio-audit.json", base_name(&file));
        self.save(name, json.into_bytes(), "application/json");
    }

    fn is_blocked(self) -> bool {
        self.inspection
            .with(|i| i.as_ref().is_some_and(|i| !i.ok()))
    }

    fn status(self) -> Option<RedactionStatus> {
        self.redaction.with(|r| r.as_ref().map(|r| r.status))
    }
}

fn btn_style(padding: u8) -> String {
    format!("min-height: 40px; padding-inline: {padding}px")
}

fn ok_color(ok: bool) -> &'static str {
    if ok {
        "color: var(--earth)"
    } else {
        "color: var(--focal-red)"
    }
}

#[component]
fn Toolbar(wb: Wb, input: NodeRef<html::Input>) -> impl IntoView {
    let open = move |_| {
        if let Some(el) = input.get() {
            el.click();
        }
    };
    let on_change = move |ev: ev::Event| {
        let Some(el) = ev
            .target()
            .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
        else {
            return;
        };
        if let Some(file) = el.files().and_then(|f| f.get(0)) {
            wb.load_file(file);
        }
        el.set_value("");
    };
    view! {
        <div class="flex flex-col lg:flex-row lg:items-end lg:justify-between gap-4 pb-6 folio-hairline-b">
            <div class="flex flex-col gap-1.5">
                <div class="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs font-mono-tabular" style="color: var(--muted)">
                    <span>"Zero-upload workbench"</span>
                    <span aria-hidden="true">"·"</span>
                    <span>{format!("Engine: Rust ({})", platform::runtime_label())}</span>
                    <span aria-hidden="true">"·"</span>
                    <span>"All processing in local memory"</span>
                </div>
                <h1 class="folio-heading-lg" style="color: var(--ink)">"PDF Inspector & Byte-Verified Redactor"</h1>
            </div>
            <div class="flex flex-wrap items-center gap-2">
                <input node_ref=input type="file" accept="application/pdf,.pdf" on:change=on_change class="sr-only" aria-label="Upload local PDF file"/>
                <button type="button" on:click=move |_| wb.load("sample-hr-memo.pdf", sample_pdf(), Some(default_targets()))
                    class="folio-btn-secondary text-xs" style=btn_style(14)>
                    <FileText class="h-4 w-4"/>
                    <span>"Load Sample PDF"</span>
                </button>
                <button type="button" on:click=open class="folio-btn-secondary text-xs" style=btn_style(14)>
                    <Upload class="h-4 w-4"/>
                    <span>"Open Local PDF"</span>
                </button>
                <button type="button" on:click=move |_| wb.load("compressed-flate-fixture.pdf", flate_pdf(), None)
                    class="folio-btn-secondary text-xs" style=btn_style(12)>
                    <span>"Test /FlateDecode"</span>
                </button>
                <button type="button" on:click=move |_| wb.load("encrypted-fixture.pdf", encrypted_pdf(), None)
                    class="folio-btn-secondary text-xs" style=btn_style(12)>
                    <span>"Test /Encrypt"</span>
                </button>
                <Show when=move || wb.source.with(Option::is_some)>
                    <button type="button" on:click=move |_| wb.reset() class="folio-btn-secondary text-xs" style=btn_style(12) aria-label="Clear loaded PDF">
                        <RotateCcw class="h-4 w-4"/>
                        <span>"Reset"</span>
                    </button>
                </Show>
            </div>
        </div>
    }
}

#[component]
fn TargetsPane(wb: Wb) -> impl IntoView {
    let submit = move |ev: ev::SubmitEvent| {
        ev.prevent_default();
        wb.add_target();
    };
    let disabled = move || {
        wb.source.with(Option::is_none) || wb.targets.with(Vec::is_empty) || wb.working.get()
    };
    view! {
        <section aria-label="Redaction targets and structural gate" class="col-span-12 lg:col-span-3 folio-surface p-4 flex flex-col gap-5 min-w-0">
            <div class="flex flex-col gap-3">
                <h2 class="text-sm font-semibold" style="color: var(--ink)">
                    {move || format!("Target secrets ({})", wb.targets.with(Vec::len))}
                </h2>
                <form on:submit=submit class="flex gap-2">
                    <label for="folio-target-input" class="sr-only">"Add secret text to redact"</label>
                    <input id="folio-target-input" type="text"
                        prop:value=move || wb.target_input.get()
                        on:input=move |ev| wb.target_input.set(event_target_value(&ev))
                        placeholder="e.g. 123-45-6789"
                        class="flex-1 min-w-0 rounded-lg px-3 text-xs font-mono-tabular"
                        style="min-height: 40px; background-color: var(--bg); border: 1px solid var(--control-line); color: var(--ink)"/>
                    <button type="submit" class="folio-btn-secondary px-3" style="min-height: 40px" aria-label="Add target string">
                        <Plus class="h-4 w-4"/>
                    </button>
                </form>
                <Show
                    when=move || !wb.targets.with(Vec::is_empty)
                    fallback=|| view! { <p class="text-xs" style="color: var(--muted)">"No targets queued. Add at least one exact string to excise."</p> }
                >
                    <ul class="flex flex-col gap-1.5 max-h-60 overflow-y-auto">
                        <For each=move || wb.targets.get() key=|t| t.clone() let:term>
                            <li class="flex items-center justify-between gap-2 px-2.5 py-1.5 rounded-md text-xs font-mono-tabular" style="background-color: var(--bg); border: 1px solid var(--line)">
                                <span class="truncate" style="color: var(--ink)">{term.clone()}</span>
                                <button type="button" on:click={
                                    let term = term.clone();
                                    move |_| wb.remove_target(&term)
                                } class="p-1 rounded shrink-0" style="color: var(--muted); cursor: pointer" aria-label=format!("Remove target {term}")>
                                    <Trash2 class="h-3.5 w-3.5"/>
                                </button>
                            </li>
                        </For>
                    </ul>
                </Show>
                <button type="button" on:click=move |_| wb.redact() disabled=disabled
                    aria-busy=move || wb.working.get().to_string() class="folio-btn-primary w-full">
                    {move || if wb.working.get() { "Auditing bytes..." } else { "Redact & Verify" }}
                </button>
            </div>
            <div class="folio-hairline-t pt-4 flex flex-col gap-2 text-xs">
                <h3 class="font-semibold" style="color: var(--ink)">"Structural gate"</h3>
                {move || match wb.inspection.get() {
                    None => view! {
                        <p style="color: var(--muted)">"Drop a PDF or load the built-in fixture to inspect header, xref offsets, and stream filters."</p>
                    }.into_any(),
                    Some(insp) => gate_list(wb.file_name.get(), &insp),
                }}
            </div>
        </section>
    }
}

fn gate_row(label: &'static str, value: String, style: &'static str) -> impl IntoView {
    let title = value.clone();
    view! {
        <div class="flex justify-between gap-2">
            <dt style="color: var(--muted)">{label}</dt>
            <dd class="truncate text-right" style=style title=title>{value}</dd>
        </div>
    }
}

fn gate_list(file: String, insp: &InspectionReport) -> AnyView {
    let ink = "color: var(--ink)";
    let status = insp.error_code.unwrap_or("PASS").to_string();
    view! {
        <dl class="flex flex-col gap-1.5 font-mono-tabular">
            {gate_row("File", file, ink)}
            {gate_row("Version", format!("PDF {}", insp.version), ink)}
            {gate_row("Size", format!("{} B", insp.byte_len), ink)}
            {gate_row("xref entries", insp.xref.len().to_string(), ink)}
            {gate_row("Streams", stream_count(insp).to_string(), ink)}
            {gate_row("Gate status", status, ok_color(insp.ok()))}
        </dl>
    }
    .into_any()
}

#[component]
fn DropZone(wb: Wb, input: NodeRef<html::Input>) -> impl IntoView {
    let on_drop = move |ev: ev::DragEvent| {
        ev.prevent_default();
        wb.dragging.set(false);
        if let Some(file) = ev
            .data_transfer()
            .and_then(|d| d.files())
            .and_then(|f| f.get(0))
        {
            wb.load_file(file);
        }
    };
    let style = move || {
        let (bg, border) = if wb.dragging.get() {
            ("var(--earth-soft)", "var(--earth)")
        } else {
            ("var(--surface)", "var(--control-line)")
        };
        format!("background-color: {bg}; border-style: dashed; border-width: 1px; border-color: {border}; margin: 16px; border-radius: 12px")
    };
    view! {
        <div
            on:dragover=move |ev: ev::DragEvent| { ev.prevent_default(); wb.dragging.set(true); }
            on:dragleave=move |_| wb.dragging.set(false)
            on:drop=on_drop
            class="p-10 md:p-14 flex flex-col items-center justify-center text-center gap-4"
            style=style
        >
            <span style="color: var(--muted)"><Upload class="h-6 w-6"/></span>
            <div class="flex flex-col gap-1 max-w-sm">
                <p class="text-base font-semibold" style="color: var(--ink)">"Drop an uncompressed PDF here"</p>
                <p class="text-xs" style="color: var(--muted)">
                    "Bytes stay in local memory. Load the built-in fixture to test split kerning TJ arrays, UTF-16BE metadata, hex whitespace, and decoy resistance."
                </p>
            </div>
            <div class="flex flex-wrap items-center justify-center gap-3 pt-2">
                <button type="button" on:click=move |_| wb.load("sample-hr-memo.pdf", sample_pdf(), Some(default_targets())) class="folio-btn-primary">
                    "Load Sample PDF"
                </button>
                <button type="button" on:click=move |_| { if let Some(el) = input.get() { el.click(); } } class="folio-btn-secondary">
                    "Choose File"
                </button>
            </div>
        </div>
    }
}

const PANEL: &str = "background-color: var(--surface); border: 1px solid var(--line)";

fn alert_view(wb: Wb) -> Option<AnyView> {
    let failed = wb.status() == Some(RedactionStatus::AuditFailed);
    if !(wb.is_blocked() || failed) {
        return None;
    }
    let red = wb.redaction.get();
    let insp = wb.inspection.get();
    let code = red
        .as_ref()
        .and_then(|r| r.error_code)
        .or_else(|| insp.as_ref().and_then(|i| i.error_code))
        .unwrap_or("BLOCKED");
    let message = red
        .as_ref()
        .and_then(|r| r.error_message.clone())
        .or_else(|| insp.as_ref().and_then(|i| i.error_message.clone()))
        .unwrap_or_default();
    Some(view! {
        <div role="alert" class="p-4 rounded-lg flex flex-col gap-1.5" style="background-color: var(--focal-red-soft); border: 1px solid var(--focal-red); color: var(--focal-red)">
            <p class="text-sm font-semibold font-mono-tabular">{format!("BLOCKED · {code}")}</p>
            <p class="text-xs" style="color: var(--ink)">{message}</p>
        </div>
    }.into_any())
}

/// Bytes + inspection currently shown: the redacted output once verified.
fn active(wb: Wb) -> Option<(Arc<Vec<u8>>, Arc<InspectionReport>)> {
    if let Some(red) = wb.redaction.get() {
        if let Some(after) = red.after.clone() {
            return Some((Arc::new(red.redacted.clone()), Arc::new(after)));
        }
    }
    Some((wb.source.get()?, wb.inspection.get()?))
}

fn extracted_view(wb: Wb) -> AnyView {
    let Some((_, insp)) = active(wb) else {
        return ().into_any();
    };
    let lines = extracted_lines(&insp);
    let verified = wb.status() == Some(RedactionStatus::VerifiedClean);
    let notes = insp.decoy_notes.clone();
    view! {
        <div class="flex flex-col gap-3">
            <div class="flex items-center justify-between text-xs font-mono-tabular" style="color: var(--muted)">
                <span>{if verified { "Post-redaction extracted operators" } else { "Extracted content stream operators" }}</span>
                <span>{format!("{} ops", lines.len())}</span>
            </div>
            {if lines.is_empty() {
                view! { <p class="text-xs font-mono-tabular p-4 rounded-lg" style=format!("{PANEL}; color: var(--muted)")>"No uncompressed text operators extracted."</p> }.into_any()
            } else {
                view! { <pre class="p-4 rounded-lg text-xs font-mono-tabular leading-relaxed overflow-x-auto" style=format!("{PANEL}; color: var(--ink)")>{numbered(&lines)}</pre> }.into_any()
            }}
            {(!notes.is_empty()).then(|| view! {
                <div class="p-3 rounded-lg flex flex-col gap-1 text-xs font-mono-tabular" style=format!("{PANEL}; color: var(--muted)")>
                    <span class="font-semibold" style="color: var(--ink)">"Decoy checks"</span>
                    {notes.into_iter().map(|n| view! { <span>{n}</span> }).collect_view()}
                </div>
            })}
        </div>
    }
    .into_any()
}

fn empty_note(text: &'static str) -> AnyView {
    view! { <p class="text-xs p-4 rounded-lg" style=format!("{PANEL}; color: var(--muted)")>{text}</p> }.into_any()
}

/// Hex for a diff cell, capped at 48 bytes so XMP packets stay readable.
fn hex_cell(bytes: &[u8]) -> String {
    const CAP: usize = 48;
    if bytes.len() <= CAP {
        hex_spaced(bytes)
    } else {
        format!("{} … (+{} B)", hex_spaced(&bytes[..CAP]), bytes.len() - CAP)
    }
}

fn hex_view(wb: Wb) -> AnyView {
    let Some(red) = wb.redaction.get() else {
        return empty_note("Click Redact & Verify to inspect exact byte-offset hex diffs.");
    };
    if red.diffs.is_empty() {
        return empty_note("Zero byte ranges were modified.");
    }
    let rows = red.diffs.iter().map(|d| view! {
        <tr class="folio-hairline-b last:border-b-0">
            <td class="px-3 py-2 whitespace-nowrap align-top" style="color: var(--ink)">{d.offset_hex()}</td>
            <td class="px-3 py-2 whitespace-nowrap align-top" style="color: var(--muted)">{d.location.clone()}</td>
            <td class="px-3 py-2 align-top folio-code-wrap" style="color: var(--focal-red)">{hex_cell(&d.before)}</td>
            <td class="px-3 py-2 align-top folio-code-wrap" style="color: var(--earth)">{hex_cell(&d.after)}</td>
        </tr>
    }).collect_view();
    view! {
        <div class="flex flex-col gap-3">
            <div class="overflow-x-auto rounded-lg" style="border: 1px solid var(--line); background-color: var(--surface)">
                <table class="w-full text-left text-xs font-mono-tabular border-collapse">
                    <thead>
                        <tr class="folio-hairline-b" style="color: var(--muted)">
                            <th class="px-3 py-2.5 font-medium">"Offset"</th>
                            <th class="px-3 py-2.5 font-medium">"Region"</th>
                            <th class="px-3 py-2.5 font-medium">"Before"</th>
                            <th class="px-3 py-2.5 font-medium">"After"</th>
                        </tr>
                    </thead>
                    <tbody>{rows}</tbody>
                </table>
            </div>
        </div>
    }
    .into_any()
}

fn meta_view(wb: Wb) -> AnyView {
    let Some((bytes, insp)) = active(wb) else {
        return ().into_any();
    };
    let rows = meta_rows(&bytes, &insp);
    let xmp = xmp_text(&bytes, &insp);
    let body = if rows.is_empty() {
        view! { <tr><td colspan="3" class="px-3 py-3" style="color: var(--muted)">"No Info dictionary entries found."</td></tr> }.into_any()
    } else {
        rows.into_iter().map(|m| view! {
            <tr class="folio-hairline-b last:border-b-0">
                <td class="px-3 py-2 whitespace-nowrap" style="color: var(--ink)">{format!("/{}", m.key)}</td>
                <td class="px-3 py-2 whitespace-nowrap" style="color: var(--muted)">{m.encoding}</td>
                <td class="px-3 py-2 whitespace-pre-wrap" style="color: var(--ink)">{meta_display(&m.value)}</td>
            </tr>
        }).collect_view().into_any()
    };
    view! {
        <div class="flex flex-col gap-4">
            <div class="overflow-x-auto rounded-lg" style="border: 1px solid var(--line); background-color: var(--surface)">
                <table class="w-full text-left text-xs font-mono-tabular border-collapse">
                    <thead>
                        <tr class="folio-hairline-b" style="color: var(--muted)">
                            <th class="px-3 py-2.5 font-medium">"Info Key"</th>
                            <th class="px-3 py-2.5 font-medium">"Encoding"</th>
                            <th class="px-3 py-2.5 font-medium">"Value"</th>
                        </tr>
                    </thead>
                    <tbody>{body}</tbody>
                </table>
            </div>
            {(!xmp.is_empty()).then(|| view! {
                <div class="flex flex-col gap-1.5">
                    <span class="text-xs font-semibold" style="color: var(--ink)">"Embedded XMP packet"</span>
                    <pre class="p-3 rounded-lg text-xs font-mono-tabular overflow-x-auto leading-relaxed" style=format!("{PANEL}; color: var(--ink)")>{xmp}</pre>
                </div>
            })}
        </div>
    }
    .into_any()
}

#[component]
fn InspectPane(wb: Wb, input: NodeRef<html::Input>) -> impl IntoView {
    let tab = wb.tab;
    view! {
        <section aria-label="PDF inspection output" class="col-span-12 lg:col-span-6 folio-surface overflow-hidden flex flex-col min-w-0">
            <Show when=move || wb.source.with(Option::is_some) fallback=move || view! { <DropZone wb=wb input=input/> }>
                <div class="flex flex-wrap items-center justify-between gap-2 px-4 py-2.5 folio-hairline-b" style="background-color: var(--elevated)" role="tablist" aria-label="Workbench inspection views">
                    <div class="flex flex-wrap items-center gap-1">
                        <TabButton label="Extracted Text" selected=Signal::derive(move || tab.get() == Tab::Extracted) on_select=move || tab.set(Tab::Extracted)/>
                        <TabButton label="Byte-Hex Diff" selected=Signal::derive(move || tab.get() == Tab::HexDiff) on_select=move || tab.set(Tab::HexDiff)/>
                        <TabButton label="Metadata & XMP" selected=Signal::derive(move || tab.get() == Tab::Metadata) on_select=move || tab.set(Tab::Metadata)/>
                    </div>
                </div>
                <div class="p-4 flex flex-col gap-4 overflow-x-auto" style="background-color: var(--bg); min-height: 360px">
                    {move || alert_view(wb)}
                    {move || match tab.get() {
                        Tab::Extracted => extracted_view(wb),
                        Tab::HexDiff => hex_view(wb),
                        Tab::Metadata => meta_view(wb),
                    }}
                </div>
            </Show>
        </section>
    }
}

fn status_line(wb: Wb) -> (String, &'static str) {
    let red = wb.redaction.get();
    match red.as_ref().map(|r| r.status) {
        Some(RedactionStatus::VerifiedClean) => (
            "VerifiedClean · 0 matches remaining".to_string(),
            "color: var(--earth)",
        ),
        Some(RedactionStatus::AuditFailed) => (
            format!(
                "AuditFailed · {} matches remaining",
                red.as_ref().map_or(0, |r| r.remaining)
            ),
            "color: var(--focal-red)",
        ),
        _ if wb.is_blocked() => {
            let code = wb
                .inspection
                .with(|i| i.as_ref().and_then(|i| i.error_code))
                .unwrap_or("BLOCKED");
            (format!("BLOCKED · {code}"), "color: var(--focal-red)")
        }
        _ if wb.source.with(Option::is_some) => {
            ("Ready to redact & audit".to_string(), "color: var(--muted)")
        }
        _ => ("No document loaded".to_string(), "color: var(--muted)"),
    }
}

fn audit_rows(red: &RedactionReport) -> AnyView {
    let ink = "color: var(--ink)";
    let sha = format!("{}…", red.sha256_after.chars().take(24).collect::<String>());
    view! {
        <dl class="flex flex-col gap-2 text-xs font-mono-tabular folio-hairline-t pt-3">
            {gate_row("Original", format!("{} B", red.original_len), ink)}
            {gate_row("Redacted", format!("{} B", red.redacted.len()), ink)}
            {gate_row("Overwritten", format!("{} B", red.total_overwritten), "color: var(--earth)")}
            {gate_row("Remaining", format!("{} matches", red.remaining), ok_color(red.remaining == 0))}
            {gate_row("xref exact", if red.xref_preserved { "Yes" } else { "No" }.to_string(), ok_color(red.xref_preserved))}
            <div class="flex flex-col gap-0.5 pt-2 folio-hairline-t">
                <dt style="color: var(--muted)">"SHA-256 (after)"</dt>
                <dd class="folio-code-wrap text-[11px]" style=ink title=red.sha256_after.clone()>{sha}</dd>
            </div>
        </dl>
        {(!red.terms.is_empty()).then(|| view! {
            <div class="folio-hairline-t pt-3 flex flex-col gap-1.5">
                <h3 class="text-xs font-semibold" style=ink>"Per-term check"</h3>
                <ul class="flex flex-col gap-1 text-xs font-mono-tabular">
                    {red.terms.iter().map(|t| view! {
                        <li class="flex justify-between gap-2">
                            <span class="truncate" style=ink>{t.term.clone()}</span>
                            <span class="shrink-0" style=ok_color(t.hits_after == 0)>{format!("{} left", t.hits_after)}</span>
                        </li>
                    }).collect_view()}
                </ul>
            </div>
        })}
    }
    .into_any()
}

#[component]
fn AuditPane(wb: Wb) -> impl IntoView {
    view! {
        <section aria-label="Post-redaction audit and export" class="col-span-12 lg:col-span-3 folio-surface p-4 flex flex-col gap-4 min-w-0">
            <div class="flex flex-col gap-1">
                <h2 class="text-sm font-semibold" style="color: var(--ink)">"Byte Audit Report"</h2>
                <p class="text-xs font-mono-tabular font-semibold" data-testid="audit-status" style=move || status_line(wb).1>
                    {move || status_line(wb).0}
                </p>
            </div>
            {move || wb.redaction.get().map(|red| audit_rows(&red))}
            <div class="folio-hairline-t pt-4 flex flex-col gap-2">
                <button type="button" on:click=move |_| wb.download_pdf()
                    disabled=move || wb.status() != Some(RedactionStatus::VerifiedClean)
                    class="folio-btn-primary w-full text-xs" style="min-height: 42px">
                    <Download class="h-4 w-4"/>
                    <span>"Download Redacted PDF"</span>
                </button>
                <button type="button" on:click=move |_| wb.export_json()
                    disabled=move || wb.source.with(Option::is_none)
                    class="folio-btn-secondary w-full text-xs" style="min-height: 42px">
                    <FileJson class="h-4 w-4"/>
                    <span>"Export Audit JSON"</span>
                </button>
            </div>
        </section>
    }
}

#[component]
pub fn Workbench() -> impl IntoView {
    let wb = Wb::new();
    let input: NodeRef<html::Input> = NodeRef::new();
    view! {
        <div class="folio-wrap py-8 md:py-10 flex flex-col gap-6" style="font-size: 14px">
            <Toolbar wb=wb input=input/>
            <Show when=move || wb.notice.with(|n| !n.is_empty())>
                <div role="status" class="px-4 py-3 rounded-lg text-xs font-mono-tabular" style="background-color: var(--elevated); border: 1px solid var(--line); color: var(--ink)">
                    {move || wb.notice.get()}
                </div>
            </Show>
            <div class="folio-grid-12 items-start gap-6">
                <TargetsPane wb=wb/>
                <InspectPane wb=wb input=input/>
                <AuditPane wb=wb/>
            </div>
        </div>
    }
}
