//! Site chrome: sticky header, footer, and the theme toggle.

use leptos::prelude::*;
use leptos_router::components::A;

use crate::icons::{Menu, Moon, Sun, X};
use crate::platform;
use crate::site::{GITHUB_PROFILE, GITHUB_REPO, NAV_LINKS, SITE_AUTHOR, SITE_NAME};

/// Global theme signal (`true` = dark), provided by `App`.
#[derive(Clone, Copy)]
pub struct Theme(pub RwSignal<bool>);

#[component]
pub fn ThemeToggle() -> impl IntoView {
    let Theme(dark) = expect_context::<Theme>();
    let toggle = move |_| {
        let next = !dark.get_untracked();
        dark.set(next);
        platform::apply_theme(next, true);
    };
    view! {
        <button
            type="button"
            on:click=toggle
            class="folio-btn-secondary px-3 text-sm"
            style="min-height: 40px"
            aria-label=move || if dark.get() { "Switch to light theme" } else { "Switch to dark theme" }
            data-testid="theme-toggle"
        >
            {move || if dark.get() {
                view! { <Sun class="h-4 w-4"/> <span>"Light mode"</span> }.into_any()
            } else {
                view! { <Moon class="h-4 w-4"/> <span>"Dark mode"</span> }.into_any()
            }}
        </button>
    }
}

#[component]
pub fn SiteHeader() -> impl IntoView {
    let menu_open = RwSignal::new(false);
    let close = move |_| menu_open.set(false);
    view! {
        <header
            class="folio-header-sticky sticky top-0 z-40 folio-hairline-b"
            style="background-color: color-mix(in srgb, var(--bg) 92%, transparent); backdrop-filter: blur(8px)"
        >
            <div class="folio-wrap flex items-center justify-between gap-8" style="min-height: 64px">
                <A href="/" exact=true attr:class="text-xl font-semibold tracking-tight whitespace-nowrap shrink-0" attr:style="color: var(--ink)" on:click=close>
                    {SITE_NAME}
                </A>
                <nav aria-label="Primary navigation" class="hidden sm:flex items-center gap-6">
                    {NAV_LINKS.iter().map(|link| view! {
                        <A href=link.href attr:class="folio-nav-link">{link.label}</A>
                    }).collect_view()}
                </nav>
                <div class="flex items-center gap-2 shrink-0">
                    <a
                        href=GITHUB_REPO
                        target="_blank"
                        rel="noopener noreferrer"
                        class="hidden sm:inline-flex folio-btn-secondary"
                        style="min-height: 40px; padding-inline: 16px; font-size: 0.875rem"
                    >
                        "GitHub"
                    </a>
                    <button
                        type="button"
                        on:click=move |_| menu_open.update(|open| *open = !*open)
                        class="sm:hidden folio-btn-secondary"
                        style="min-height: 44px; min-width: 44px; padding-inline: 0"
                        aria-expanded=move || menu_open.get().to_string()
                        aria-controls="mobile-nav"
                        aria-label=move || if menu_open.get() { "Close navigation menu" } else { "Open navigation menu" }
                    >
                        {move || if menu_open.get() {
                            view! { <X class="h-5 w-5"/> }.into_any()
                        } else {
                            view! { <Menu class="h-5 w-5"/> }.into_any()
                        }}
                    </button>
                </div>
            </div>
            <Show when=move || menu_open.get()>
                <nav id="mobile-nav" aria-label="Mobile navigation" class="sm:hidden folio-hairline-t" style="background-color: var(--bg)">
                    <div class="folio-wrap py-4 flex flex-col gap-1">
                        {NAV_LINKS.iter().map(|link| view! {
                            <A href=link.href attr:class="folio-nav-link justify-start px-2" on:click=close>
                                {link.label}
                            </A>
                        }).collect_view()}
                        <a href=GITHUB_REPO target="_blank" rel="noopener noreferrer" class="folio-nav-link justify-start px-2" on:click=close>
                            "GitHub"
                        </a>
                    </div>
                </nav>
            </Show>
        </header>
    }
}

#[component]
pub fn SiteFooter() -> impl IntoView {
    view! {
        <footer class="folio-hairline-t" style="background-color: var(--bg)">
            <div class="folio-wrap py-12 flex flex-col gap-8">
                <div class="flex flex-col md:flex-row md:items-start md:justify-between gap-8">
                    <div class="flex flex-col gap-2 max-w-md">
                        <A href="/" exact=true attr:class="text-lg font-semibold tracking-tight w-fit" attr:style="color: var(--ink)">
                            {SITE_NAME}
                        </A>
                        <p class="text-sm" style="color: var(--muted)">
                            "Zero-upload PDF inspector and byte-verified equal-length redactor. MIT licensed, built entirely in Rust — web, desktop and Android from one codebase."
                        </p>
                    </div>
                    <div class="flex flex-wrap items-center gap-x-6 gap-y-2 text-sm">
                        {NAV_LINKS.iter().map(|link| view! {
                            <A href=link.href attr:class="folio-nav-link px-0">{link.label}</A>
                        }).collect_view()}
                        <a href=GITHUB_REPO target="_blank" rel="noopener noreferrer" class="folio-nav-link px-0">
                            "GitHub"
                        </a>
                        <ThemeToggle/>
                    </div>
                </div>
                <div class="folio-hairline-t pt-6 flex flex-col sm:flex-row sm:items-center sm:justify-between gap-2 text-xs" style="color: var(--muted)">
                    <p>
                        "Created by "
                        <a href=GITHUB_PROFILE target="_blank" rel="noopener noreferrer" class="underline underline-offset-4" style="color: var(--ink)">
                            {SITE_AUTHOR}
                        </a>
                        " · Source at "
                        <a href=GITHUB_REPO target="_blank" rel="noopener noreferrer" class="underline underline-offset-4 folio-code-wrap" style="color: var(--ink)">
                            "github.com/aarush-ships/folio"
                        </a>
                    </p>
                    <p>{format!("{} · Zero uploads · Zero telemetry", platform::runtime_label())}</p>
                </div>
            </div>
        </footer>
    }
}
