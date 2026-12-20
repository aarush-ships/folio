//! Thin platform layer: browser APIs on the web, Tauri plugins inside the
//! desktop and Android shells (`window.__TAURI__`, enabled by `withGlobalTauri`).

use js_sys::{Array, Function, Object, Promise, Reflect, Uint8Array};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

const THEME_KEY: &str = "folio-theme";

fn window() -> Option<web_sys::Window> {
    web_sys::window()
}

fn get(target: &JsValue, key: &str) -> Option<JsValue> {
    Reflect::get(target, &JsValue::from_str(key))
        .ok()
        .filter(|v| !v.is_undefined() && !v.is_null())
}

fn tauri_fn(path: &[&str]) -> Option<(JsValue, Function)> {
    let mut parent: JsValue = window()?.into();
    let mut current = get(&parent, "__TAURI__")?;
    for key in path {
        parent = current.clone();
        current = get(&current, key)?;
    }
    let func = current.dyn_into::<Function>().ok()?;
    Some((parent, func))
}

/// `true` inside the Tauri desktop or mobile shell.
pub fn is_tauri() -> bool {
    window()
        .and_then(|w| get(&w.into(), "__TAURI__"))
        .is_some()
}

/// Human label for the runtime the UI is executing in.
pub fn runtime_label() -> &'static str {
    if is_tauri() {
        "Native app"
    } else {
        "Browser"
    }
}

async fn call_promise(this: &JsValue, func: &Function, args: &Array) -> Result<JsValue, String> {
    let value = func.apply(this, args).map_err(js_err)?;
    let promise: Promise = value.dyn_into().map_err(js_err)?;
    JsFuture::from(promise).await.map_err(js_err)
}

fn js_err(value: JsValue) -> String {
    value
        .as_string()
        .or_else(|| {
            value
                .dyn_ref::<js_sys::Error>()
                .map(|e| String::from(e.message()))
        })
        .unwrap_or_else(|| "Unknown platform error".to_string())
}

async fn tauri_save(name: &str, bytes: &[u8]) -> Result<Option<String>, String> {
    let (dialog_this, save) = tauri_fn(&["dialog", "save"]).ok_or("Save dialog unavailable")?;
    let opts = Object::new();
    Reflect::set(&opts, &"defaultPath".into(), &name.into()).map_err(js_err)?;
    let chosen = call_promise(&dialog_this, &save, &Array::of1(&opts)).await?;
    let Some(path) = chosen.as_string() else {
        return Ok(None);
    };
    let (fs_this, write) = tauri_fn(&["fs", "writeFile"]).ok_or("File system unavailable")?;
    let data = Uint8Array::from(bytes);
    call_promise(&fs_this, &write, &Array::of2(&path.clone().into(), &data)).await?;
    Ok(Some(path))
}

fn browser_download(name: &str, bytes: &[u8], mime: &str) -> Result<(), String> {
    let document = window()
        .and_then(|w| w.document())
        .ok_or("No document")?;
    let parts = Array::of1(&Uint8Array::from(bytes));
    let props = web_sys::BlobPropertyBag::new();
    props.set_type(mime);
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &props).map_err(js_err)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(js_err)?;
    let anchor: web_sys::HtmlAnchorElement = document
        .create_element("a")
        .map_err(js_err)?
        .dyn_into()
        .map_err(|_| "anchor cast failed".to_string())?;
    anchor.set_href(&url);
    anchor.set_download(name);
    anchor.click();
    web_sys::Url::revoke_object_url(&url).map_err(js_err)?;
    Ok(())
}

/// Save bytes locally: native save dialog in Tauri, a Blob download in browsers.
/// Returns a short status message for the UI.
pub async fn save_bytes(name: &str, bytes: &[u8], mime: &str) -> Result<String, String> {
    if is_tauri() {
        return match tauri_save(name, bytes).await? {
            Some(path) => Ok(format!("Saved {path}")),
            None => Ok("Save cancelled".to_string()),
        };
    }
    browser_download(name, bytes, mime)?;
    Ok(format!("Downloaded {name}"))
}

/// Open an external URL in the system browser (Tauri) or a new tab (web).
pub fn open_external(url: &str) {
    if let Some((this, open)) = tauri_fn(&["opener", "openUrl"]) {
        let _ = open.call1(&this, &url.into());
        return;
    }
    if let Some(w) = window() {
        let _ = w.open_with_url_and_target(url, "_blank");
    }
}

/// Route every `target="_blank"` link through [`open_external`] inside Tauri,
/// whose webview would otherwise ignore new-window requests.
pub fn install_external_link_handler() {
    if !is_tauri() {
        return;
    }
    let Some(document) = window().and_then(|w| w.document()) else {
        return;
    };
    let handler = Closure::<dyn FnMut(web_sys::MouseEvent)>::new(|event: web_sys::MouseEvent| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok())
        else {
            return;
        };
        let Ok(Some(link)) = target.closest("a[target=\"_blank\"]") else {
            return;
        };
        if let Some(href) = link.get_attribute("href") {
            if href.starts_with("http") {
                event.prevent_default();
                open_external(&href);
            }
        }
    });
    let _ = document.add_event_listener_with_callback("click", handler.as_ref().unchecked_ref());
    handler.forget();
}

fn storage() -> Option<web_sys::Storage> {
    window()?.local_storage().ok().flatten()
}

fn prefers_dark() -> bool {
    window()
        .and_then(|w| w.match_media("(prefers-color-scheme: dark)").ok().flatten())
        .is_some_and(|m| m.matches())
}

/// Initial theme: stored preference, else the OS colour scheme.
pub fn initial_dark() -> bool {
    match storage().and_then(|s| s.get_item(THEME_KEY).ok().flatten()) {
        Some(v) => v == "dark",
        None => prefers_dark(),
    }
}

/// Apply and persist the theme on `<html>`.
pub fn apply_theme(dark: bool, persist: bool) {
    if let Some(root) = window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    {
        let _ = root.class_list().toggle_with_force("dark", dark);
    }
    if persist {
        if let Some(s) = storage() {
            let _ = s.set_item(THEME_KEY, if dark { "dark" } else { "light" });
        }
    }
}

/// Current UTC time as an ISO-8601 string.
pub fn now_iso() -> String {
    String::from(js_sys::Date::new_0().to_iso_string())
}

/// Read a browser `File` into memory.
pub async fn read_file(file: &web_sys::File) -> Result<Vec<u8>, String> {
    let buffer = JsFuture::from(file.array_buffer()).await.map_err(js_err)?;
    Ok(Uint8Array::new(&buffer).to_vec())
}


/// Yield to the browser for one frame so pending UI updates paint.
pub async fn next_frame() {
    let promise = Promise::new(&mut |resolve, _reject| {
        if let Some(w) = window() {
            let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 16);
        }
    });
    let _ = JsFuture::from(promise).await;
}
