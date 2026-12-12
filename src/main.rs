#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../icon.png")).ok();
    let mut viewport = egui::ViewportBuilder::default().with_inner_size([1320.0, 840.0]).with_min_inner_size([980.0, 620.0]).with_title("TStamp").with_drag_and_drop(true);
    if let Some(i) = icon {
        viewport = viewport.with_icon(i);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native("TStamp", options, Box::new(|cc| {
        let app = tstamp::app::App::new(cc);
        let paths: Vec<_> = std::env::args_os().skip(1).map(std::path::PathBuf::from).collect();
        if !paths.is_empty() {
            app.open_paths(paths);
        }
        Ok(Box::new(app))
    }))
}

#[cfg(target_arch = "wasm32")]
fn main() {
    wasm_bindgen_futures::spawn_local(async {
        if let Err(e) = tstamp::web::start().await {
            web_sys::console::error_1(&e);
        }
    });
}
