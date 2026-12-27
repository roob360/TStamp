//! TStamp: timestamp, lokasi, hashtag, dan logo pada foto untuk laporan logbook.
//! Satu kode untuk desktop (exe) dan web (WASM).
pub mod app;
pub mod core;
pub mod platform;
pub mod stamp;
pub mod ui;

#[cfg(target_arch = "wasm32")]
pub mod web {
    use wasm_bindgen::JsValue;

    /// Dipanggil dari main() di target web.
    pub async fn start() -> Result<(), JsValue> {
        use wasm_bindgen::JsCast;
        let canvas = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("tstamp_canvas"))
            .and_then(|c| c.dyn_into::<web_sys::HtmlCanvasElement>().ok())
            .ok_or_else(|| JsValue::from_str("canvas #tstamp_canvas tidak ditemukan"))?;
        eframe::WebRunner::new()
            .start(canvas, eframe::WebOptions::default(), Box::new(|cc| Ok(Box::new(crate::app::App::new(cc)))))
            .await?;
        if let Some(l) = web_sys::window().and_then(|w| w.document()).and_then(|d| d.get_element_by_id("loading")) {
            l.remove();
        }
        Ok(())
    }
}
