//! Antarmuka TStamp (egui): panel pengaturan, pratinjau, dan daftar foto.
use crate::core::*;
use crate::platform::{self, ExportCfg, ExportItem, Loaded, Msg, Notify};
use crate::stamp::{self, LogoOpts, Stamp, TextOpts};
use crate::ui::{self as kit, Gaya, Ikon, warna};
use egui::{Align, Layout, RichText, Sense, Vec2};
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

const STORAGE_KEY: &str = "tstamp.settings.v3";
const POS_NAME: [&str; 9] = [
    "Atas kiri", "Atas tengah", "Atas kanan", "Tengah kiri", "Tengah", "Tengah kanan", "Bawah kiri", "Bawah tengah", "Bawah kanan",
];

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct Settings {
    random_mode: bool,
    range_start: Secs,
    range_end: Secs,
    shift: Shift,
    day_start: Secs,
    day_end: Secs,
    night_start: Secs,
    night_end: Secs,
    skip_weekend: bool,
    name_pattern: String,
    name_start: u32,
    name_digits: u32,
    ascending: bool,
    auto_every: u32,
    lokasi: String,
    hashtag: String,
    extra: String,
    fmt: DtFormat,
    show_lokasi: bool,
    show_hashtag: bool,
    show_extra: bool,
    text_pos: u8,
    bold: bool,
    text_scale: f32,
    margin: f32,
    color: [u8; 3],
    opacity: f32,
    shadow: f32,
    box_on: bool,
    box_color: [u8; 3],
    box_opacity: f32,
    logo_png: Option<Vec<u8>>,
    logo_pos: u8,
    logo_scale: f32,
    logo_opacity: f32,
    png: bool,
    quality: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            random_mode: true,
            range_start: 9 * 3600,
            range_end: 17 * 3600,
            shift: Shift::Custom,
            day_start: 8 * 3600,
            day_end: 17 * 3600,
            night_start: 20 * 3600,
            night_end: 5 * 3600,
            skip_weekend: false,
            name_pattern: "{nama}_ts".into(),
            name_start: 1,
            name_digits: 3,
            ascending: false,
            auto_every: 5,
            lokasi: String::new(),
            hashtag: String::new(),
            extra: String::new(),
            fmt: DtFormat::default(),
            show_lokasi: true,
            show_hashtag: true,
            show_extra: true,
            text_pos: 7,
            bold: false,
            text_scale: 100.0,
            margin: 100.0,
            color: [255, 255, 255],
            opacity: 100.0,
            shadow: 50.0,
            box_on: false,
            box_color: [0, 0, 0],
            box_opacity: 40.0,
            logo_png: None,
            logo_pos: 2,
            logo_scale: 100.0,
            logo_opacity: 100.0,
            png: false,
            quality: 92,
        }
    }
}

#[derive(Default, Clone)]
struct ItemOpts {
    shift: Option<Shift>,
    lokasi: String,
    hashtag: String,
    hide_logo: bool,
    hide_text: bool,
    pos: Option<u8>,
    scale: Option<f32>,
    out_name: String,
}

enum State {
    Loading,
    Ready,
    Failed(String),
}

struct Item {
    id: u64,
    name: String,
    bytes: Arc<Vec<u8>>,
    state: State,
    proxy: Option<Arc<RgbaImage>>,
    thumb: Option<egui::TextureHandle>,
    date: Date,
    date_manual: bool,
    time: Secs,
    /// Jam melewati tengah malam: tanggal di stempel = tanggal shift + 1 hari.
    carry: bool,
    date_s: String,
    time_s: String,
    checked: bool,
    open: bool,
    o: ItemOpts,
}

struct Preview {
    key: (u64, Stamp),
    tex: egui::TextureHandle,
}

pub struct App {
    s: Settings,
    items: Vec<Item>,
    selected: Option<u64>,
    next_id: u64,
    paste_count: u32,
    def_date: Date,
    def_date_s: String,
    manual_time: Secs,
    manual_time_s: String,
    start_s: String,
    end_s: String,
    shift_s: [String; 4],
    end_date: Date,
    end_date_s: String,
    rng: Rng,
    n: Notify,
    rx: Receiver<Msg>,
    logo: Option<Arc<RgbaImage>>,
    logo_tex: Option<egui::TextureHandle>,
    ikon: egui::TextureHandle,
    /// Tab aktif di layar sempit: 0 foto, 1 daftar, 2 atur.
    tab: u8,
    /// Layar HP: seluruh antarmuka diperbesar supaya mudah disentuh.
    hp: bool,
    preview: Option<Preview>,
    status: String,
    progress: Option<(usize, usize)>,
    /// Waktu terakhir Ctrl terlihat ditekan (untuk tempel file, lihat handle_input).
    #[cfg(not(target_arch = "wasm32"))]
    ctrl_at: f64,
}

/// Ikon aplikasi untuk bilah atas.
fn ikon_app(ctx: &egui::Context) -> egui::TextureHandle {
    let img = image::load_from_memory(include_bytes!("../icon.png")).expect("icon.png tertanam").to_rgba8();
    let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
    ctx.load_texture("ikon", ci, egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear)))
}

