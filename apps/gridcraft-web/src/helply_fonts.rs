//! Helply: fonts the host page stored from the user's own computer (IndexedDB `wordcraft`/`fonts`,
//! shared with the word processor on the same site) plus the embedded Bengali faces go into the
//! font catalog before the first frame. Every failure is logged and skipped.

use wasm_bindgen::JsCast as _;
use wasm_bindgen::JsValue;
use wasm_bindgen::closure::Closure;
use web_sys::{IdbDatabase, IdbRequest};

fn js(e: JsValue) -> String {
    format!("{e:?}")
}

async fn done(req: &IdbRequest) -> Result<JsValue, String> {
    let promise = js_sys::Promise::new(&mut |resolve: js_sys::Function, reject: js_sys::Function| {
        let ok_req = req.clone();
        let ok = Closure::once_into_js(move || {
            let _ = resolve.call1(&JsValue::NULL, &ok_req.result().unwrap_or(JsValue::UNDEFINED));
        });
        let err = Closure::once_into_js(move || {
            let _ = reject.call1(&JsValue::NULL, &JsValue::from_str("IndexedDB request failed"));
        });
        req.set_onsuccess(Some(ok.unchecked_ref()));
        req.set_onerror(Some(err.unchecked_ref()));
    });
    wasm_bindgen_futures::JsFuture::from(promise).await.map_err(js)
}

async fn read() -> Result<Vec<(String, Vec<u8>)>, String> {
    let factory = web_sys::window().ok_or("no window")?.indexed_db().map_err(js)?.ok_or("IndexedDB is unavailable")?;
    let req = factory.open_with_u32("wordcraft", 1).map_err(js)?;
    let upgrade_req = req.clone();
    let upgrade = Closure::<dyn FnMut()>::new(move || {
        if let Ok(db) = upgrade_req.result().and_then(|r| r.dyn_into::<IdbDatabase>())
            && !db.object_store_names().contains("fonts")
        {
            let _ = db.create_object_store("fonts");
        }
    });
    req.set_onupgradeneeded(Some(upgrade.as_ref().unchecked_ref()));
    let db = done(&req).await;
    req.set_onupgradeneeded(None);
    drop(upgrade);
    let db = db?.dyn_into::<IdbDatabase>().map_err(js)?;
    if !db.object_store_names().contains("fonts") {
        return Ok(Vec::new());
    }
    let store = db.transaction_with_str("fonts").map_err(js)?.object_store("fonts").map_err(js)?;
    let keys = js_sys::Array::from(&done(&store.get_all_keys().map_err(js)?).await?);
    let values = js_sys::Array::from(&done(&store.get_all().map_err(js)?).await?);
    let mut out = Vec::new();
    for i in 0..keys.length().min(values.length()).min(500) {
        let Some(name) = keys.get(i).as_string() else { continue };
        let Ok(bytes) = values.get(i).dyn_into::<js_sys::Uint8Array>() else { continue };
        out.push((name, bytes.to_vec()));
    }
    Ok(out)
}

/// Catalog the stored and embedded fonts. Always finishes the catalog, even when IndexedDB fails.
pub async fn load() {
    let fonts = match read().await {
        Ok(f) => f,
        Err(e) => {
            log::warn!("no stored fonts: {e}");
            Vec::new()
        }
    };
    gridcraft_ui_egui::fonts::add_web_fonts(fonts);
}
