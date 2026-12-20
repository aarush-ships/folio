//! Landing-page workbench preview (port of `workbench-preview.tsx`), fed by the
//! real Rust engine running on the built-in fixture.

use std::sync::Arc;

use folio_core::fixtures::{sample_pdf, SAMPLE_TARGETS};
use folio_core::report::{decoy_notes, hex_spaced, redact_report, RedactionReport};
use folio_core::RedactOptions;
use leptos::prelude::*;
use leptos_router::components::A;

use crate::icons::ArrowRight;
use crate::model::{clip, default_targets, extracted_lines, meta_display, meta_rows, numbered};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Extracted,
    HexDiff,
    Metadata,
}

#[component]
pub fn TabButton(
    label: &'static str,
    #[prop(into)] selected: Signal<bool>,
    on_select: impl Fn() + 'static,
) -> impl IntoView {
    view! {
        <button type="button" role="tab" aria-selected=move || selected.get().to_string()
            on:click=move |_| on_select() class="folio-tab-btn">
            {label}
        </button>
    }
}

fn extracted_pane(result: &RedactionReport) -> AnyView {
    let lines = result
        .after
        .as_ref()
        .map(extracted_lines)
        .unwrap_or_default();
    view! {
        <div class="flex flex-col gap-3">
            <div class="flex items-center justify-between text-xs font-mono-tabular" style="color: var(--muted)">
                <span>"Post-redaction stream extraction (Tj, TJ, ', \", hex)"</span>
                <span>{format!("{} ops", lines.len())}</span>
            </div>
            <pre class="p-4 rounded-lg text-xs font-mono-tabular leading-relaxed overflow-x-auto" style="background-color: var(--surface); border: 1px solid var(--line); color: var(--ink)">
                {numbered(&lines)}
            </pre>
        </div>
    }
    .into_any()
}

fn hex_pane(result: &RedactionReport) -> AnyView {
    let rows = result.diffs.iter().take(6).map(|d| {
        view! {
            <tr class="folio-hairline-b last:border-b-0">
                <td class="px-3 py-2.5 whitespace-nowrap" style="color: var(--ink)">{d.offset_hex()}</td>
                <td class="px-3 py-2.5 whitespace-nowrap" style="color: var(--muted)">{d.location.clone()}</td>
                <td class="px-3 py-2.5 whitespace-nowrap" style="color: var(--focal-red)">{clip(&hex_spaced(&d.before), 23)}</td>
                <td class="px-3 py-2.5 whitespace-nowrap" style="color: var(--earth)">{clip(&hex_spaced(&d.after), 23)}</td>
            </tr>
        }
    }).collect_view();
    view! {
        <div class="flex flex-col gap-3">
            <div class="flex items-center justify-between text-xs font-mono-tabular" style="color: var(--muted)">
                <span>{format!("Showing first 6 of {} contiguous byte ranges", result.diffs.len())}</span>
                <span>{format!("{} bytes overwritten", result.total_overwritten)}</span>
            </div>
            <div class="overflow-x-auto rounded-lg" style="border: 1px solid var(--line); background-color: var(--surface)">
                <table class="w-full text-left text-xs font-mono-tabular border-collapse">
                    <thead>
                        <tr class="folio-hairline-b" style="color: var(--muted)">
                            <th class="px-3 py-2.5 font-medium">"Offset"</th>
                            <th class="px-3 py-2.5 font-medium">"Region"</th>
                            <th class="px-3 py-2.5 font-medium">"Before (hex)"</th>
                            <th class="px-3 py-2.5 font-medium">"After (hex)"</th>
                        </tr>
                    </thead>
                    <tbody>{rows}</tbody>
                </table>
            </div>
        </div>
    }
    .into_any()
}

