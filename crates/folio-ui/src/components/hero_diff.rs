//! Landing-page live byte excision preview (port of `hero-diff-preview.tsx`),
//! computed by the real Rust engine on the built-in fixture.

use folio_core::fixtures::sample_pdf;
use folio_core::report::{ascii_preview, hex_spaced, redact_report, ByteDiff, RedactionReport};
use folio_core::RedactOptions;
use leptos::prelude::*;

const SAMPLE_PRESETS: [&str; 3] = ["123-45-6789", "Elena Rostova", "ACCT-9941-8820"];

fn primary_diff(report: &RedactionReport) -> Option<ByteDiff> {
    report
        .diffs
        .iter()
        .find(|d| d.location.starts_with("stream"))
        .or_else(|| report.diffs.first())
        .cloned()
}

fn preset_style(active: bool) -> &'static str {
    if active {
        "min-height: 34px; background-color: var(--earth); color: var(--on-earth); border: 1px solid var(--earth); cursor: pointer"
    } else {
        "min-height: 34px; background-color: var(--elevated); color: var(--ink); border: 1px solid var(--line); cursor: pointer"
    }
}

fn mode_color(before: bool) -> &'static str {
    if before {
        "color: var(--focal-red)"
    } else {
        "color: var(--earth)"
    }
}