fn today() -> Date {
    // 86400000 ms per hari; zona waktu UTC cukup sebagai tanggal awal, bisa diubah pengguna.
    Date::from_days((platform::now_ms() / 86_400_000.0) as i64)
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> App {
        kit::pasang(&cc.egui_ctx);
        let s: Settings = cc.storage.and_then(|st| eframe::get_value(st, STORAGE_KEY)).unwrap_or_default();
        let (tx, rx) = channel();
        let n = Notify { tx, ctx: cc.egui_ctx.clone() };
        platform::install_web_paste(n.clone());
        let def_date = today();
        let mut app = App {
            start_s: fmt_hms(s.range_start),
            end_s: fmt_hms(s.range_end),
            shift_s: [fmt_hms(s.day_start), fmt_hms(s.day_end), fmt_hms(s.night_start), fmt_hms(s.night_end)],
            end_date: def_date.add_days(6),
            end_date_s: def_date.add_days(6).iso(),
            s,
            items: Vec::new(),
            selected: None,
            next_id: 1,
            paste_count: 0,
            def_date,
            def_date_s: def_date.iso(),
            manual_time: 8 * 3600,
            manual_time_s: fmt_hms(8 * 3600),
            rng: Rng::new(),
            n,
            rx,
            logo: None,
            logo_tex: None,
            ikon: ikon_app(&cc.egui_ctx),
            tab: 0,
            hp: false,
            preview: None,
            status: String::new(),
            progress: None,
            #[cfg(not(target_arch = "wasm32"))]
            ctrl_at: f64::NEG_INFINITY,
        };
        app.reload_logo(&cc.egui_ctx);
        app
    }

    /// Buka foto dari argumen baris perintah (juga saat foto diseret ke ikon exe).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open_paths(&self, paths: Vec<std::path::PathBuf>) {
        let n = self.n.clone();
        std::thread::spawn(move || {
            let mut files = Vec::new();
            for p in paths {
                let name = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                match std::fs::read(&p) {
                    Ok(b) => files.push((name, b)),
                    Err(e) => n.status(format!("Gagal membaca {name}: {e}")),
                }
            }
            if !files.is_empty() {
                n.send(Msg::Files(files));
            }
        });
    }

    /// Tempel file yang disalin dari Explorer. false bila clipboard tidak berisi file.
    #[cfg(not(target_arch = "wasm32"))]
    fn paste_files(&self) -> bool {
        let files = arboard::Clipboard::new().and_then(|mut c| c.get().file_list()).unwrap_or_default();
        let any = !files.is_empty();
        if any {
            self.open_paths(files);
        }
        any
    }

    // ---------- Pembantu ----------

    fn range_for(&self, sh: Shift) -> (Secs, Secs) {
        let s = &self.s;
        match sh {
            Shift::Custom => (s.range_start, s.range_end),
            Shift::Day => (s.day_start, s.day_end),
            Shift::Night => (s.night_start, s.night_end),
        }
    }

    /// Jam acak untuk shift tertentu: (jam, lewat tengah malam?).
    fn rand_time(&mut self, sh: Shift) -> (Secs, bool) {
        let (a, b) = self.range_for(sh);
        split_ext(random_ext(&mut self.rng, a, b))
    }

    fn new_time(&mut self) -> (Secs, bool) {
        if self.s.random_mode { self.rand_time(self.s.shift) } else { (self.manual_time, false) }
    }

    fn reload_logo(&mut self, ctx: &egui::Context) {
        self.logo = self.s.logo_png.as_deref().and_then(|b| stamp::decode_logo(b).ok()).map(Arc::new);
        self.logo_tex = self.logo.as_ref().map(|l| {
            let ci = egui::ColorImage::from_rgba_unmultiplied([l.width() as usize, l.height() as usize], l.as_raw());
            ctx.load_texture("logo", ci, egui::TextureOptions::LINEAR)
        });
        self.preview = None;
    }

    fn stamp_for(&self, it: &Item) -> Stamp {
        let s = &self.s;
        let o = &it.o;
        let pick = |own: &str, gen: &str| if own.trim().is_empty() { gen.trim().to_string() } else { own.trim().to_string() };
        let dt = if s.fmt.show_date || s.fmt.show_time { format_datetime(it.date.add_days(i64::from(it.carry)), it.time, &s.fmt) } else { String::new() };
        let lines = if o.hide_text {
            Default::default()
        } else {
            [
                dt,
                if s.show_lokasi { pick(&o.lokasi, &s.lokasi) } else { String::new() },
                if s.show_hashtag { pick(&o.hashtag, &s.hashtag) } else { String::new() },
                if s.show_extra { s.extra.trim().to_string() } else { String::new() },
            ]
        };
        Stamp {
            text: TextOpts {
                lines,
                pos: o.pos.unwrap_or(s.text_pos),
                scale: o.scale.unwrap_or(s.text_scale) / 100.0,
                margin: s.margin / 100.0,
                bold: s.bold,
                color: s.color,
                opacity: s.opacity / 100.0,
                shadow: s.shadow / 100.0,
                box_on: s.box_on,
                box_color: s.box_color,
                box_opacity: s.box_opacity / 100.0,
            },
            logo: match (&self.logo, o.hide_logo) {
                (Some(l), false) => Some(LogoOpts { img: l.clone(), pos: s.logo_pos, scale: s.logo_scale / 100.0, opacity: s.logo_opacity / 100.0 }),
                _ => None,
            },
        }
    }

    /// Nama berkas keluaran (tanpa ekstensi): isian manual, atau dari pola nama + urutan di daftar.
    fn out_base(&self, it: &Item) -> String {
        let typed = sanitize_name(&it.o.out_name);
        if !typed.is_empty() {
            return typed;
        }
        let pos = self.items.iter().position(|x| x.id == it.id).unwrap_or(0) as u32;
        let stem = it.name.rsplit_once('.').map_or(it.name.as_str(), |(a, _)| a);
        let lokasi = if it.o.lokasi.trim().is_empty() { &self.s.lokasi } else { &it.o.lokasi };
        let name = expand_pattern(
            &self.s.name_pattern,
            &sanitize_name(stem),
            self.s.name_start.saturating_add(pos),
            self.s.name_digits as usize,
            it.date.add_days(i64::from(it.carry)),
            it.time,
            lokasi,
        );
        let name = sanitize_name(&name);
        if name.is_empty() { format!("foto_{}", pos + 1) } else { name }
    }

    fn export_item(&self, it: &Item) -> ExportItem {
        ExportItem { name: self.out_base(it), bytes: it.bytes.clone(), stamp: self.stamp_for(it) }
    }

    fn cfg(&self) -> ExportCfg {
        ExportCfg { png: self.s.png, quality: self.s.quality }
    }

    fn idx(&self, id: u64) -> Option<usize> {
        self.items.iter().position(|i| i.id == id)
    }

    fn cur(&self) -> Option<&Item> {
        self.selected.and_then(|id| self.items.iter().find(|i| i.id == id))
    }

    /// Foto yang tanggalnya belum diubah manual mengikuti foto di atasnya.
    fn follow_dates(&mut self) {
        for i in 1..self.items.len() {
            if !self.items[i].date_manual {
                self.items[i].date = self.items[i - 1].date;
            }
        }
        if let Some(f) = self.items.first_mut() {
            if !f.date_manual {
                f.date = self.def_date;
            }
        }
        // Sinkronkan teks isian, kecuali yang sedang diketik dan sudah bernilai sama.
        for it in &mut self.items {
            if Date::parse(&it.date_s) != Some(it.date) {
                it.date_s = it.date.iso();
            }
            if parse_time(&it.time_s) != Some(it.time) {
                it.time_s = fmt_hms(it.time);
            }
        }
    }

    /// Foto yang dicentang, atau semua bila tidak ada yang dicentang.
    fn scope(&self) -> Vec<usize> {
        let c: Vec<usize> = (0..self.items.len()).filter(|&i| self.items[i].checked).collect();
        if c.is_empty() { (0..self.items.len()).collect() } else { c }
    }

    // ---------- Tambah dan hapus foto ----------

    fn add_files(&mut self, files: Vec<(String, Vec<u8>)>) {
        let mut tasks: Vec<Box<dyn FnOnce() + Send>> = Vec::new();
        let mut first = None;
        let count = files.len();
        for (name, bytes) in files {
            let name = if name.is_empty() || name == "image.png" {
                self.paste_count += 1;
                format!("foto_{}.png", self.paste_count)
            } else {
                name
            };
            let id = self.next_id;
            self.next_id += 1;
            let date = self.items.last().map_or(self.def_date, |i| i.date);
            let (time, carry) = self.new_time();
            let bytes = Arc::new(bytes);
            self.items.push(Item {
                id,
                name,
                bytes: bytes.clone(),
                state: State::Loading,
                proxy: None,
                thumb: None,
                date,
                date_manual: false,
                time,
                carry,
                date_s: date.iso(),
                time_s: fmt_hms(time),
                checked: false,
                open: false,
                o: ItemOpts::default(),
            });
            first.get_or_insert(id);
            let n = self.n.clone();
            tasks.push(Box::new(move || {
                let res = platform::load_one(&bytes);
                n.send(Msg::Loaded { id, res });
            }));
        }
        if count == 0 {
            return;
        }
        if self.selected.is_none() {
            self.selected = first;
        }
        self.status = format!("Membaca {count} foto...");
        platform::run_tasks(tasks);
    }

    fn remove(&mut self, id: u64) {
        let Some(i) = self.idx(id) else { return };
        self.items.remove(i);
        self.follow_dates();
        if self.selected == Some(id) {
            self.selected = self.items.get(i).or_else(|| self.items.get(i.wrapping_sub(1))).map(|x| x.id);
        }
    }

    fn move_item(&mut self, from: usize, to_slot: usize) {
        // to_slot: posisi sisip di daftar sebelum pencabutan.
        if from >= self.items.len() {
            return;
        }
        let it = self.items.remove(from);
        let to = if to_slot > from { to_slot - 1 } else { to_slot }.min(self.items.len());
        self.items.insert(to, it);
        self.follow_dates();
        self.status = "Urutan diubah.".into();
    }

    fn drain(&mut self, ctx: &egui::Context) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Files(f) => self.add_files(f),
                Msg::Logo(b) => match stamp::decode_logo(&b).and_then(|l| stamp::encode_png(&l)) {
                    Ok(png) => {
                        self.s.logo_png = Some(png);
                        self.reload_logo(ctx);
                        self.status = "Logo diperbarui.".into();
                    }
                    Err(e) => self.status = format!("Logo tidak bisa dibaca: {e}"),
                },
                Msg::CopyImage(ci) => ctx.copy_image(ci),
                Msg::Status(s) => self.status = s,
                Msg::Progress { done, total } => self.progress = if total == 0 { None } else { Some((done, total)) },
                Msg::Loaded { id, res } => {
                    let Some(i) = self.idx(id) else { continue };
                    match res {
                        Ok(Loaded { proxy, thumb }) => {
                            let ci = egui::ColorImage::from_rgba_unmultiplied([thumb.width() as usize, thumb.height() as usize], thumb.as_raw());
                            let it = &mut self.items[i];
                            it.thumb = Some(ctx.load_texture(format!("thumb{id}"), ci, egui::TextureOptions::LINEAR));
                            it.proxy = Some(Arc::new(proxy));
                            it.state = State::Ready;
                        }
                        Err(e) => {
                            self.status = format!("Gagal membaca {}: {e}", self.items[i].name);
                            self.items[i].state = State::Failed(e);
                        }
                    }
                    if !self.items.iter().any(|i| matches!(i.state, State::Loading)) && !self.status.starts_with("Gagal") {
                        self.status = format!("{} foto siap.", self.items.len());
                    }
                    self.preview = None;
                }
            }
        }
    }

    // ---------- Aksi massal ----------

    fn apply_date(&mut self) {
        let d = self.def_date;
        for i in self.scope() {
            self.items[i].date = d;
            self.items[i].date_manual = true;
        }
        self.follow_dates();
    }

    fn apply_auto_dates(&mut self) {
        let sc = self.scope();
        let arr = auto_dates(sc.len(), self.def_date, self.s.auto_every, self.s.skip_weekend);
        for (k, &i) in sc.iter().enumerate() {
            self.items[i].date = arr[k];
            self.items[i].date_manual = true;
        }
        self.follow_dates();
    }

    /// Sebar foto merata ke semua hari antara tanggal mulai dan tanggal akhir.
    fn apply_date_range(&mut self) {
        let sc = self.scope();
        if self.end_date < self.def_date {
            self.status = "Tanggal akhir harus sama atau setelah tanggal mulai.".into();
            return;
        }
        let arr = spread_dates(sc.len(), self.def_date, self.end_date, self.s.skip_weekend);
        for (k, &i) in sc.iter().enumerate() {
            self.items[i].date = arr[k];
            self.items[i].date_manual = true;
        }
        self.follow_dates();
        self.status = format!("{} foto disebar ke {} hari.", sc.len(), working_days(self.def_date, self.end_date, self.s.skip_weekend).len().max(1));
    }

    fn apply_manual_time(&mut self) {
        let t = self.manual_time;
        for i in self.scope() {
            self.items[i].time = t;
            self.items[i].carry = false;
        }
        self.follow_dates();
    }

    fn shift_of(&self, i: usize) -> Shift {
        self.items[i].o.shift.unwrap_or(self.s.shift)
    }

    fn randomize_times(&mut self) {
        let sc = self.scope();
        if self.s.ascending {
            // Berurutan naik sesuai urutan daftar, dihitung per tanggal (dan per shift).
            let mut groups: Vec<((Date, Shift), Vec<usize>)> = Vec::new();
            for &i in &sc {
                let key = (self.items[i].date, self.shift_of(i));
                match groups.iter_mut().find(|g| g.0 == key) {
                    Some(g) => g.1.push(i),
                    None => groups.push((key, vec![i])),
                }
            }
            for ((_, sh), g) in groups {
                let (a, b) = self.range_for(sh);
                let times = sorted_random_ext(&mut self.rng, g.len(), a, b);
                for (k, &i) in g.iter().enumerate() {
                    (self.items[i].time, self.items[i].carry) = split_ext(times[k]);
                }
            }
        } else {
            for i in sc {
                let sh = self.shift_of(i);
                (self.items[i].time, self.items[i].carry) = self.rand_time(sh);
            }
        }
        self.follow_dates();
    }

    // ---------- Kelola foto ----------

    fn sort_key(it: &Item) -> i64 {
        it.date.days() * i64::from(DAY) + i64::from(it.carry) * i64::from(DAY) + i64::from(it.time)
    }

    fn sort_items(&mut self, by_name: bool) {
        if by_name {
            self.items.sort_by_key(|i| i.name.to_lowercase());
        } else {
            self.items.sort_by_key(Self::sort_key);
        }
        self.follow_dates();
        self.status = if by_name { "Diurutkan menurut nama." } else { "Diurutkan menurut tanggal dan jam." }.into();
    }

    fn reverse_items(&mut self) {
        self.items.reverse();
        self.follow_dates();
        self.status = "Urutan dibalik.".into();
    }

    fn shift_item(&mut self, id: u64, delta: isize) {
        if let Some(i) = self.idx(id) {
            let j = i as isize + delta;
            if (0..self.items.len() as isize).contains(&j) {
                self.items.swap(i, j as usize);
                self.follow_dates();
            }
        }
    }

    fn duplicate(&mut self, id: u64) {
        let Some(i) = self.idx(id) else { return };
        let src = &self.items[i];
        if !matches!(src.state, State::Ready) {
            return;
        }
        let copy = Item {
            id: self.next_id,
            name: src.name.clone(),
            bytes: src.bytes.clone(),
            state: State::Ready,
            proxy: src.proxy.clone(),
            thumb: src.thumb.clone(),
            date: src.date,
            date_manual: true,
            time: src.time,
            carry: src.carry,
            date_s: src.date_s.clone(),
            time_s: src.time_s.clone(),
            checked: false,
            open: false,
            o: src.o.clone(),
        };
        self.next_id += 1;
        self.selected = Some(copy.id);
        self.items.insert(i + 1, copy);
        self.follow_dates();
        self.status = "Foto digandakan.".into();
    }

    fn clear_all(&mut self) {
        self.items.clear();
        self.selected = None;
        self.preview = None;
        self.status = "Daftar dikosongkan.".into();
    }

    // ---------- Simpan dan salin ----------

    fn do_save_one(&mut self) {
        let job = self.cur().filter(|i| matches!(i.state, State::Ready)).map(|i| self.export_item(i));
        match job {
            Some(j) => platform::save_one(j, self.cfg(), self.n.clone()),
            None => self.status = "Belum ada foto yang siap.".into(),
        }
    }

    fn do_save_all(&mut self) {
        let list: Vec<ExportItem> = self.items.iter().filter(|i| matches!(i.state, State::Ready)).map(|i| self.export_item(i)).collect();
        if list.is_empty() {
            self.status = "Belum ada foto yang siap.".into();
            return;
        }
        self.progress = Some((0, list.len()));
        platform::save_all(list, self.cfg(), self.n.clone());
    }

    fn do_copy(&mut self) {
        let job = self.cur().filter(|i| matches!(i.state, State::Ready)).map(|i| self.export_item(i));
        match job {
            Some(j) => {
                self.status = "Menyalin...".into();
                platform::copy_image(j, self.n.clone());
            }
            None => self.status = "Belum ada foto yang siap.".into(),
        }
    }

    // ---------- UI ----------

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            ui.add(egui::Image::new(&self.ikon).fit_to_exact_size(Vec2::splat(30.0)));
            let sempit = ui.available_width() < 600.0;
            // Di HP nama mengalah saat tombol Pasang tampil supaya bilah muat.
            if !sempit || !platform::can_install() {
                ui.label(kit::judul("TStamp", 17.0));
            }
            if !sempit {
                ui.label(RichText::new("Timestamp foto untuk logbook").weak());
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if kit::tombol(ui, Some(Ikon::Tambah), if sempit { "Tambah" } else { "Tambah foto" }, Gaya::Biasa, 0.0, true).on_hover_text("Atau seret foto ke jendela, atau Ctrl+V").clicked() {
                    platform::pick_images(self.n.clone());
                }
                let ready = self.cur().is_some_and(|i| matches!(i.state, State::Ready));
                if kit::tombol(ui, Some(Ikon::Salin), if sempit { "" } else { "Salin ke clipboard" }, Gaya::Biasa, 0.0, ready).on_hover_text("Salin ke clipboard (Ctrl+C)").clicked() {
                    self.do_copy();
                }
                if platform::can_install() && kit::tombol(ui, Some(Ikon::Pasang), "Pasang", Gaya::Biasa, 0.0, true).on_hover_text("Pasang TStamp di perangkat ini, bisa dibuka tanpa internet").clicked() {
                    platform::install_app();
                }
            });
        });
    }

    fn statusbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            if let Some((d, t)) = self.progress {
                ui.add(egui::ProgressBar::new(d as f32 / t.max(1) as f32).desired_width(180.0).fill(warna(ui).aksen).text(format!("{d}/{t}")));
            }
            ui.label(RichText::new(&self.status).weak().small());
            if ui.available_width() < 500.0 {
                return;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new("Ctrl+V tempel · Ctrl+C salin · Delete hapus · Panah atas/bawah pilih").weak().small());
            });
        });
    }

    /// Aksi utama, menempel di dasar panel daftar.
    fn save_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let w = kit::bagi(ui, 2);
            let ready = self.cur().is_some_and(|i| matches!(i.state, State::Ready));
            if kit::tombol(ui, Some(Ikon::Simpan), "Simpan foto ini", Gaya::Biasa, w, ready).on_hover_text("Ctrl+S").clicked() {
                self.do_save_one();
            }
            let any = self.items.iter().any(|i| matches!(i.state, State::Ready));
            let label = if cfg!(target_arch = "wasm32") && !self.hp { "Simpan semua (ZIP)" } else { "Simpan semua" };
            if kit::tombol(ui, Some(Ikon::SimpanSemua), label, Gaya::Utama, w, any && self.progress.is_none()).on_hover_text("Ctrl+Shift+S").clicked() {
                self.do_save_all();
            }
        });
    }

    fn settings_panel(&mut self, ui: &mut egui::Ui) {
        let mut changed_logo = false;
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let scope = self.scope_label();
            kit::bagian(ui, "Tanggal", true, |ui| {
                kit::label(ui, "Tanggal mulai (YYYY-MM-DD)");
                let w = ui.available_width();
                if date_edit(ui, &mut self.def_date, &mut self.def_date_s, w) {
                    self.follow_dates();
                }
                if kit::tombol_penuh(ui, &format!("Terapkan ke {scope}")).clicked() {
                    self.apply_date();
                }
            });

            kit::bagian(ui, "Jam", true, |ui| {
                kit::segmen(ui, &mut self.s.random_mode, &[(true, "Jam acak"), (false, "Jam manual")]);
                if self.s.random_mode {
                    kit::label(ui, "Shift");
                    kit::segmen(ui, &mut self.s.shift, &[(Shift::Custom, "Kustom"), (Shift::Day, "Siang"), (Shift::Night, "Malam")]);
                    let sh = &mut self.s;
                    let [ds, de, ns, ne] = &mut self.shift_s;
                    let (a, b, bs, be) = match sh.shift {
                        Shift::Custom => (&mut sh.range_start, &mut sh.range_end, &mut self.start_s, &mut self.end_s),
                        Shift::Day => (&mut sh.day_start, &mut sh.day_end, ds, de),
                        Shift::Night => (&mut sh.night_start, &mut sh.night_end, ns, ne),
                    };
                    ui.horizontal(|ui| {
                        let w = kit::bagi(ui, 2);
                        for (judul, v, buf) in [("Dari", a, bs), ("Sampai", b, be)] {
                            ui.vertical(|ui| {
                                ui.set_width(w);
                                kit::label(ui, judul);
                                time_edit(ui, v, buf, w);
                            });
                        }
                    });
                    if self.s.shift == Shift::Night {
                        kit::label(ui, "Jam setelah 00.00 memakai tanggal berikutnya (tampil +1).");
                    }
                    kit::saklar(ui, "Berurutan naik per tanggal", &mut self.s.ascending);
                    if kit::tombol_penuh(ui, &format!("Acak jam {scope}")).clicked() {
                        self.randomize_times();
                    }
                } else {
                    let w = ui.available_width();
                    time_edit(ui, &mut self.manual_time, &mut self.manual_time_s, w);
                    if kit::tombol_penuh(ui, &format!("Terapkan ke {scope}")).clicked() {
                        self.apply_manual_time();
                    }
                }
            });

            kit::bagian(ui, "Keterangan", true, |ui| {
                kit::label(ui, "Lokasi");
                kit::isian(ui, &mut self.s.lokasi, "");
                kit::label(ui, "Hashtag");
                kit::isian(ui, &mut self.s.hashtag, "");
                kit::label(ui, "Teks tambahan");
                kit::isian(ui, &mut self.s.extra, "Opsional");
                ui.separator();
                kit::label(ui, "Baris yang ditampilkan");
                kit::saklar(ui, "Tanggal", &mut self.s.fmt.show_date);
                kit::saklar(ui, "Jam", &mut self.s.fmt.show_time);
                kit::saklar(ui, "Lokasi", &mut self.s.show_lokasi);
                kit::saklar(ui, "Hashtag", &mut self.s.show_hashtag);
                kit::saklar(ui, "Teks tambahan", &mut self.s.show_extra);
            });

            kit::bagian(ui, "Sebar tanggal otomatis", false, |ui| {
                kit::saklar(ui, "Lewati Sabtu dan Minggu", &mut self.s.skip_weekend);
                baris(ui, "Ganti hari tiap (foto)", |ui| {
                    ui.add(egui::DragValue::new(&mut self.s.auto_every).range(1..=999));
                });
                if kit::tombol_penuh(ui, &format!("Ganti hari untuk {scope}")).clicked() {
                    self.apply_auto_dates();
                }
                ui.separator();
                kit::label(ui, "Sebar dari tanggal mulai sampai");
                let w = ui.available_width();
                date_edit(ui, &mut self.end_date, &mut self.end_date_s, w);
                if kit::tombol_penuh(ui, &format!("Sebar rata {scope}")).on_hover_text("Foto dibagi rata ke setiap hari dari tanggal mulai sampai tanggal akhir, sesuai urutan daftar").clicked() {
                    self.apply_date_range();
                }
            });

            kit::bagian(ui, "Format tanggal dan jam", false, |ui| {
                let labels = [(DateFormat::Short, "16 Sep 2026"), (DateFormat::Slash, "16/09/2026"), (DateFormat::Long, "Rabu, 16 September 2026")];
                let cur = labels.iter().find(|l| l.0 == self.s.fmt.date_format).map_or("", |l| l.1);
                kit::label(ui, "Format tanggal");
                egui::ComboBox::from_id_salt("format_tanggal").width(ui.available_width()).selected_text(cur).show_ui(ui, |ui| {
                    for (v, t) in labels {
                        ui.selectable_value(&mut self.s.fmt.date_format, v, t);
                    }
                });
                kit::label(ui, "Pemisah jam");
                kit::segmen(ui, &mut self.s.fmt.dot_sep, &[(true, "16.22.41"), (false, "16:22:41")]);
                kit::label(ui, "Sistem jam");
                kit::segmen(ui, &mut self.s.fmt.hour12, &[(false, "24 jam"), (true, "12 jam")]);
                kit::saklar(ui, "Tampilkan detik", &mut self.s.fmt.seconds);
            });

            kit::bagian(ui, "Tampilan teks", false, |ui| {
                kit::label(ui, "Posisi");
                pos_picker(ui, &mut self.s.text_pos, "pos_text");
                kit::segmen(ui, &mut self.s.bold, &[(false, "Regular"), (true, "Bold")]);
                kit::penggeser(ui, "Ukuran", &mut self.s.text_scale, 50.0..=250.0);
                kit::penggeser(ui, "Margin", &mut self.s.margin, 0.0..=300.0);
                kit::penggeser(ui, "Transparansi", &mut self.s.opacity, 10.0..=100.0);
                kit::penggeser(ui, "Bayangan", &mut self.s.shadow, 0.0..=100.0);
                baris(ui, "Warna teks", |ui| {
                    ui.color_edit_button_srgb(&mut self.s.color);
                });
                ui.separator();
                kit::saklar(ui, "Kotak latar", &mut self.s.box_on);
                if self.s.box_on {
                    baris(ui, "Warna kotak", |ui| {
                        ui.color_edit_button_srgb(&mut self.s.box_color);
                    });
                    kit::penggeser(ui, "Transparansi", &mut self.s.box_opacity, 10.0..=100.0);
                }
            });

            kit::bagian(ui, "Logo", false, |ui| {
                match &self.logo_tex {
                    Some(t) => {
                        ui.vertical_centered(|ui| ui.add(egui::Image::new(t).max_size(Vec2::new(ui.available_width(), 70.0)).maintain_aspect_ratio(true)));
                    }
                    None => kit::label(ui, "Belum ada logo"),
                }
                ui.horizontal(|ui| {
                    let w = kit::bagi(ui, 2);
                    if kit::tombol(ui, None, "Pilih logo", Gaya::Biasa, w, true).clicked() {
                        platform::pick_logo(self.n.clone());
                    }
                    if kit::tombol(ui, None, "Hapus logo", Gaya::Bahaya, w, self.s.logo_png.is_some()).clicked() {
                        self.s.logo_png = None;
                        changed_logo = true;
                    }
                });
                kit::label(ui, "Posisi");
                pos_picker(ui, &mut self.s.logo_pos, "pos_logo");
                kit::penggeser(ui, "Ukuran", &mut self.s.logo_scale, 30.0..=250.0);
                kit::penggeser(ui, "Transparansi", &mut self.s.logo_opacity, 10.0..=100.0);
            });

            kit::bagian(ui, "Hasil dan nama file", false, |ui| {
                kit::segmen(ui, &mut self.s.png, &[(false, "JPG"), (true, "PNG")]);
                if !self.s.png {
                    let mut q = f32::from(self.s.quality);
                    kit::penggeser(ui, "Kualitas", &mut q, 60.0..=100.0);
                    self.s.quality = q as u8;
                }
                ui.separator();
                kit::label(ui, "Nama file");
                kit::isian(ui, &mut self.s.name_pattern, "{nama}_ts");
                kit::label(ui, "Token: {nama} {no} {tanggal} {jam} {lokasi}");
                baris(ui, "Nomor mulai", |ui| {
                    ui.add(egui::DragValue::new(&mut self.s.name_start).range(0..=99999));
                });
                baris(ui, "Jumlah digit", |ui| {
                    ui.add(egui::DragValue::new(&mut self.s.name_digits).range(1..=6));
                });
                if kit::tombol_penuh(ui, "Kembalikan ke {nama}_ts").clicked() {
                    self.s.name_pattern = "{nama}_ts".into();
                }
                if let Some(first) = self.items.first() {
                    let ext = if self.s.png { "png" } else { "jpg" };
                    kit::label(ui, &format!("Contoh: {}.{ext}", self.out_base(first)));
                }
            });
        });
        if changed_logo {
            let ctx = ui.ctx().clone();
            self.reload_logo(&ctx);
        }
    }

    fn scope_label(&self) -> String {
        let n = self.items.iter().filter(|i| i.checked).count();
        if n > 0 { format!("{n} foto dicentang") } else { "semua foto".into() }
    }

    fn preview_panel(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let avail = ui.available_size();
        let frame = kit::kartu(ui);
        let resp = frame
            .show(ui, |ui| {
                ui.set_min_size(avail - Vec2::splat(28.0));
                if self.items.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space((ui.available_height() / 2.0 - 90.0).max(0.0));
                        ui.add(egui::Image::new(&self.ikon).fit_to_exact_size(Vec2::splat(64.0)));
                        ui.add_space(6.0);
                        ui.label(kit::judul("Mulai dengan menambah foto", 17.0));
                        let hint = if self.hp { "Tanggal, jam, dan lokasi ditempel otomatis." } else { "Seret foto ke sini, tekan Ctrl+V, atau klik tombol di bawah." };
                        ui.label(RichText::new(hint).weak());
                        ui.add_space(6.0);
                        // Klik ditangani seluruh kartu di bawah.
                        kit::tombol(ui, Some(Ikon::Tambah), "Tambah foto", Gaya::Utama, 0.0, true);
                    });
                    return;
                }
                ui.centered_and_justified(|ui| {
                    let ready = self.cur().filter(|i| matches!(i.state, State::Ready) && i.proxy.is_some());
                    match ready {
                        Some(it) => {
                            let st = self.stamp_for(it);
                            let key = (it.id, st.clone());
                            if self.preview.as_ref().map(|p| &p.key) != Some(&key) {
                                let img = stamp::render(it.proxy.as_ref().unwrap(), &st);
                                let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
                                let tex = ctx.load_texture("preview", ci, egui::TextureOptions::LINEAR);
                                self.preview = Some(Preview { key, tex });
                            }
                            let p = self.preview.as_ref().unwrap();
                            ui.add(egui::Image::new(&p.tex).max_size(ui.available_size()).maintain_aspect_ratio(true).shrink_to_fit().corner_radius(8.0));
                        }
                        None => {
                            let loading = self.cur().is_some_and(|i| matches!(i.state, State::Loading));
                            if loading {
                                ui.spinner();
                            } else {
                                ui.label(RichText::new("Pilih foto di daftar").size(15.0).weak());
                            }
                        }
                    }
                });
            })
            .response
            .interact(Sense::click());
        if resp.clicked() && self.items.is_empty() {
            platform::pick_images(self.n.clone());
        }
        egui::Popup::context_menu(&resp).show(|ui| {
            // Browser hanya mengizinkan tempel lewat Ctrl+V.
            #[cfg(not(target_arch = "wasm32"))]
            if ui.button("Tempel").clicked() && !self.paste_files() {
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                ctx.request_repaint();
            }
            if ui.button("Tambah foto").clicked() {
                platform::pick_images(self.n.clone());
            }
            ui.separator();
            let ready = self.cur().is_some_and(|i| matches!(i.state, State::Ready));
            if ui.add_enabled(ready, egui::Button::new("Salin ke clipboard")).clicked() {
                self.do_copy();
            }
            if ui.add_enabled(ready, egui::Button::new("Simpan foto ini")).clicked() {
                self.do_save_one();
            }
        });
        if hovering {
            let r = resp.rect;
            ui.painter().rect_stroke(r, 14.0, egui::Stroke::new(2.5, warna(ui).aksen), egui::StrokeKind::Inside);
        }
    }

    fn list_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading(format!("Daftar foto ({})", self.items.len()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let titik = kit::tombol(ui, Some(Ikon::Menu), "", Gaya::Biasa, 0.0, !self.items.is_empty()).on_hover_text("Kelola");
                egui::Popup::menu(&titik).show(|ui| {
                    if ui.button("Urutkan menurut nama").clicked() {
                        self.sort_items(true);
                        ui.close();
                    }
                    if ui.button("Urutkan menurut tanggal dan jam").clicked() {
                        self.sort_items(false);
                        ui.close();
                    }
                    if ui.button("Balikkan urutan").clicked() {
                        self.reverse_items();
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Kosongkan daftar").clicked() {
                        self.clear_all();
                        ui.close();
                    }
                });
            });
        });
        ui.horizontal(|ui| {
            let n = self.items.iter().filter(|i| i.checked).count();
            let mut all = n > 0 && n == self.items.len();
            if ui.checkbox(&mut all, "Pilih semua").changed() {
                for it in &mut self.items {
                    it.checked = all;
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if kit::tombol(ui, Some(Ikon::Hapus), "Hapus dicentang", Gaya::Bahaya, 0.0, n > 0).clicked() {
                    let ids: Vec<u64> = self.items.iter().filter(|i| i.checked).map(|i| i.id).collect();
                    for id in ids {
                        self.remove(id);
                    }
                }
            });
        });
        if self.items.is_empty() {
            kit::kartu(ui).show(ui, |ui| {
                ui.set_min_size(ui.available_size());
                ui.centered_and_justified(|ui| ui.label(RichText::new("Belum ada foto.").weak()));
            });
            return;
        }

        let mut action: Option<(u64, &'static str)> = None;
        let mut row_rects: Vec<egui::Rect> = Vec::new();
        let mut dropped: Option<(usize, usize)> = None;
        let selected = self.selected;
        let hp = self.hp;
        let hints: Vec<String> = self.items.iter().map(|x| self.out_base(x)).collect();
        let lokasi_hint = self.s.lokasi.clone();
        let hashtag_hint = self.s.hashtag.clone();

        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            let n_items = self.items.len();
            for i in 0..n_items {
                let it = &mut self.items[i];
                let is_sel = selected == Some(it.id);
                let garis = if is_sel { egui::Stroke::new(2.0, warna(ui).aksen) } else { egui::Stroke::new(2.0, warna(ui).kartu) };
                let out = kit::kartu(ui).inner_margin(10.0).stroke(garis).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        // Di HP urutan diubah lewat Naik/Turun atau tekan lama, supaya baris muat.
                        let id = ui.scope_id().with(("row", it.id));
                        if !hp {
                        ui.dnd_drag_source(id, i, |ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::new(12.0, 40.0), Sense::hover());
                            for k in 0..3 {
                                for c in 0..2 {
                                    ui.painter().circle_filled(r.center() + egui::vec2(c as f32 * 6.0 - 3.0, k as f32 * 7.0 - 7.0), 1.4, ui.visuals().weak_text_color());
                                }
                            }
                        })
                        .response
                        .on_hover_text("Geser untuk mengubah urutan");
                        }
                        ui.checkbox(&mut it.checked, "");
                        match &it.thumb {
                            Some(t) => {
                                ui.add(egui::Image::new(t).fit_to_exact_size(Vec2::new(56.0, 42.0)).corner_radius(5.0));
                            }
                            None => {
                                let (r, _) = ui.allocate_exact_size(Vec2::new(56.0, 42.0), Sense::hover());
                                ui.painter().rect_filled(r, 5.0, ui.visuals().extreme_bg_color);
                                if matches!(it.state, State::Loading) {
                                    ui.put(r, egui::Spinner::new().size(18.0));
                                }
                            }
                        }
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                let title = format!("{}. {}", i + 1, it.name);
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if kit::tombol_panah(ui, it.open).on_hover_text("Pengaturan khusus foto ini").clicked() {
                                        it.open = !it.open;
                                    }
                                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                        ui.add(egui::Label::new(kit::judul(title, 13.0)).truncate());
                                    });
                                });
                            });
                            if let State::Failed(e) = &it.state {
                                ui.colored_label(ui.visuals().error_fg_color, format!("Gagal dibaca: {e}"));
                            } else {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 3.0;
                                    if !hp && ui.add(egui::Button::new("−").min_size(Vec2::new(26.0, 30.0))).on_hover_text("Mundur sehari").clicked() {
                                        it.date = it.date.add_days(-1);
                                        it.date_manual = true;
                                        it.date_s = it.date.iso();
                                        action = Some((it.id, "date"));
                                    }
                                    if date_edit(ui, &mut it.date, &mut it.date_s, if hp { 90.0 } else { 96.0 }) {
                                        it.date_manual = true;
                                        action = Some((it.id, "date"));
                                    }
                                    if !hp && ui.add(egui::Button::new("+").min_size(Vec2::new(26.0, 30.0))).on_hover_text("Maju sehari").clicked() {
                                        it.date = it.date.add_days(1);
                                        it.date_manual = true;
                                        it.date_s = it.date.iso();
                                        action = Some((it.id, "date"));
                                    }
                                    ui.add_space(4.0);
                                    if time_edit(ui, &mut it.time, &mut it.time_s, if hp { 70.0 } else { 74.0 }) {
                                        it.carry = false;
                                        action = Some((it.id, "time"));
                                    }
                                    if it.carry {
                                        ui.label(RichText::new("+1").strong()).on_hover_text("Lewat tengah malam: di stempel tanggalnya satu hari setelah tanggal shift");
                                    }
                                });
                            }
                        });
                    });
                    if it.open {
                        ui.separator();
                        kit::label(ui, "Lokasi");
                        kit::isian(ui, &mut it.o.lokasi, if lokasi_hint.is_empty() { "Ikuti umum" } else { &lokasi_hint });
                        kit::label(ui, "Hashtag");
                        kit::isian(ui, &mut it.o.hashtag, if hashtag_hint.is_empty() { "Ikuti umum" } else { &hashtag_hint });
                        kit::label(ui, "Nama file output");
                        kit::isian(ui, &mut it.o.out_name, &hints[i]);
                        ui.horizontal(|ui| {
                            let w = kit::bagi(ui, 2);
                            ui.vertical(|ui| {
                                ui.set_width(w);
                                kit::label(ui, "Posisi teks");
                                let cur = it.o.pos.map_or("Ikuti umum", |p| POS_NAME[p as usize]);
                                egui::ComboBox::from_id_salt(("pos", it.id)).width(w).selected_text(cur).show_ui(ui, |ui| {
                                    ui.selectable_value(&mut it.o.pos, None, "Ikuti umum");
                                    for (k, n) in POS_NAME.iter().enumerate() {
                                        ui.selectable_value(&mut it.o.pos, Some(k as u8), *n);
                                    }
                                });
                            });
                            ui.vertical(|ui| {
                                ui.set_width(w);
                                kit::label(ui, "Shift");
                                let cur = match it.o.shift { None => "Ikuti umum", Some(Shift::Custom) => "Kustom", Some(Shift::Day) => "Siang", Some(Shift::Night) => "Malam" };
                                egui::ComboBox::from_id_salt(("shift", it.id)).width(w).selected_text(cur).show_ui(ui, |ui| {
                                    ui.selectable_value(&mut it.o.shift, None, "Ikuti umum");
                                    ui.selectable_value(&mut it.o.shift, Some(Shift::Day), "Siang");
                                    ui.selectable_value(&mut it.o.shift, Some(Shift::Night), "Malam");
                                    ui.selectable_value(&mut it.o.shift, Some(Shift::Custom), "Kustom");
                                });
                            });
                        });
                        let mut custom = it.o.scale.is_some();
                        if kit::saklar(ui, "Ukuran teks khusus", &mut custom).changed() {
                            it.o.scale = custom.then_some(100.0);
                        }
                        if let Some(s) = &mut it.o.scale {
                            kit::penggeser(ui, "Ukuran", s, 30.0..=300.0);
                        }
                        kit::saklar(ui, "Sembunyikan logo", &mut it.o.hide_logo);
                        kit::saklar(ui, "Sembunyikan teks", &mut it.o.hide_text);
                        for grup in [
                            [("Naik", "up"), ("Turun", "down"), ("Gandakan", "dup")],
                            [("Acak jam", "rand"), ("Ikuti umum", "reset"), ("Hapus", "del")],
                        ] {
                            ui.horizontal(|ui| {
                                let w = kit::bagi(ui, 3);
                                for (label, what) in grup {
                                    let gaya = if what == "del" { Gaya::Bahaya } else { Gaya::Biasa };
                                    if kit::tombol(ui, None, label, gaya, w, true).clicked() {
                                        if what == "reset" {
                                            it.o = ItemOpts::default();
                                        } else {
                                            action = Some((it.id, what));
                                        }
                                    }
                                }
                            });
                        }
                    }
                });
                let rect = out.response.rect;
                row_rects.push(rect);
                // Klik di mana pun pada baris memilih foto (tanpa menutupi isian di dalamnya).
                if action.is_none() && ui.input(|i| i.pointer.primary_clicked()) && ui.rect_contains_pointer(rect) {
                    action = Some((it.id, "select"));
                }
                // Dicek manual, bukan lewat respons baris: isian dan label di dalam baris menelan klik kanan.
                let right = ui.input(|i| i.pointer.secondary_clicked()) && ui.rect_contains_pointer(rect);
                if right {
                    action = Some((it.id, "select"));
                }
                egui::Popup::context_menu(&out.response)
                    .id(ui.scope_id().with(("menu", it.id)))
                    .open_memory(right.then_some(egui::SetOpenCommand::Bool(true)))
                    .show(|ui| {
                        let ready = matches!(it.state, State::Ready);
                        for (label, what, on) in [
                            ("Salin ke clipboard", "copy", ready),
                            ("Simpan foto ini", "save", ready),
                            ("Gandakan", "dup", ready),
                            ("Acak jam", "rand", true),
                            ("Naik", "up", i > 0),
                            ("Turun", "down", i + 1 < n_items),
                        ] {
                            if ui.add_enabled(on, egui::Button::new(label)).clicked() {
                                action = Some((it.id, what));
                            }
                        }
                        ui.separator();
                        if ui.button(RichText::new("Hapus").color(ui.visuals().error_fg_color)).clicked() {
                            action = Some((it.id, "del"));
                        }
                    });
                ui.add_space(2.0);
            }

            // Penyisipan hasil seret: garis penanda dan eksekusi saat dilepas.
            if let Some(from) = egui::DragAndDrop::payload::<usize>(ui.ctx()).map(|p| *p) {
                if let Some(p) = ui.input(|i| i.pointer.interact_pos()) {
                    let slot = row_rects.iter().position(|r| p.y < r.center().y).unwrap_or(row_rects.len());
                    let y = if slot < row_rects.len() { row_rects[slot].top() - 2.0 } else { row_rects.last().map_or(0.0, |r| r.bottom() + 1.0) };
                    let x = row_rects.first().map_or(ui.min_rect().x_range(), |r| r.x_range());
                    ui.painter().hline(x, y, egui::Stroke::new(2.5, warna(ui).aksen));
                    if ui.input(|i| i.pointer.any_released()) {
                        dropped = Some((from, slot));
                    }
                }
            }
        });

        if let Some((from, slot)) = dropped {
            egui::DragAndDrop::clear_payload(ui.ctx());
            self.move_item(from, slot);
        }
        if let Some((id, what)) = action {
            match what {
                "del" => self.remove(id),
                "rand" => {
                    if let Some(i) = self.idx(id) {
                        let sh = self.shift_of(i);
                        let (t, c) = self.rand_time(sh);
                        self.items[i].time = t;
                        self.items[i].carry = c;
                        self.items[i].time_s = fmt_hms(t);
                    }
                    self.selected = Some(id);
                }
                "up" => self.shift_item(id, -1),
                "down" => self.shift_item(id, 1),
                "dup" => self.duplicate(id),
                "copy" => {
                    self.selected = Some(id);
                    self.do_copy();
                }
                "save" => {
                    self.selected = Some(id);
                    self.do_save_one();
                }
                "date" => {
                    // Foto lain yang mengikuti tanggal ikut berubah.
                    self.follow_dates();
                    self.selected = Some(id);
                }
                _ => self.selected = Some(id),
            }
        }
    }

    fn handle_input(&mut self, ctx: &egui::Context) {
        // Foto yang dijatuhkan ke jendela.
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if !dropped.is_empty() {
            platform::read_dropped(dropped, self.n.clone());
        }
        // egui tidak mengirim event bila clipboard berisi file, jadi tangkap saat V dilepas.
        // Jeda 0,5 detik: Ctrl sering dilepas lebih dulu daripada V.
        #[cfg(not(target_arch = "wasm32"))]
        {
            let (now, ctrl, v_up) = ctx.input(|i| (i.time, i.modifiers.command, i.key_released(egui::Key::V)));
            if ctrl {
                self.ctrl_at = now;
            }
            if v_up && now - self.ctrl_at < 0.5 {
                self.paste_files();
            }
        }
        // Paste gambar (desktop; di web ditangani platform::install_web_paste).
        let pasted: Vec<Arc<egui::ColorImage>> = ctx.input(|i| {
            i.events.iter().filter_map(|e| if let egui::Event::PasteImage(img) = e { Some(img.clone()) } else { None }).collect()
        });
        let mut files = Vec::new();
        for ci in pasted {
            let [w, h] = ci.resolution();
            let raw: Vec<u8> = ci.pixels().iter().flat_map(|c| c.to_array()).collect();
            if let Some(img) = RgbaImage::from_raw(w as u32, h as u32, raw) {
                if let Ok(png) = stamp::encode_png(&img) {
                    files.push((String::new(), png));
                }
            }
        }
        if !files.is_empty() {
            self.add_files(files);
        }

        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let (copy, save, save_all, del, up, down) = ctx.input(|i| {
            (
                i.events.iter().any(|e| matches!(e, egui::Event::Copy)),
                i.modifiers.command && !i.modifiers.shift && i.key_pressed(egui::Key::S),
                i.modifiers.command && i.modifiers.shift && i.key_pressed(egui::Key::S),
                i.key_pressed(egui::Key::Delete),
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown),
            )
        });
        if copy {
            self.do_copy();
        }
        if save {
            self.do_save_one();
        }
        if save_all && self.progress.is_none() {
            self.do_save_all();
        }
        if del {
            if let Some(id) = self.selected {
                self.remove(id);
            }
        }
        if up || down {
            if let Some(i) = self.selected.and_then(|id| self.idx(id)) {
                let j = if up { i.saturating_sub(1) } else { (i + 1).min(self.items.len() - 1) };
                self.selected = Some(self.items[j].id);
            }
        }
    }
}

