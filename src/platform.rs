//! Semua yang berbeda antara desktop dan web: dialog file, thread/async, clipboard, simpan.
//! Fungsi di sini async supaya satu kode jalan di dua target; di desktop dijalankan di thread terpisah,
//! di web dijalankan bergantian dengan UI (tiap pekerjaan berat memberi kesempatan ke browser).
use crate::stamp::{self, Stamp};
use image::RgbaImage;
use std::collections::HashSet;
use std::future::Future;
use std::sync::mpsc::Sender;
use std::sync::Arc;

pub struct Loaded {
    pub proxy: RgbaImage,
    pub thumb: RgbaImage,
}

pub enum Msg {
    /// (nama, isi file). Nama kosong berarti gambar hasil paste.
    Files(Vec<(String, Vec<u8>)>),
    Logo(Vec<u8>),
    CopyImage(egui::ColorImage),
    Loaded { id: u64, res: Result<Loaded, String> },
    Status(String),
    /// done/total; total 0 berarti tidak ada pekerjaan berjalan.
    Progress { done: usize, total: usize },
}

#[derive(Clone)]
pub struct Notify {
    pub tx: Sender<Msg>,
    pub ctx: egui::Context,
}

impl Notify {
    pub fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        self.ctx.request_repaint();
    }
    pub fn status(&self, s: impl Into<String>) {
        self.send(Msg::Status(s.into()));
    }
}

#[derive(Clone)]
pub struct ExportItem {
    pub name: String,
    pub bytes: Arc<Vec<u8>>,
    pub stamp: Stamp,
}

#[derive(Clone, Copy)]
pub struct ExportCfg {
    pub png: bool,
    pub quality: u8,
}

fn render_export(it: &ExportItem, cfg: ExportCfg, force_png: bool) -> Result<Vec<u8>, String> {
    let base = stamp::decode(&it.bytes)?;
    let out = stamp::render(&base, &it.stamp);
    if cfg.png || force_png { stamp::encode_png(&out) } else { stamp::encode_jpeg(&out, cfg.quality) }
}

fn dedupe(used: &mut HashSet<String>, name: &str) -> String {
    let (stem, ext) = match name.rfind('.') {
        Some(i) => (&name[..i], &name[i..]),
        None => (name, ""),
    };
    let mut cand = name.to_string();
    let mut i = 1;
    while !used.insert(cand.to_lowercase()) {
        cand = format!("{stem} ({i}){ext}");
        i += 1;
    }
    cand
}

