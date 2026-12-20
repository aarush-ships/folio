//! Four-stage pipeline diagram (port of `components/architecture-diagram.tsx`).

use leptos::prelude::*;

use crate::site::asset;

struct Stage {
    index: &'static str,
    title: &'static str,
    detail: &'static str,
    outcome: &'static str,
    is_danger: bool,
}

const STAGES: [Stage; 4] = [
    Stage {
        index: "01",
        title: "Structural Gate",
        detail: "Validates %PDF-x.y header and xref offsets. Rejects /Encrypt dictionaries and PDF 1.5+ /ObjStm streams.",
        outcome: "BLOCKED on encrypted or /ObjStm",
        is_danger: true,
    },
    Stage {
        index: "02",
        title: "Stream Filter Gate",
        detail: "String-aware dictionary scan ignores literal decoys like (endstream) and /Note (<< /Filter ... >>).",
        outcome: "BLOCKED on Flate / LZW / ASCII85",
        is_danger: true,
    },
    Stage {
        index: "03",
        title: "In-Place 0x20 Excision",
        detail: "Overwrites matching bytes in Tj, split TJ arrays, ', \", hex strings, Info metadata, and XMP packets.",
        outcome: "Preserves exact xref & /Length",
        is_danger: false,
    },
    Stage {
        index: "04",
        title: "Fail-Closed Byte Audit",
        detail: "Re-scans raw bytes, decoded streams, metadata, and XMP. Aborts output if even 1 byte remains.",
        outcome: "VerifiedClean: 0 bytes remaining",
        is_danger: false,
    },
];

fn stage_style(stage: &Stage) -> String {
    let bg = if stage.index == "04" {
        "var(--elevated)"
    } else {
        "var(--bg)"
    };
    let border = if stage.index == "03" || stage.index == "04" {
        "1px solid var(--earth)"
    } else {
        "1px solid var(--line)"
    };
    format!("background-color: {bg}; border: {border}")
}

#[component]
pub fn ArchitectureDiagram() -> impl IntoView {
    view! {
        <div class="folio-surface p-6 md:p-8 flex flex-col gap-6">
            <div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-4">
                {STAGES.iter().map(|stage| view! {
                    <div class="flex flex-col justify-between gap-4 p-4 rounded-lg" style=stage_style(stage)>
                        <div class="flex flex-col gap-2">
                            <span class="font-mono-tabular text-xs" style="color: var(--muted)">
                                "Stage " {stage.index}
                            </span>
                            <h3 class="folio-heading-md" style="font-size: 1.0625rem; color: var(--ink)">
                                {stage.title}
                            </h3>
                            <p class="text-sm" style="color: var(--muted)">{stage.detail}</p>
                        </div>
                        <p
                            class="font-mono-tabular text-xs pt-2 folio-hairline-t"
                            style=if stage.is_danger { "color: var(--focal-red)" } else { "color: var(--earth)" }
                        >
                            {stage.outcome}
                        </p>
                    </div>
                }).collect_view()}
            </div>
            <div class="flex flex-wrap items-center justify-between gap-3 text-xs" style="color: var(--muted)">
                <span class="font-mono-tabular">"Invariant: redacted.len() == original.len()"</span>
                <a href=asset("/architecture.svg") target="_blank" rel="noopener noreferrer" class="underline underline-offset-4" style="color: var(--ink)">
                    "Open standalone architecture SVG"
                </a>
            </div>
        </div>
    }
}
