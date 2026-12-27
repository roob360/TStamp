//! Antarmuka TStamp (egui): panel pengaturan, pratinjau, dan daftar foto.
use crate::core::*;
use crate::platform::{self, ExportCfg, ExportItem, Loaded, Msg, Notify};
use crate::stamp::{self, LogoOpts, Stamp, TextOpts};
use egui::{Align, Color32, Layout, RichText, Sense, Vec2};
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
    preview: Option<Preview>,
    status: String,
    progress: Option<(usize, usize)>,
    /// Waktu terakhir Ctrl terlihat ditekan (untuk tempel file, lihat handle_input).
    #[cfg(not(target_arch = "wasm32"))]
    ctrl_at: f64,
}

fn today() -> Date {
    // 86400000 ms per hari; zona waktu UTC cukup sebagai tanggal awal, bisa diubah pengguna.
    Date::from_days((platform::now_ms() / 86_400_000.0) as i64)
}

fn setup_fonts(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    f.font_data.insert("roboto".into(), Arc::new(egui::FontData::from_static(stamp::regular_font_bytes())));
    f.font_data.insert("roboto-bold".into(), Arc::new(egui::FontData::from_static(stamp::bold_font_bytes())));
    f.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "roboto".into());
    ctx.set_fonts(f);
}