fn meta_pane(result: &RedactionReport) -> AnyView {
    let rows = result
        .after
        .as_ref()
        .map(|after| meta_rows(&result.redacted, after))
        .unwrap_or_default();
    let body = rows.into_iter().map(|m| {
        view! {
            <tr class="folio-hairline-b last:border-b-0">
                <td class="px-3 py-2.5 whitespace-nowrap" style="color: var(--ink)">{format!("/{}", m.key)}</td>
                <td class="px-3 py-2.5 whitespace-nowrap" style="color: var(--muted)">{m.encoding}</td>
                <td class="px-3 py-2.5 whitespace-pre" style="color: var(--earth)">{meta_display(&m.value)}</td>
            </tr>
        }
    }).collect_view();
    view! {
        <div class="flex flex-col gap-4">
            <div class="overflow-x-auto rounded-lg" style="border: 1px solid var(--line); background-color: var(--surface)">
                <table class="w-full text-left text-xs font-mono-tabular border-collapse">
                    <thead>
                        <tr class="folio-hairline-b" style="color: var(--muted)">
                            <th class="px-3 py-2.5 font-medium">"Key"</th>
                            <th class="px-3 py-2.5 font-medium">"Encoding"</th>
                            <th class="px-3 py-2.5 font-medium">"Value after excision"</th>
                        </tr>
                    </thead>
                    <tbody>{body}</tbody>
                </table>
            </div>
        </div>
    }
    .into_any()
}

#[component]
pub fn WorkbenchPreview() -> impl IntoView {
    let sample = sample_pdf();
    let result = Arc::new(redact_report(
        &sample,
        &default_targets(),
        RedactOptions::default(),
    ));
    let notes = decoy_notes(&sample);
    let tab = RwSignal::new(Tab::Extracted);
    let pane_result = Arc::clone(&result);

    view! {
        <div class="folio-surface overflow-hidden">
            <div class="flex flex-wrap items-center justify-between gap-4 px-5 py-3 folio-hairline-b" style="background-color: var(--elevated)">
                <div class="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs font-mono-tabular">
                    <span class="font-semibold" style="color: var(--ink)">"sample-hr-memo.pdf"</span>
                    <span style="color: var(--muted)">"·"</span>
                    <span style="color: var(--muted)">{format!("{} bytes", result.original_len)}</span>
                    <span style="color: var(--muted)">"·"</span>
                    <span style="color: var(--earth)">
                        {format!("Audit: {} ({} remaining)", result.status.as_str(), result.remaining)}
                    </span>
                </div>
                <div class="flex items-center gap-1" role="tablist" aria-label="Preview workbench views">
                    <TabButton label="Extracted Text" selected=Signal::derive(move || tab.get() == Tab::Extracted) on_select=move || tab.set(Tab::Extracted)/>
                    <TabButton label="Byte-Hex Diff" selected=Signal::derive(move || tab.get() == Tab::HexDiff) on_select=move || tab.set(Tab::HexDiff)/>
                    <TabButton label="Metadata & XMP" selected=Signal::derive(move || tab.get() == Tab::Metadata) on_select=move || tab.set(Tab::Metadata)/>
                </div>
            </div>
            <div class="grid grid-cols-1 lg:grid-cols-12">
                <div class="lg:col-span-4 p-5 folio-hairline-b lg:border-b-0 lg:border-r flex flex-col gap-5" style="border-color: var(--line)">
                    <div class="flex flex-col gap-2">
                        <h3 class="text-sm font-semibold" style="color: var(--ink)">
                            {format!("Targets excised ({})", SAMPLE_TARGETS.len())}
                        </h3>
                        <ul class="flex flex-col gap-1.5 text-xs font-mono-tabular">
                            {result.terms.iter().map(|t| view! {
                                <li class="flex items-center justify-between gap-2 py-1 folio-hairline-b">
                                    <span class="truncate" style="color: var(--ink)">{t.term.clone()}</span>
                                    <span style="color: var(--earth)" class="shrink-0">
                                        {format!("{} hits → {}", t.hits_before, t.hits_after)}
                                    </span>
                                </li>
                            }).collect_view()}
                        </ul>
                    </div>
                    <div class="flex flex-col gap-1 text-xs" style="color: var(--muted)">
                        <span>"Decoy checks passed:"</span>
                        {notes.into_iter().map(|note| view! {
                            <p class="font-mono-tabular" style="font-size: 0.75rem">{note}</p>
                        }).collect_view()}
                    </div>
                    <div class="mt-auto pt-2">
                        <A href="/workbench" attr:class="folio-btn-secondary w-full justify-between">
                            <span>"Inspect in full workbench"</span>
                            <ArrowRight class="h-4 w-4"/>
                        </A>
                    </div>
                </div>
                <div class="lg:col-span-8 p-5 overflow-x-auto" style="background-color: var(--bg)">
                    {move || match tab.get() {
                        Tab::Extracted => extracted_pane(&pane_result),
                        Tab::HexDiff => hex_pane(&pane_result),
                        Tab::Metadata => meta_pane(&pane_result),
                    }}
                </div>
            </div>
        </div>
    }
}