#[component]
pub fn HeroDiffPreview() -> impl IntoView {
    let selected = RwSignal::new(SAMPLE_PRESETS[0].to_string());
    let before = RwSignal::new(false);
    let report = Memo::new(move |_| {
        let term = selected.get();
        redact_report(&sample_pdf(), &[term], RedactOptions::default())
    });
    let diff = Memo::new(move |_| report.with(primary_diff));

    let before_hex = move || {
        diff.get()
            .map(|d| hex_spaced(&d.before))
            .unwrap_or_default()
    };
    let after_hex = move || diff.get().map(|d| hex_spaced(&d.after)).unwrap_or_default();
    let width = move || diff.get().map_or(selected.get().len(), |d| d.before.len());

    view! {
        <div class="folio-surface folio-hero-reveal p-5 sm:p-6 flex flex-col gap-5" data-testid="hero-diff-preview">
            <div class="flex flex-wrap items-center justify-between gap-3 folio-hairline-b pb-4">
                <div class="flex flex-col gap-0.5 min-w-0">
                    <span class="text-sm font-semibold" style="color: var(--ink)">"Live byte excision preview"</span>
                    <span class="text-xs font-mono-tabular" style="color: var(--muted)">
                        {move || format!("sample-hr-memo.pdf · {} bytes · xref intact", report.with(|r| r.original_len))}
                    </span>
                </div>
                <div class="flex items-center gap-1 p-1 rounded-lg" style="background-color: var(--elevated)" role="tablist" aria-label="Inspect redaction state">
                    <button type="button" role="tab" aria-selected=move || before.get().to_string() on:click=move |_| before.set(true)
                        class="folio-tab-btn text-xs" style="min-height: 34px; padding-inline: 12px">
                        "Original"
                    </button>
                    <button type="button" role="tab" aria-selected=move || (!before.get()).to_string() on:click=move |_| before.set(false)
                        class="folio-tab-btn text-xs" style="min-height: 34px; padding-inline: 12px">
                        "Excised 0x20"
                    </button>
                </div>
            </div>

            <div class="flex flex-wrap items-center gap-2">
                <span class="text-xs mr-1" style="color: var(--muted)">"Target:"</span>
                {SAMPLE_PRESETS.iter().map(|term| {
                    let term = term.to_string();
                    let t1 = term.clone();
                    let t2 = term.clone();
                    let t3 = term.clone();
                    view! {
                        <button type="button" on:click=move |_| selected.set(t1.clone())
                            class="font-mono-tabular text-xs rounded-md px-3 transition-colors"
                            style=move || preset_style(selected.get() == t2)
                            aria-pressed=move || (selected.get() == t3).to_string()>
                            {term}
                        </button>
                    }
                }).collect_view()}
            </div>

            <div class="p-4 rounded-lg flex flex-col gap-4 overflow-x-auto" style="background-color: var(--bg); border: 1px solid var(--line)">
                <div class="flex items-center justify-between gap-4 text-xs font-mono-tabular">
                    <span style="color: var(--muted)">
                        {move || diff.get().map_or_else(
                            || "offset 0x0000 · stream:TJ".to_string(),
                            |d| format!("offset {} · {}", d.offset_hex(), d.location),
                        )}
                    </span>
                    <span style=move || mode_color(before.get())>
                        {move || if before.get() {
                            let hits = report.with(|r| r.terms.first().map_or(1, |t| t.hits_before));
                            format!("{hits} match(es) live in bytes")
                        } else {
                            format!("{} matches remaining", report.with(|r| r.remaining))
                        }}
                    </span>
                </div>

                <div class="flex flex-col gap-2 font-mono-tabular text-xs sm:text-[13px]">
                    <div class="flex flex-col gap-1">
                        <span style="color: var(--muted)">
                            {move || if before.get() { "Hex bytes (unredacted):" } else { "Hex bytes (before -> after):" }}
                        </span>
                        {move || if before.get() {
                            view! {
                                <div class="p-3 rounded-md folio-code-wrap" style="background-color: var(--focal-red-soft); color: var(--focal-red); border: 1px solid var(--line)">
                                    {before_hex()}
                                </div>
                            }.into_any()
                        } else {
                            view! {
                                <div class="flex flex-col gap-1.5">
                                    <div class="px-3 py-2 rounded-md folio-code-wrap" style="background-color: var(--focal-red-soft); color: var(--focal-red)">
                                        <span class="text-[11px] mr-2 opacity-80">"BEFORE"</span>
                                        {before_hex()}
                                    </div>
                                    <div class="px-3 py-2 rounded-md folio-code-wrap" style="background-color: var(--earth-soft); color: var(--earth)">
                                        <span class="text-[11px] mr-2 opacity-80">"AFTER\u{a0}"</span>
                                        {after_hex()}
                                    </div>
                                </div>
                            }.into_any()
                        }}
                    </div>
                    <div class="flex flex-col gap-1 pt-1">
                        <span style="color: var(--muted)">
                            {move || format!("ASCII stream slice ({} bytes, exact length preserved):", width())}
                        </span>
                        <div class="px-3 py-2 rounded-md folio-code-wrap whitespace-pre-wrap" style="background-color: var(--surface); border: 1px solid var(--line); color: var(--ink)">
                            {move || {
                                let d = diff.get();
                                match (before.get(), d) {
                                    (true, Some(d)) => ascii_preview(&d.before),
                                    (false, Some(d)) => ascii_preview(&d.after),
                                    (true, None) => selected.get(),
                                    (false, None) => " ".repeat(selected.get().len()),
                                }
                            }}
                        </div>
                    </div>
                </div>
            </div>

            <div class="grid grid-cols-3 gap-3 pt-1 text-xs">
                <div class="flex flex-col gap-0.5">
                    <span style="color: var(--muted)">"Bytes overwritten"</span>
                    <span class="font-mono-tabular font-semibold text-sm" style="color: var(--ink)">
                        {move || format!("{} B", report.with(|r| r.total_overwritten))}
                    </span>
                </div>
                <div class="flex flex-col gap-0.5">
                    <span style="color: var(--muted)">"xref offsets"</span>
                    <span class="font-mono-tabular font-semibold text-sm" style="color: var(--earth)">
                        {move || if report.with(|r| r.xref_preserved) { "Exact match" } else { "Drifted" }}
                    </span>
                </div>
                <div class="flex flex-col gap-0.5">
                    <span style="color: var(--muted)">"Post-audit"</span>
                    <span class="font-mono-tabular font-semibold text-sm" style=move || mode_color(before.get())>
                        {move || if before.get() { "Pending".to_string() } else { format!("{} remaining", report.with(|r| r.remaining)) }}
                    </span>
                </div>
            </div>
        </div>
    }
}
