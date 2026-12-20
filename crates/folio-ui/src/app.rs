//! Root component and routes.

use leptos::prelude::*;
use leptos_router::components::{Route, Router, Routes};
use leptos_router::path;

use crate::components::shell::{SiteFooter, SiteHeader, Theme};
use crate::components::workbench::Workbench;
use crate::pages::{docs::DocsPage, home::HomePage, not_found::NotFound, security::SecurityPage};
use crate::platform;
use crate::site::BASE;

#[component]
pub fn App() -> impl IntoView {
    let dark = RwSignal::new(platform::initial_dark());
    platform::apply_theme(dark.get_untracked(), false);
    provide_context(Theme(dark));

    view! {
        <Router base=BASE>
            <a href="#main-content" class="sr-only focus:not-sr-only focus:fixed focus:top-3 focus:left-3 focus:z-50 folio-btn-primary">
                "Skip to main content"
            </a>
            <SiteHeader/>
            <main id="main-content" class="flex-1">
                <Routes fallback=|| view! { <NotFound/> }>
                    <Route path=path!("/") view=HomePage/>
                    <Route path=path!("/workbench") view=Workbench/>
                    <Route path=path!("/docs") view=DocsPage/>
                    <Route path=path!("/security") view=SecurityPage/>
                </Routes>
            </main>
            <SiteFooter/>
        </Router>
    }
}