/// Isian tanggal teks. Mengembalikan true bila nilai berubah menjadi tanggal sah.
fn date_edit(ui: &mut egui::Ui, d: &mut Date, buf: &mut String, w: f32) -> bool {
    let valid = Date::parse(buf).is_some();
    let mut te = kit::baku(egui::TextEdit::singleline(buf)).desired_width(w).hint_text("YYYY-MM-DD");
    if !valid {
        te = te.text_color(ui.visuals().error_fg_color);
    }
    let r = ui.add(te);
    if r.changed() {
        if let Some(nd) = Date::parse(buf) {
            *d = nd;
            return true;
        }
    }
    if r.lost_focus() {
        *buf = d.iso();
    }
    false
}

fn time_edit(ui: &mut egui::Ui, t: &mut Secs, buf: &mut String, w: f32) -> bool {
    let valid = parse_time(buf).is_some();
    let mut te = kit::baku(egui::TextEdit::singleline(buf)).desired_width(w).hint_text("HH:MM:SS");
    if !valid {
        te = te.text_color(ui.visuals().error_fg_color);
    }
    let r = ui.add(te);
    if r.changed() {
        if let Some(nt) = parse_time(buf) {
            *t = nt;
            return true;
        }
    }
    if r.lost_focus() {
        *buf = fmt_hms(*t);
    }
    false
}

