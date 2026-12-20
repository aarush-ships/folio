//! Folio UI entry point: a Leptos client-side app compiled to WebAssembly.
//! The same bundle runs on the static web build and inside the Tauri shells.

mod app;
mod components;
mod icons;
mod model;
mod pages;
mod platform;
mod site;

fn main() {
    console_error_panic_hook::set_once();
    platform::install_external_link_handler();
    leptos::mount::mount_to_body(app::App);
}