fn setup_style(ctx: &egui::Context) {
    ctx.all_styles_mut(|st| {
        st.spacing.item_spacing = egui::vec2(8.0, 7.0);
        st.spacing.button_padding = egui::vec2(10.0, 5.0);
        st.spacing.interact_size.y = 26.0;
        st.spacing.slider_width = 150.0;
        let r = egui::CornerRadius::same(7);
        st.visuals.widgets.noninteractive.corner_radius = r;
        st.visuals.widgets.inactive.corner_radius = r;
        st.visuals.widgets.hovered.corner_radius = r;
        st.visuals.widgets.active.corner_radius = r;
        st.visuals.widgets.open.corner_radius = r;
        st.visuals.window_corner_radius = egui::CornerRadius::same(12);
    });
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> App {
        setup_fonts(&cc.egui_ctx);
        setup_style(&cc.egui_ctx);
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
            ui.add_space(4.0);
            ui.label(RichText::new("TStamp").size(18.0).strong());
            ui.label(RichText::new("Timestamp foto untuk logbook").weak());
            ui.add_space(12.0);
            if ui.button("Tambah foto").on_hover_text("Atau seret foto ke jendela, atau Ctrl+V").clicked() {
                platform::pick_images(self.n.clone());
            }
            let ready = self.cur().is_some_and(|i| matches!(i.state, State::Ready));
            if ui.add_enabled(ready, egui::Button::new("Salin ke clipboard")).on_hover_text("Ctrl+C").clicked() {
                self.do_copy();
            }
            if ui.add_enabled(ready, egui::Button::new("Simpan foto ini")).on_hover_text("Ctrl+S").clicked() {
                self.do_save_one();
            }
            let any = self.items.iter().any(|i| matches!(i.state, State::Ready));
            let all_label = if cfg!(target_arch = "wasm32") { "Simpan semua (ZIP)" } else { "Simpan semua" };
            let b = egui::Button::new(RichText::new(all_label).strong().color(Color32::WHITE)).fill(ui.visuals().selection.bg_fill);
            if ui.add_enabled(any && self.progress.is_none(), b).on_hover_text("Ctrl+Shift+S").clicked() {
                self.do_save_all();
            }
        });
    }

    fn statusbar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            if let Some((d, t)) = self.progress {
                ui.add(egui::ProgressBar::new(d as f32 / t.max(1) as f32).desired_width(180.0).text(format!("{d}/{t}")));
            }
            ui.label(RichText::new(&self.status).weak());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new("Ctrl+V tempel · Ctrl+C salin · Delete hapus · Panah atas/bawah pilih").weak().small());
            });
        });
    }

    fn settings_panel(&mut self, ui: &mut egui::Ui) {
        let mut changed_logo = false;
        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::CollapsingHeader::new("Tanggal dan jam").default_open(true).show(ui, |ui| {
                ui.label("Tanggal mulai (YYYY-MM-DD)");
                ui.horizontal(|ui| {
                    if date_edit(ui, &mut self.def_date, &mut self.def_date_s) {
                        self.follow_dates();
                    }
                });
                if ui.button(format!("Terapkan tanggal: {}", self.scope_label())).clicked() {
                    self.apply_date();
                }
                ui.separator();
                ui.label(RichText::new("Batch tanggal").strong());
                ui.checkbox(&mut self.s.skip_weekend, "Lewati Sabtu dan Minggu");
                ui.horizontal(|ui| {
                    ui.label("Ganti hari tiap");
                    ui.add(egui::DragValue::new(&mut self.s.auto_every).range(1..=999));
                    ui.label("foto");
                });
                if ui.button(format!("Tanggal otomatis: {}", self.scope_label())).clicked() {
                    self.apply_auto_dates();
                }
                ui.horizontal(|ui| {
                    ui.label("Sampai tanggal");
                    date_edit(ui, &mut self.end_date, &mut self.end_date_s);
                });
                if ui.button(format!("Sebar ke rentang tanggal: {}", self.scope_label())).on_hover_text("Foto dibagi rata ke setiap hari dari tanggal mulai sampai tanggal akhir, sesuai urutan daftar").clicked() {
                    self.apply_date_range();
                }
                ui.separator();
                ui.label(RichText::new("Jam").strong());
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.s.random_mode, true, "Jam acak");
                    ui.selectable_value(&mut self.s.random_mode, false, "Jam manual");
                });
                let sh = &mut self.s;
                for (v, name, a, b, ia) in [
                    (Shift::Custom, "Kustom", &mut sh.range_start, &mut sh.range_end, 99usize),
                    (Shift::Day, "Siang", &mut sh.day_start, &mut sh.day_end, 0),
                    (Shift::Night, "Malam", &mut sh.night_start, &mut sh.night_end, 2),
                ] {
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut sh.shift, v, name);
                        let (bs, be) = if ia == 99 { (&mut self.start_s, &mut self.end_s) } else {
                            let (l, r) = self.shift_s.split_at_mut(ia + 1);
                            (&mut l[ia], &mut r[0])
                        };
                        time_edit(ui, a, bs);
                        ui.label("–");
                        time_edit(ui, b, be);
                    });
                }
                ui.label(RichText::new("Shift malam melewati 00.00: jam setelah tengah malam memakai tanggal berikutnya (tampil +1).").weak().small());
                ui.checkbox(&mut self.s.ascending, "Berurutan naik (per tanggal dan shift)");
                if ui.button(format!("Acak jam: {}", self.scope_label())).clicked() {
                    self.randomize_times();
                }
                ui.horizontal(|ui| {
                    ui.label("Jam manual");
                    time_edit(ui, &mut self.manual_time, &mut self.manual_time_s);
                });
                if ui.button(format!("Terapkan jam: {}", self.scope_label())).clicked() {
                    self.apply_manual_time();
                }
            });

            egui::CollapsingHeader::new("Keterangan").default_open(true).show(ui, |ui| {
                let w = ui.available_width();
                ui.label("Lokasi");
                ui.add(egui::TextEdit::singleline(&mut self.s.lokasi).desired_width(w));
                ui.label("Hashtag");
                ui.add(egui::TextEdit::singleline(&mut self.s.hashtag).desired_width(w));
                ui.label("Teks tambahan");
                ui.add(egui::TextEdit::singleline(&mut self.s.extra).hint_text("Opsional").desired_width(w));
                ui.label("Baris yang ditampilkan");
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut self.s.fmt.show_date, "Tanggal");
                    ui.checkbox(&mut self.s.fmt.show_time, "Jam");
                    ui.checkbox(&mut self.s.show_lokasi, "Lokasi");
                    ui.checkbox(&mut self.s.show_hashtag, "Hashtag");
                    ui.checkbox(&mut self.s.show_extra, "Tambahan");
                });
            });

            egui::CollapsingHeader::new("Format tanggal dan jam").show(ui, |ui| {
                let labels = [(DateFormat::Short, "16 Sep 2026"), (DateFormat::Slash, "16/09/2026"), (DateFormat::Long, "Rabu, 16 September 2026")];
                let cur = labels.iter().find(|l| l.0 == self.s.fmt.date_format).map_or("", |l| l.1);
                egui::ComboBox::from_label("Format tanggal").selected_text(cur).show_ui(ui, |ui| {
                    for (v, t) in labels {
                        ui.selectable_value(&mut self.s.fmt.date_format, v, t);
                    }
                });
                ui.label("Pemisah jam");
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.s.fmt.dot_sep, true, "16.22.41");
                    ui.selectable_value(&mut self.s.fmt.dot_sep, false, "16:22:41");
                });
                ui.label("Sistem jam");
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.s.fmt.hour12, false, "24 jam");
                    ui.selectable_value(&mut self.s.fmt.hour12, true, "12 jam");
                });
                ui.checkbox(&mut self.s.fmt.seconds, "Tampilkan detik");
            });

            egui::CollapsingHeader::new("Tampilan teks").show(ui, |ui| {
                ui.label("Posisi");
                pos_picker(ui, &mut self.s.text_pos, "pos_text");
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.s.bold, false, "Regular");
                    ui.selectable_value(&mut self.s.bold, true, "Bold");
                });
                pct_slider(ui, "Ukuran", &mut self.s.text_scale, 50.0..=250.0);
                pct_slider(ui, "Margin", &mut self.s.margin, 0.0..=300.0);
                ui.horizontal(|ui| {
                    ui.color_edit_button_srgb(&mut self.s.color);
                    ui.label("Warna teks");
                });
                pct_slider(ui, "Transparansi", &mut self.s.opacity, 10.0..=100.0);
                pct_slider(ui, "Bayangan", &mut self.s.shadow, 0.0..=100.0);
                ui.checkbox(&mut self.s.box_on, "Kotak latar");
                ui.add_enabled_ui(self.s.box_on, |ui| {
                    ui.horizontal(|ui| {
                        ui.color_edit_button_srgb(&mut self.s.box_color);
                        ui.label("Warna kotak");
                    });
                    pct_slider(ui, "Transparansi kotak", &mut self.s.box_opacity, 10.0..=100.0);
                });
            });

            egui::CollapsingHeader::new("Logo").default_open(true).show(ui, |ui| {
                match &self.logo_tex {
                    Some(t) => {
                        ui.add(egui::Image::new(t).max_size(Vec2::new(ui.available_width(), 70.0)).maintain_aspect_ratio(true));
                    }
                    None => {
                        ui.label(RichText::new("Belum ada logo").weak());
                    }
                }
                ui.horizontal(|ui| {
                    if ui.button("Pilih logo").clicked() {
                        platform::pick_logo(self.n.clone());
                    }
                    if ui.add_enabled(self.s.logo_png.is_some(), egui::Button::new("Hapus logo")).clicked() {
                        self.s.logo_png = None;
                        changed_logo = true;
                    }
                });
                ui.label("Posisi");
                pos_picker(ui, &mut self.s.logo_pos, "pos_logo");
                pct_slider(ui, "Ukuran", &mut self.s.logo_scale, 30.0..=250.0);
                pct_slider(ui, "Transparansi", &mut self.s.logo_opacity, 10.0..=100.0);
            });

            egui::CollapsingHeader::new("Output").default_open(true).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.s.png, false, "JPG");
                    ui.selectable_value(&mut self.s.png, true, "PNG");
                });
                ui.add_enabled(!self.s.png, egui::Slider::new(&mut self.s.quality, 60..=100).text("Kualitas JPG"));
                ui.separator();
                ui.label(RichText::new("Nama file").strong());
                ui.add(egui::TextEdit::singleline(&mut self.s.name_pattern).desired_width(f32::INFINITY).hint_text("{nama}_ts"));
                ui.label(RichText::new("Token: {nama} {no} {tanggal} {jam} {lokasi}").weak().small());
                ui.horizontal(|ui| {
                    ui.label("Nomor mulai");
                    ui.add(egui::DragValue::new(&mut self.s.name_start).range(0..=99999));
                    ui.label("Digit");
                    ui.add(egui::DragValue::new(&mut self.s.name_digits).range(1..=6));
                });
                if ui.small_button("Kembalikan ke {nama}_ts").clicked() {
                    self.s.name_pattern = "{nama}_ts".into();
                }
                if let Some(first) = self.items.first() {
                    let ext = if self.s.png { "png" } else { "jpg" };
                    ui.label(RichText::new(format!("Contoh: {}.{ext}", self.out_base(first))).weak());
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
        if n > 0 { format!("{n} dicentang") } else { "semua foto".into() }
    }

    fn preview_panel(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let avail = ui.available_size();
        let frame = egui::Frame::new().fill(ui.visuals().extreme_bg_color).corner_radius(10.0).inner_margin(12.0);
        let resp = frame
            .show(ui, |ui| {
                ui.set_min_size(avail - Vec2::splat(24.0));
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
                            ui.add(egui::Image::new(&p.tex).max_size(ui.available_size()).maintain_aspect_ratio(true).shrink_to_fit());
                        }
                        None => {
                            let loading = self.cur().is_some_and(|i| matches!(i.state, State::Loading));
                            if loading {
                                ui.spinner();
                            } else {
                                let hint = if self.items.is_empty() {
                                    "Seret foto ke sini, tekan Ctrl+V, atau klik untuk memilih foto"
                                } else {
                                    "Pilih foto di daftar"
                                };
                                ui.label(RichText::new(hint).size(16.0).weak());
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
            ui.painter().rect_stroke(r, 10.0, egui::Stroke::new(2.5, ui.visuals().selection.bg_fill), egui::StrokeKind::Inside);
        }
    }

    fn list_panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading(format!("Daftar foto ({})", self.items.len()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.menu_button("Kelola", |ui| {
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
                if ui.add_enabled(n > 0, egui::Button::new("Hapus dicentang")).clicked() {
                    let ids: Vec<u64> = self.items.iter().filter(|i| i.checked).map(|i| i.id).collect();
                    for id in ids {
                        self.remove(id);
                    }
                }
            });
        });
        ui.separator();
        if self.items.is_empty() {
            ui.label(RichText::new("Belum ada foto.").weak());
            return;
        }

        let mut action: Option<(u64, &'static str)> = None;
        let mut row_rects: Vec<egui::Rect> = Vec::new();
        let mut dropped: Option<(usize, usize)> = None;
        let selected = self.selected;
        let hints: Vec<String> = self.items.iter().map(|x| self.out_base(x)).collect();
        let lokasi_hint = self.s.lokasi.clone();
        let hashtag_hint = self.s.hashtag.clone();

        egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
            let n_items = self.items.len();
            for i in 0..n_items {
                let it = &mut self.items[i];
                let is_sel = selected == Some(it.id);
                let fill = if is_sel { ui.visuals().selection.bg_fill.gamma_multiply(0.28) } else { ui.visuals().faint_bg_color };
                let out = egui::Frame::new().fill(fill).corner_radius(9.0).inner_margin(8.0).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let id = ui.scope_id().with(("row", it.id));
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
                                let toggle = if it.open { "Tutup" } else { "Detail" };
                                let title = format!("{}. {}", i + 1, it.name);
                                ui.add(egui::Label::new(RichText::new(title).strong()).truncate());
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.small_button(toggle).on_hover_text("Pengaturan khusus foto ini").clicked() {
                                        it.open = !it.open;
                                    }
                                });
                            });
                            if let State::Failed(e) = &it.state {
                                ui.colored_label(Color32::from_rgb(220, 70, 70), format!("Gagal dibaca: {e}"));
                            } else {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 3.0;
                                    if ui.small_button("−").on_hover_text("Mundur sehari").clicked() {
                                        it.date = it.date.add_days(-1);
                                        it.date_manual = true;
                                        it.date_s = it.date.iso();
                                        action = Some((it.id, "date"));
                                    }
                                    if date_edit(ui, &mut it.date, &mut it.date_s) {
                                        it.date_manual = true;
                                        action = Some((it.id, "date"));
                                    }
                                    if ui.small_button("+").on_hover_text("Maju sehari").clicked() {
                                        it.date = it.date.add_days(1);
                                        it.date_manual = true;
                                        it.date_s = it.date.iso();
                                        action = Some((it.id, "date"));
                                    }
                                    ui.add_space(4.0);
                                    if time_edit(ui, &mut it.time, &mut it.time_s) {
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
                        let w = ui.available_width();
                        ui.label("Lokasi");
                        ui.add(egui::TextEdit::singleline(&mut it.o.lokasi).hint_text(if lokasi_hint.is_empty() { "Ikuti umum" } else { &lokasi_hint }).desired_width(w));
                        ui.label("Hashtag");
                        ui.add(egui::TextEdit::singleline(&mut it.o.hashtag).hint_text(if hashtag_hint.is_empty() { "Ikuti umum" } else { &hashtag_hint }).desired_width(w));
                        ui.horizontal(|ui| {
                            let cur = it.o.pos.map_or("Ikuti umum", |p| POS_NAME[p as usize]);
                            egui::ComboBox::from_id_salt(("pos", it.id)).selected_text(cur).show_ui(ui, |ui| {
                                ui.selectable_value(&mut it.o.pos, None, "Ikuti umum");
                                for (k, n) in POS_NAME.iter().enumerate() {
                                    ui.selectable_value(&mut it.o.pos, Some(k as u8), *n);
                                }
                            });
                            let mut custom = it.o.scale.is_some();
                            if ui.checkbox(&mut custom, "Ukuran khusus").changed() {
                                it.o.scale = custom.then_some(100.0);
                            }
                            if let Some(s) = &mut it.o.scale {
                                ui.add(egui::DragValue::new(s).range(30.0..=300.0).suffix("%"));
                            }
                        });
                        ui.horizontal(|ui| {
                            let cur = match it.o.shift { None => "Ikuti umum", Some(Shift::Custom) => "Kustom", Some(Shift::Day) => "Siang", Some(Shift::Night) => "Malam" };
                            ui.label("Shift");
                            egui::ComboBox::from_id_salt(("shift", it.id)).selected_text(cur).show_ui(ui, |ui| {
                                ui.selectable_value(&mut it.o.shift, None, "Ikuti umum");
                                ui.selectable_value(&mut it.o.shift, Some(Shift::Day), "Siang");
                                ui.selectable_value(&mut it.o.shift, Some(Shift::Night), "Malam");
                                ui.selectable_value(&mut it.o.shift, Some(Shift::Custom), "Kustom");
                            });
                        });
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut it.o.hide_logo, "Sembunyikan logo");
                            ui.checkbox(&mut it.o.hide_text, "Sembunyikan teks");
                        });
                        ui.label("Nama file output");
                        let hint = hints[i].clone();
                        ui.add(egui::TextEdit::singleline(&mut it.o.out_name).hint_text(hint).desired_width(w));
                        ui.horizontal(|ui| {
                            if ui.button("Acak jam").clicked() {
                                action = Some((it.id, "rand"));
                            }
                            if ui.small_button("Naik").clicked() {
                                action = Some((it.id, "up"));
                            }
                            if ui.small_button("Turun").clicked() {
                                action = Some((it.id, "down"));
                            }
                            if ui.small_button("Gandakan").clicked() {
                                action = Some((it.id, "dup"));
                            }
                            if ui.button("Kembalikan ke umum").clicked() {
                                it.o = ItemOpts::default();
                            }
                            if ui.button(RichText::new("Hapus").color(Color32::from_rgb(220, 70, 70))).clicked() {
                                action = Some((it.id, "del"));
                            }
                        });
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
                        if ui.button(RichText::new("Hapus").color(Color32::from_rgb(220, 70, 70))).clicked() {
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
                    ui.painter().hline(x, y, egui::Stroke::new(2.5, ui.visuals().selection.bg_fill));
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
fn date_edit(ui: &mut egui::Ui, d: &mut Date, buf: &mut String) -> bool {
    let valid = Date::parse(buf).is_some();
    let mut te = egui::TextEdit::singleline(buf).desired_width(92.0).hint_text("YYYY-MM-DD");
    if !valid {
        te = te.text_color(Color32::from_rgb(220, 70, 70));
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

fn time_edit(ui: &mut egui::Ui, t: &mut Secs, buf: &mut String) -> bool {
    let valid = parse_time(buf).is_some();
    let mut te = egui::TextEdit::singleline(buf).desired_width(78.0).hint_text("HH:MM:SS");
    if !valid {
        te = te.text_color(Color32::from_rgb(220, 70, 70));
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

fn pct_slider(ui: &mut egui::Ui, label: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>) {
    ui.add(egui::Slider::new(v, range).suffix("%").integer().text(label));
}

/// Pemilih posisi 9 titik.
fn pos_picker(ui: &mut egui::Ui, v: &mut u8, id: &str) {
    ui.push_id(id, |ui| {
        let sz = 22.0;
        let (rect, _) = ui.allocate_exact_size(Vec2::new(sz * 3.0 + 12.0, sz * 3.0 + 12.0), Sense::hover());
        for k in 0..9u8 {
            let (r, c) = ((k / 3) as f32, (k % 3) as f32);
            let cell = egui::Rect::from_min_size(rect.min + egui::vec2(c * (sz + 6.0), r * (sz + 6.0)), Vec2::splat(sz));
            let resp = ui.interact(cell, ui.scope_id().with(k), Sense::click()).on_hover_text(POS_NAME[k as usize]);
            if resp.clicked() {
                *v = k;
            }
            let vis = ui.visuals();
            let on = *v == k;
            let fill = if on { vis.selection.bg_fill } else if resp.hovered() { vis.widgets.hovered.bg_fill } else { vis.widgets.inactive.bg_fill };
            ui.painter().rect_filled(cell, 6.0, fill);
            ui.painter().circle_filled(cell.center(), 3.5, if on { Color32::WHITE } else { vis.weak_text_color() });
        }
    });
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.drain(&ctx);
        self.handle_input(&ctx);

        egui::Panel::top("toolbar").show(ui, |ui| self.toolbar(ui));
        egui::Panel::bottom("statusbar").show(ui, |ui| self.statusbar(ui));
        egui::Panel::left("settings").default_size(310.0).size_range(260.0..=460.0).show(ui, |ui| self.settings_panel(ui));
        egui::Panel::right("list").default_size(380.0).size_range(320.0..=560.0).show(ui, |ui| self.list_panel(ui));
        egui::CentralPanel::default().show(ui, |ui| self.preview_panel(ui));
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, STORAGE_KEY, &self.s);
    }
}