/// Label di kiri, kontrol di kanan.
fn baris(ui: &mut egui::Ui, label: &str, isi: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.with_layout(Layout::right_to_left(Align::Center), isi);
    });
}

/// Pemilih posisi 9 titik.
fn pos_picker(ui: &mut egui::Ui, v: &mut u8, id: &str) {
    ui.push_id(id, |ui| {
        // Selebar kartu, seperti bingkai foto.
        let (w, h) = (((ui.available_width() - 12.0) / 3.0).floor(), 26.0);
        let (rect, _) = ui.allocate_exact_size(Vec2::new(w * 3.0 + 12.0, h * 3.0 + 12.0), Sense::hover());
        for k in 0..9u8 {
            let (r, c) = ((k / 3) as f32, (k % 3) as f32);
            let cell = egui::Rect::from_min_size(rect.min + egui::vec2(c * (w + 6.0), r * (h + 6.0)), Vec2::new(w, h));
            let resp = ui.interact(cell, ui.scope_id().with(k), Sense::click()).on_hover_text(POS_NAME[k as usize]);
            if resp.clicked() {
                *v = k;
            }
            let t = warna(ui);
            let on = *v == k;
            ui.painter().rect_filled(cell, 7.0, if on { t.aksen } else if resp.hovered() { t.sorot } else { t.isi });
            ui.painter().circle_filled(cell.center(), 3.5, if on { t.di_aksen } else { t.teks2 });
        }
    });
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.drain(&ctx);
        self.handle_input(&ctx);

        let latar = warna(ui).dasar;
        let tepi = |l: i8, r: i8, t: i8, b: i8| egui::Frame::new().fill(latar).inner_margin(egui::Margin { left: l, right: r, top: t, bottom: b });
        // Lebar asli layar, sebelum pembesaran HP.
        let lebar = ctx.content_rect().width() * ctx.zoom_factor();
        let hp = lebar < 700.0;
        if hp != self.hp {
            self.hp = hp;
            ctx.set_zoom_factor(if hp { 1.2 } else { 1.0 });
        }
        if lebar < 900.0 {
            egui::Panel::top("toolbar_hp").exact_size(52.0).show_separator_line(false).frame(tepi(12, 12, 0, 0)).show(ui, |ui| self.toolbar(ui));
            egui::Panel::bottom("dock").exact_size(72.0).resizable(false).show_separator_line(false).frame(tepi(12, 12, 8, 10)).show(ui, |ui| {
                kit::dock(ui, &mut self.tab, &[(Ikon::Foto, "Foto"), (Ikon::Daftar, "Daftar"), (Ikon::Atur, "Atur")]);
            });
            if self.tab != 2 {
                egui::Panel::bottom("simpan_hp").resizable(false).show_separator_line(false).frame(tepi(12, 12, 8, 0)).show(ui, |ui| self.save_bar(ui));
            }
            if !self.status.is_empty() || self.progress.is_some() {
                egui::Panel::bottom("status_hp").exact_size(26.0).show_separator_line(false).frame(tepi(14, 14, 0, 0)).show(ui, |ui| self.statusbar(ui));
            }
            egui::CentralPanel::default().frame(tepi(12, 12, 0, 0)).show(ui, |ui| match self.tab {
                0 => self.preview_panel(ui),
                1 => self.list_panel(ui),
                _ => self.settings_panel(ui),
            });
            return;
        }
        egui::Panel::top("toolbar").exact_size(56.0).show_separator_line(false).frame(tepi(16, 12, 0, 0)).show(ui, |ui| self.toolbar(ui));
        egui::Panel::bottom("statusbar").exact_size(32.0).show_separator_line(false).frame(tepi(16, 16, 0, 0)).show(ui, |ui| self.statusbar(ui));
        egui::Panel::left("settings").default_size(312.0).size_range(300.0..=460.0).show_separator_line(false).frame(tepi(12, 6, 0, 0)).show(ui, |ui| self.settings_panel(ui));
        egui::Panel::right("list").default_size(400.0).size_range(390.0..=560.0).show_separator_line(false).frame(tepi(6, 12, 0, 0)).show(ui, |ui| {
            egui::Panel::bottom("simpan").show_separator_line(false).frame(tepi(0, 0, 10, 0)).show(ui, |ui| self.save_bar(ui));
            egui::CentralPanel::default().frame(tepi(0, 0, 0, 0)).show(ui, |ui| self.list_panel(ui));
        });
        egui::CentralPanel::default().frame(tepi(6, 6, 0, 0)).show(ui, |ui| self.preview_panel(ui));
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, STORAGE_KEY, &self.s);
    }
}
