//! 404 page (port of `app/not-found.tsx`).

use leptos::prelude::*;
use leptos_router::components::A;

use crate::icons::{ArrowRight, ArrowUpRight};
use crate::site::GITHUB_REPO;

#[component]
pub fn NotFound() -> impl IntoView {
    view! {
        <section class="folio-section py-24">
            <div class="folio-wrap flex flex-col items-start gap-6" style="max-width: 60ch">
                <p class="text-sm font-mono-tabular" style="color: var(--focal-red)">
                    "404 · Route not found"
                </p>
                <h1 class="folio-heading-xl" style="color: var(--ink)">
                    "This page does not exist in the static export."
                </h1>
                <p class="folio-prose" style="color: var(--muted)">
                    "Folio ships four static routes: the launch overview, the zero-upload PDF workbench, CLI documentation, and the security threat model."
                </p>
                <div class="flex flex-wrap items-center gap-3 pt-2">
                    <A href="/" attr:class="folio-btn-primary">
                        <span>
                            "Return Home"
                        </span>
                        <ArrowRight class="h-4 w-4"/>
                    </A>
                    <A href="/workbench" attr:class="folio-btn-secondary">
                        "Open Workbench"
                    </A>
                    <a href=GITHUB_REPO target="_blank" rel="noopener noreferrer" class="folio-btn-secondary">
                        <span>
                            "GitHub"
                        </span>
                        <ArrowUpRight class="h-4 w-4"/>
                    </a>
                </div>
            </div>
        </section>

    }
}