// ---------- Desktop ----------
#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use super::*;

    pub fn now_ms() -> f64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as f64).unwrap_or(0.0)
    }

    pub fn spawn(f: impl Future<Output = ()> + Send + 'static) {
        std::thread::spawn(move || pollster::block_on(f));
    }

    pub async fn yield_now() {}

    /// Jalankan banyak tugas dengan beberapa pekerja paralel (dibatasi supaya memori tidak meledak).
    pub fn run_tasks(tasks: Vec<Box<dyn FnOnce() + Send>>) {
        let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(1, 3);
        let q = Arc::new(std::sync::Mutex::new(std::collections::VecDeque::from(tasks)));
        for _ in 0..n {
            let q = q.clone();
            std::thread::spawn(move || loop {
                let t = q.lock().ok().and_then(|mut g| g.pop_front());
                match t {
                    Some(t) => t(),
                    None => break,
                }
            });
        }
    }

    pub fn read_dropped(files: Vec<egui::DroppedFileHandle>, n: Notify) {
        std::thread::spawn(move || {
            let mut out = Vec::new();
            for f in files {
                let name = f.path().file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                match f.bytes() {
                    Ok(b) => out.push((name, b)),
                    Err(e) => n.status(format!("Gagal membaca {name}: {e}")),
                }
            }
            if !out.is_empty() {
                n.send(Msg::Files(out));
            }
        });
    }

    pub async fn save_all_impl(items: Vec<ExportItem>, cfg: ExportCfg, n: Notify) {
        let Some(dir) = rfd::AsyncFileDialog::new().set_title("Pilih folder tujuan").pick_folder().await else {
            n.status("Dibatalkan.");
            return;
        };
        let dir = dir.path().to_path_buf();
        let ext = if cfg.png { "png" } else { "jpg" };
        let total = items.len();
        let mut used = HashSet::new();
        let (mut ok, mut fail) = (0, 0);
        let mut last_err = String::new();
        for (i, it) in items.iter().enumerate() {
            n.send(Msg::Progress { done: i, total });
            let res = render_export(it, cfg, false).and_then(|bytes| {
                // Jangan menimpa file yang sudah ada di folder.
                let mut name = dedupe(&mut used, &format!("{}.{ext}", it.name));
                let mut k = 1;
                while dir.join(&name).exists() {
                    name = dedupe(&mut used, &format!("{} ({k}).{ext}", it.name));
                    k += 1;
                }
                std::fs::write(dir.join(&name), bytes).map_err(|e| format!("{name}: {e}"))
            });
            match res {
                Ok(()) => ok += 1,
                Err(e) => {
                    fail += 1;
                    last_err = e;
                }
            }
        }
        n.send(Msg::Progress { done: 0, total: 0 });
        if fail == 0 {
            n.status(format!("Selesai: {ok} foto tersimpan di {}.", dir.display()));
        } else {
            n.status(format!("{ok} tersimpan, {fail} gagal ({last_err})."));
        }
    }

    pub async fn save_file(name: &str, ext: &str, bytes: Vec<u8>, n: &Notify) {
        let h = rfd::AsyncFileDialog::new().set_file_name(name).add_filter("Gambar", &[ext]).save_file().await;
        match h {
            None => n.status("Dibatalkan."),
            Some(h) => match std::fs::write(h.path(), &bytes) {
                Ok(()) => n.status(format!("Tersimpan: {}", h.path().display())),
                Err(e) => n.status(format!("Gagal menyimpan: {e}")),
            },
        }
    }

    pub fn install_web_paste(_n: Notify) {}

    pub fn can_install() -> bool {
        false
    }

    pub fn install_app() {}
}

// ---------- Web ----------
#[cfg(target_arch = "wasm32")]
mod imp {
    use super::*;
    use wasm_bindgen::{closure::Closure, JsCast};
    use wasm_bindgen_futures::JsFuture;

    pub fn now_ms() -> f64 {
        js_sys::Date::now()
    }

    pub fn spawn(f: impl Future<Output = ()> + 'static) {
        wasm_bindgen_futures::spawn_local(f);
    }

    pub async fn yield_now() {
        let p = js_sys::Promise::new(&mut |res, _| {
            if let Some(w) = web_sys::window() {
                let _ = w.set_timeout_with_callback_and_timeout_and_arguments_0(&res, 0);
            }
        });
        let _ = JsFuture::from(p).await;
    }

    /// Di web tugas dijalankan satu per satu, diselingi waktu untuk UI.
    pub fn run_tasks(tasks: Vec<Box<dyn FnOnce() + Send>>) {
        spawn(async move {
            for t in tasks {
                yield_now().await;
                t();
            }
        });
    }

    pub async fn save_all_impl(items: Vec<ExportItem>, cfg: ExportCfg, n: Notify) {
        use std::io::Write;
        let ext = if cfg.png { "png" } else { "jpg" };
        let total = items.len();
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let mut used = HashSet::new();
        let (mut ok, mut fail) = (0, 0);
        for (i, it) in items.iter().enumerate() {
            n.send(Msg::Progress { done: i, total });
            yield_now().await;
            let name = dedupe(&mut used, &format!("{}.{ext}", it.name));
            let res = render_export(it, cfg, false)
                .and_then(|b| zip.start_file(name, opts).map_err(|e| e.to_string()).and_then(|_| zip.write_all(&b).map_err(|e| e.to_string())));
            if res.is_ok() { ok += 1 } else { fail += 1 }
        }
        n.send(Msg::Progress { done: 0, total: 0 });
        match zip.finish() {
            Ok(c) => {
                save_file("TStamp.zip", "zip", c.into_inner(), &n).await;
                if fail > 0 {
                    n.status(format!("{ok} masuk ZIP, {fail} gagal."));
                }
            }
            Err(e) => n.status(format!("Gagal membuat ZIP: {e}")),
        }
    }

    /// Unduh lewat window.tstampUnduh di web/index.html; dialog simpan rfd di web berbahasa Inggris.
    pub async fn save_file(name: &str, _ext: &str, bytes: Vec<u8>, n: &Notify) {
        let res = js_sys::Reflect::get(&js_sys::global(), &"tstampUnduh".into())
            .and_then(|f| f.dyn_into::<js_sys::Function>())
            .and_then(|f| f.call2(&wasm_bindgen::JsValue::NULL, &name.into(), &js_sys::Uint8Array::from(bytes.as_slice())));
        match res {
            Ok(_) => n.status(format!("Diunduh: {name}")),
            Err(e) => n.status(format!("Gagal menyimpan: {e:?}")),
        }
    }

    pub fn read_dropped(files: Vec<egui::DroppedFileHandle>, n: Notify) {
        spawn(async move {
            let mut out = Vec::new();
            for f in files {
                let name = f.path().file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                match f.bytes_async().await {
                    Ok(b) => out.push((name, b)),
                    Err(e) => n.status(format!("Gagal membaca {name}: {e}")),
                }
            }
            if !out.is_empty() {
                n.send(Msg::Files(out));
            }
        });
    }

    /// Tawaran pasang PWA yang disimpan web/index.html, bila browser memberikannya.
    fn install_offer() -> Option<wasm_bindgen::JsValue> {
        let v = js_sys::Reflect::get(&js_sys::global(), &"tstampPasang".into()).ok()?;
        v.is_object().then_some(v)
    }

    pub fn can_install() -> bool {
        install_offer().is_some()
    }

    pub fn install_app() {
        let Some(e) = install_offer() else { return };
        if let Ok(f) = js_sys::Reflect::get(&e, &"prompt".into()).and_then(|f| f.dyn_into::<js_sys::Function>()) {
            let _ = f.call0(&e);
        }
        // Tawaran hanya berlaku sekali.
        let _ = js_sys::Reflect::set(&js_sys::global(), &"tstampPasang".into(), &wasm_bindgen::JsValue::NULL);
    }

    /// Paste gambar (Ctrl+V) di web: egui hanya meneruskan teks, jadi dengarkan event paste sendiri.
    pub fn install_web_paste(n: Notify) {
        let Some(doc) = web_sys::window().and_then(|w| w.document()) else { return };
        let cb = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
            let Ok(dt) = js_sys::Reflect::get(&e, &"clipboardData".into()).and_then(|d| d.dyn_into::<web_sys::DataTransfer>()) else { return };
            let Some(files) = dt.files() else { return };
            let mut list = Vec::new();
            for i in 0..files.length() {
                if let Some(f) = files.get(i) {
                    if f.type_().starts_with("image/") {
                        list.push(f);
                    }
                }
            }
            if list.is_empty() {
                return;
            }
            e.prevent_default();
            let n = n.clone();
            spawn(async move {
                let mut out = Vec::new();
                for f in list {
                    if let Ok(buf) = JsFuture::from(f.array_buffer()).await {
                        out.push((f.name(), js_sys::Uint8Array::new(&buf).to_vec()));
                    }
                }
                if !out.is_empty() {
                    n.send(Msg::Files(out));
                }
            });
        });
        let _ = doc.add_event_listener_with_callback("paste", cb.as_ref().unchecked_ref());
        cb.forget();
    }
}

pub use imp::{can_install, install_app, install_web_paste, now_ms, read_dropped, run_tasks};
use imp::spawn;

// ---------- API bersama ----------

const IMG_EXT: &[&str] = &["jpg", "jpeg", "png", "webp", "bmp", "gif"];

pub fn pick_images(n: Notify) {
    spawn(async move {
        let Some(hs) = rfd::AsyncFileDialog::new().set_title("Pilih foto").add_filter("Gambar", IMG_EXT).pick_files().await else { return };
        let mut files = Vec::new();
        for h in hs {
            files.push((h.file_name(), h.read().await));
        }
        n.send(Msg::Files(files));
    });
}

pub fn pick_logo(n: Notify) {
    spawn(async move {
        let Some(h) = rfd::AsyncFileDialog::new().set_title("Pilih logo").add_filter("Gambar", IMG_EXT).pick_file().await else { return };
        n.send(Msg::Logo(h.read().await));
    });
}

/// Simpan satu foto lewat dialog "Simpan sebagai".
pub fn save_one(it: ExportItem, cfg: ExportCfg, n: Notify) {
    spawn(async move {
        let ext = if cfg.png { "png" } else { "jpg" };
        let fname = format!("{}.{ext}", it.name);
        imp::yield_now().await;
        match render_export(&it, cfg, false) {
            Ok(b) => imp::save_file(&fname, ext, b, &n).await,
            Err(e) => n.status(format!("Gagal membuat gambar: {e}")),
        }
    });
}

/// Desktop: simpan semua ke satu folder. Web: satu berkas ZIP.
pub fn save_all(items: Vec<ExportItem>, cfg: ExportCfg, n: Notify) {
    spawn(imp::save_all_impl(items, cfg, n));
}

pub fn copy_image(it: ExportItem, n: Notify) {
    spawn(async move {
        imp::yield_now().await;
        match stamp::decode(&it.bytes).map(|b| stamp::render(&b, &it.stamp)) {
            Ok(img) => {
                let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                n.send(Msg::CopyImage(ci));
                n.status("Foto disalin ke clipboard.");
            }
            Err(e) => n.status(format!("Gagal menyalin: {e}")),
        }
    });
}

/// Pecah satu foto jadi pratinjau (<=1400 px) dan thumbnail (<=96 px). Dijalankan di pekerja.
pub fn load_one(bytes: &[u8]) -> Result<Loaded, String> {
    let full = stamp::decode(bytes)?;
    let proxy = stamp::fit_within(&full, 1400);
    let thumb = stamp::fit_within(&proxy, 96);
    Ok(Loaded { proxy, thumb })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stamp::{TextOpts};

    #[test]
    fn export_roundtrip_both_formats() {
        let src = stamp::encode_png(&RgbaImage::from_pixel(320, 240, image::Rgba([30, 60, 90, 255]))).unwrap();
        let st = Stamp {
            text: TextOpts {
                lines: ["16 Sep 2026 16.22.41".into(), String::new(), String::new(), String::new()],
                pos: 7, scale: 1.0, margin: 1.0, bold: true, color: [255, 255, 255], opacity: 1.0, shadow: 0.5,
                box_on: true, box_color: [0, 0, 0], box_opacity: 0.4,
            },
            logo: None,
        };
        let it = ExportItem { name: "x".into(), bytes: Arc::new(src), stamp: st };
        for png in [false, true] {
            let out = render_export(&it, ExportCfg { png, quality: 85 }, false).unwrap();
            assert_eq!(stamp::decode(&out).unwrap().dimensions(), (320, 240));
        }
        assert!(render_export(&ExportItem { bytes: Arc::new(vec![1, 2, 3]), ..it }, ExportCfg { png: false, quality: 85 }, false).is_err());
    }

    #[test]
    fn dedupe_names() {
        let mut u = HashSet::new();
        assert_eq!(dedupe(&mut u, "a.jpg"), "a.jpg");
        assert_eq!(dedupe(&mut u, "A.jpg"), "A (1).jpg");
        assert_eq!(dedupe(&mut u, "a.jpg"), "a (2).jpg");
    }
}
