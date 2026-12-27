//! Tema dan komponen bersama: warna, kartu, tombol, saklar, segmented, ikon.
//! Semua layar memakai komponen di sini supaya ukuran dan geraknya sama.
use egui::{Color32, CornerRadius, FontFamily, FontId, Rect, Response, RichText, Sense, Stroke, Ui, Vec2, pos2, vec2};
use std::sync::Arc;

pub const TINGGI: f32 = 34.0;

pub struct Warna {
    pub dasar: Color32,
    pub kartu: Color32,
    pub isi: Color32,
    pub sorot: Color32,
    pub tekan: Color32,
    pub garis: Color32,
    pub teks: Color32,
    pub teks2: Color32,
    pub aksen: Color32,
    pub di_aksen: Color32,
    pub bahaya: Color32,
}

const fn c(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

const TERANG: Warna = Warna {
    dasar: c(0xF2F2F7),
    kartu: c(0xFFFFFF),
    isi: c(0xEDEDF2),
    sorot: c(0xE2E2E8),
    tekan: c(0xD5D5DC),
    garis: c(0xDCDCE1),
    teks: c(0x1C1C1E),
    teks2: c(0x66666B),
    aksen: c(0x2563EB),
    di_aksen: c(0xFFFFFF),
    bahaya: c(0xC4161A),
};

const GELAP: Warna = Warna {
    dasar: c(0x0E0E10),
    kartu: c(0x1C1C1E),
    isi: c(0x2C2C2E),
    sorot: c(0x3A3A3C),
    tekan: c(0x48484A),
    garis: c(0x38383A),
    teks: c(0xF5F5F7),
    teks2: c(0xA1A1A8),
    aksen: c(0x4D84F5),
    di_aksen: c(0x12131A),
    bahaya: c(0xFF6369),
};

pub fn warna(ui: &Ui) -> &'static Warna {
    if ui.visuals().dark_mode { &GELAP } else { &TERANG }
}

fn tebal(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("tebal".into()))
}

pub fn judul(s: impl Into<String>, size: f32) -> RichText {
    RichText::new(s).font(tebal(size))
}

fn visuals(base: egui::Visuals, w: &Warna) -> egui::Visuals {
    let mut v = base;
    let r = CornerRadius::same(8);
    v.override_text_color = Some(w.teks);
    v.weak_text_color = Some(w.teks2);
    v.panel_fill = w.dasar;
    v.window_fill = w.kartu;
    v.window_stroke = Stroke::new(1.0, w.garis);
    v.window_corner_radius = CornerRadius::same(14);
    v.menu_corner_radius = CornerRadius::same(12);
    let bayang = egui::Shadow { offset: [0, 6], blur: 20, spread: 0, color: Color32::from_black_alpha(32) };
    v.window_shadow = bayang;
    v.popup_shadow = bayang;
    v.extreme_bg_color = w.isi;
    v.text_edit_bg_color = Some(w.isi);
    v.faint_bg_color = w.isi;
    v.selection.bg_fill = w.aksen.gamma_multiply(0.28);
    v.selection.stroke = Stroke::new(1.5, w.aksen);
    v.text_cursor.stroke = Stroke::new(2.0, w.aksen);
    v.hyperlink_color = w.aksen;
    v.error_fg_color = w.bahaya;
    v.slider_trailing_fill = true;
    for x in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        x.corner_radius = r;
        x.bg_stroke = Stroke::NONE;
        x.fg_stroke = Stroke::new(1.5, w.teks);
        x.expansion = 0.0;
    }
    v.widgets.inactive.weak_bg_fill = w.isi;
    v.widgets.inactive.bg_fill = w.tekan;
    v.widgets.hovered.weak_bg_fill = w.sorot;
    v.widgets.hovered.bg_fill = w.tekan;
    v.widgets.active.weak_bg_fill = w.tekan;
    v.widgets.active.bg_fill = w.tekan;
    v.widgets.open.weak_bg_fill = w.sorot;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, w.garis);
    v
}

pub fn pasang(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    f.font_data.insert("inter".into(), Arc::new(egui::FontData::from_static(include_bytes!("../assets/Inter-Regular.ttf"))));
    f.font_data.insert("inter-tebal".into(), Arc::new(egui::FontData::from_static(include_bytes!("../assets/Inter-SemiBold.ttf"))));
    let prop = f.families.entry(FontFamily::Proportional).or_default();
    prop.insert(0, "inter".into());
    let mut b = prop.clone();
    b.insert(0, "inter-tebal".into());
    f.families.insert(FontFamily::Name("tebal".into()), b);
    ctx.set_fonts(f);
    ctx.set_visuals_of(egui::Theme::Light, visuals(egui::Visuals::light(), &TERANG));
    ctx.set_visuals_of(egui::Theme::Dark, visuals(egui::Visuals::dark(), &GELAP));
    ctx.all_styles_mut(|st| {
        use egui::TextStyle::{Body, Button, Heading, Small};
        for (k, s) in [(Body, 13.0), (Button, 13.0), (Small, 12.0)] {
            st.text_styles.insert(k, FontId::proportional(s));
        }
        st.text_styles.insert(Heading, tebal(17.0));
        st.spacing.item_spacing = vec2(8.0, 8.0);
        st.spacing.button_padding = vec2(10.0, 6.0);
        st.spacing.interact_size.y = 30.0;
        st.spacing.icon_width = 18.0;
        st.spacing.icon_width_inner = 11.0;
        st.spacing.scroll = egui::style::ScrollStyle::floating();
        st.spacing.menu_margin = egui::Margin::same(6);
        st.interaction.tooltip_delay = 0.5;
        st.animation_time = 0.16;
    });
}

// ---------- Ikon ----------

/// Satu keluarga ikon garis 1,6 px di kotak 16 px.
#[derive(Clone, Copy, PartialEq)]
pub enum Ikon {
    Tambah,
    Salin,
    Simpan,
    SimpanSemua,
    Unduh,
    Hapus,
    Menu,
    Pasang,
    Foto,
    Daftar,
    Atur,
}

fn gambar_ikon(p: &egui::Painter, tengah: egui::Pos2, k: Ikon, warna: Color32) {
    let s = Stroke::new(1.6, warna);
    let at = |x: f32, y: f32| pos2(tengah.x - 8.0 + x, tengah.y - 8.0 + y);
    let garis = |v: &[(f32, f32)]| {
        p.add(egui::Shape::line(v.iter().map(|&(x, y)| at(x, y)).collect(), s));
    };
    let kotak = |x0: f32, y0: f32, x1: f32, y1: f32| {
        p.rect_stroke(Rect::from_min_max(at(x0, y0), at(x1, y1)), 2.5, s, egui::StrokeKind::Middle);
    };
    match k {
        // Bingkai foto dengan tanda tambah.
        Ikon::Tambah => {
            kotak(1.5, 1.5, 14.5, 14.5);
            garis(&[(8.0, 4.8), (8.0, 11.2)]);
            garis(&[(4.8, 8.0), (11.2, 8.0)]);
        }
        Ikon::Salin => {
            kotak(5.0, 5.0, 14.5, 14.5);
            garis(&[(11.0, 1.8), (3.6, 1.8), (1.8, 3.6), (1.8, 11.0)]);
        }
        Ikon::Simpan | Ikon::Unduh => {
            garis(&[(8.0, 1.5), (8.0, 10.0)]);
            garis(&[(4.5, 6.8), (8.0, 10.2), (11.5, 6.8)]);
            garis(&[(1.8, 10.5), (1.8, 14.2), (14.2, 14.2), (14.2, 10.5)]);
        }
        Ikon::SimpanSemua => {
            garis(&[(8.0, 1.0), (8.0, 7.6)]);
            garis(&[(5.0, 5.0), (8.0, 8.0), (11.0, 5.0)]);
            garis(&[(1.8, 8.0), (1.8, 11.2), (14.2, 11.2), (14.2, 8.0)]);
            garis(&[(3.6, 14.6), (12.4, 14.6)]);
        }
        Ikon::Hapus => {
            garis(&[(2.0, 4.0), (14.0, 4.0)]);
            garis(&[(5.6, 3.6), (5.6, 1.6), (10.4, 1.6), (10.4, 3.6)]);
            garis(&[(3.6, 4.4), (4.4, 14.4), (11.6, 14.4), (12.4, 4.4)]);
        }
        Ikon::Pasang => {
            kotak(3.5, 1.0, 12.5, 15.0);
            garis(&[(8.0, 4.0), (8.0, 9.6)]);
            garis(&[(5.8, 7.6), (8.0, 9.8), (10.2, 7.6)]);
        }
        Ikon::Foto => {
            kotak(1.0, 2.0, 15.0, 14.0);
            garis(&[(2.0, 12.0), (6.0, 7.6), (9.0, 10.8), (11.0, 9.0), (14.0, 12.0)]);
            p.circle_filled(at(11.4, 5.4), 1.3, warna);
        }
        Ikon::Daftar => {
            for y in [3.0, 8.0, 13.0] {
                kotak(1.2, y - 1.2, 3.6, y + 1.2);
                garis(&[(6.6, y), (15.0, y)]);
            }
        }
        Ikon::Atur => {
            for (y, x) in [(3.0, 11.0), (8.0, 5.0), (13.0, 9.0)] {
                garis(&[(1.0, y), (x - 2.0, y)]);
                garis(&[(x + 2.0, y), (15.0, y)]);
                p.circle_stroke(at(x, y), 2.0, s);
            }
        }
        Ikon::Menu => {
            for x in [3.0, 8.0, 13.0] {
                p.circle_filled(at(x, 8.0), 1.5, warna);
            }
        }
    }
}

/// Panah lipatan: 0 = kanan (tertutup), 1 = bawah (terbuka).
fn panah(p: &egui::Painter, tengah: egui::Pos2, buka: f32, warna: Color32) {
    let rot = egui::emath::Rot2::from_angle(buka * std::f32::consts::FRAC_PI_2);
    let pts = [vec2(-2.0, -4.0), vec2(2.0, 0.0), vec2(-2.0, 4.0)].map(|v| tengah + rot * v);
    p.add(egui::Shape::line(pts.to_vec(), Stroke::new(1.6, warna)));
}

// ---------- Tombol ----------

#[derive(Clone, Copy, PartialEq)]
pub enum Gaya {
    Utama,
    Biasa,
    Bahaya,
}

fn campur(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t)
}

/// Satu-satunya tombol aksi. `lebar` 0 berarti mengikuti isi; label kosong berarti tombol ikon.
pub fn tombol(ui: &mut Ui, ikon: Option<Ikon>, label: &str, gaya: Gaya, lebar: f32, nyala: bool) -> Response {
    let w = warna(ui);
    ui.add_enabled_ui(nyala, |ui| {
        let ruang_ikon = if ikon.is_some() { 16.0 + if label.is_empty() { 0.0 } else { 7.0 } } else { 0.0 };
        let maks = if lebar > 0.0 { lebar - 16.0 - ruang_ikon } else { f32::INFINITY };
        let font = if gaya == Gaya::Utama { tebal(13.0) } else { FontId::proportional(13.0) };
        let g = egui::WidgetText::from(RichText::new(label).font(font.clone())).into_galley(ui, Some(egui::TextWrapMode::Truncate), maks, font);
        let isi = g.size().x + ruang_ikon;
        let lebar = if lebar > 0.0 { lebar } else if label.is_empty() { TINGGI } else { isi + 28.0 };
        let (r, resp) = ui.allocate_exact_size(vec2(lebar, TINGGI), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, nyala, label));
        let sorot = ui.ctx().animate_bool(resp.id.with("sorot"), resp.hovered());
        let tekan = ui.ctx().animate_bool_with_time(resp.id.with("tekan"), resp.is_pointer_button_down_on(), 0.08);
        let (latar, teks) = match gaya {
            Gaya::Utama => (campur(w.aksen, w.teks, 0.12 * sorot + 0.12 * tekan), w.di_aksen),
            Gaya::Biasa => (campur(campur(w.isi, w.sorot, sorot), w.tekan, tekan), w.teks),
            Gaya::Bahaya => (campur(w.isi, w.bahaya, 0.10 * sorot + 0.10 * tekan), w.bahaya),
        };
        // Mengecil sedikit saat ditekan.
        ui.painter().rect_filled(r.shrink(tekan), 9.0, latar);
        if resp.has_focus() {
            ui.painter().rect_stroke(r, 9.0, Stroke::new(2.0, w.aksen), egui::StrokeKind::Outside);
        }
        let mut x = r.center().x - isi / 2.0;
        if let Some(k) = ikon {
            gambar_ikon(ui.painter(), pos2(x + 8.0, r.center().y), k, teks);
            x += ruang_ikon;
        }
        ui.painter().galley_with_override_text_color(pos2(x, r.center().y - g.size().y / 2.0), g, teks);
        resp
    })
    .inner
}

/// Tombol biasa selebar kartu.
pub fn tombol_penuh(ui: &mut Ui, label: &str) -> Response {
    let w = ui.available_width();
    tombol(ui, None, label, Gaya::Biasa, w, true)
}

/// Lebar satu kolom bila baris dibagi rata.
pub fn bagi(ui: &Ui, n: usize) -> f32 {
    ((ui.available_width() - ui.spacing().item_spacing.x * (n as f32 - 1.0)) / n as f32).floor()
}

// ---------- Kontrol ----------

/// Dock bawah untuk layar sempit: kapsul mengambang, tab aktif berlatar abu.
pub fn dock(ui: &mut Ui, v: &mut u8, tab: &[(Ikon, &str)]) {
    let w = warna(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::hover());
    let r = Rect::from_center_size(r.center(), vec2(r.width().min(420.0), r.height()));
    ui.painter().rect(r, 27.0, w.kartu, Stroke::new(1.0, w.garis), egui::StrokeKind::Inside);
    let lebar = (r.width() - 12.0) / tab.len() as f32;
    let sel = |i: f32| Rect::from_min_size(pos2(r.left() + 6.0 + i * lebar, r.top() + 6.0), vec2(lebar, r.height() - 12.0));
    let geser = ui.ctx().animate_value_with_time(resp.id.with("geser"), f32::from(*v), 0.2);
    ui.painter().rect_filled(sel(geser), 21.0, w.isi);
    for (i, (ikon, label)) in tab.iter().enumerate() {
        let kotak = sel(i as f32);
        let x = ui.interact(kotak, resp.id.with(i), Sense::click());
        if x.clicked() {
            *v = i as u8;
        }
        let aktif = *v == i as u8;
        x.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, aktif, label));
        let warna_isi = if aktif { w.teks } else { w.teks2 };
        gambar_ikon(ui.painter(), kotak.center() - vec2(0.0, 7.0), *ikon, warna_isi);
        ui.painter().text(kotak.center() + vec2(0.0, 11.0), egui::Align2::CENTER_CENTER, label, if aktif { tebal(11.0) } else { FontId::proportional(11.0) }, warna_isi);
    }
}

/// Baris saklar untuk pilihan ya/tidak: label di kiri, saklar di kanan.
pub fn saklar(ui: &mut Ui, label: &str, v: &mut bool) -> Response {
    let w = warna(ui);
    let (r, mut resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    if resp.clicked() {
        *v = !*v;
        resp.mark_changed();
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, ui.is_enabled(), *v, label));
    let t = ui.ctx().animate_bool(resp.id.with("saklar"), *v);
    let font = FontId::proportional(13.0);
    let g = egui::WidgetText::from(label).into_galley(ui, Some(egui::TextWrapMode::Truncate), r.width() - 48.0, font);
    ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, w.teks);
    let s = Rect::from_center_size(pos2(r.right() - 19.0, r.center().y), vec2(36.0, 22.0));
    ui.painter().rect_filled(s, 11.0, campur(w.tekan, w.aksen, t));
    ui.painter().circle_filled(pos2(egui::lerp(s.left() + 11.0..=s.right() - 11.0, t), s.center().y), 9.0, Color32::WHITE);
    if resp.has_focus() {
        ui.painter().rect_stroke(s, 11.0, Stroke::new(2.0, w.aksen), egui::StrokeKind::Outside);
    }
    resp
}

/// Segmented selebar kartu untuk 2 sampai 4 mode.
pub fn segmen<T: PartialEq + Copy>(ui: &mut Ui, v: &mut T, opsi: &[(T, &str)]) -> bool {
    let w = warna(ui);
    let gelap = ui.visuals().dark_mode;
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), TINGGI), Sense::hover());
    ui.painter().rect_filled(r, 9.0, w.isi);
    let lebar = (r.width() - 6.0) / opsi.len() as f32;
    let sel = |i: f32| Rect::from_min_size(pos2(r.left() + 3.0 + i * lebar, r.top() + 3.0), vec2(lebar, r.height() - 6.0));
    let mut ubah = false;
    let klik: Vec<Response> = opsi
        .iter()
        .enumerate()
        .map(|(i, (nilai, label))| {
            let x = ui.interact(sel(i as f32), resp.id.with(i), Sense::click());
            if x.clicked() && *v != *nilai {
                *v = *nilai;
                ubah = true;
            }
            x.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, ui.is_enabled(), *v == *nilai, label));
            x
        })
        .collect();
    if let Some(i) = opsi.iter().position(|o| o.0 == *v) {
        let geser = ui.ctx().animate_value_with_time(resp.id.with("geser"), i as f32, 0.16);
        ui.painter().rect_filled(sel(geser), 7.0, if gelap { w.tekan } else { w.kartu });
    }
    for (i, (nilai, label)) in opsi.iter().enumerate() {
        let aktif = *v == *nilai;
        let font = if aktif { tebal(13.0) } else { FontId::proportional(13.0) };
        ui.painter().text(sel(i as f32).center(), egui::Align2::CENTER_CENTER, label, font, if aktif || klik[i].hovered() { w.teks } else { w.teks2 });
        if klik[i].has_focus() {
            ui.painter().rect_stroke(sel(i as f32), 7.0, Stroke::new(2.0, w.aksen), egui::StrokeKind::Inside);
        }
    }
    ubah
}

/// Label kiri, penggeser di tengah, nilai di kanan; semua penggeser berawal di garis yang sama.
pub fn penggeser(ui: &mut Ui, label: &str, v: &mut f32, rentang: std::ops::RangeInclusive<f32>) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(84.0, 28.0), Sense::hover());
        ui.painter().text(r.left_center(), egui::Align2::LEFT_CENTER, label, FontId::proportional(13.0), warna(ui).teks);
        ui.spacing_mut().slider_width = (ui.available_width() - 64.0).max(60.0);
        ui.spacing_mut().interact_size.x = 54.0;
        ui.spacing_mut().button_padding.x = 4.0;
        ui.add(egui::Slider::new(v, rentang).suffix("%").integer());
    });
}

pub fn label(ui: &mut Ui, s: &str) {
    ui.label(RichText::new(s).size(12.0).color(warna(ui).teks2));
}

/// Isian teks selebar kartu.
pub fn isian(ui: &mut Ui, v: &mut String, petunjuk: &str) -> Response {
    let w = ui.available_width();
    ui.add(baku(egui::TextEdit::singleline(v)).hint_text(petunjuk).desired_width(w))
}

/// Tinggi dan jarak dalam isian yang seragam.
pub fn baku(t: egui::TextEdit<'_>) -> egui::TextEdit<'_> {
    t.margin(egui::Margin::symmetric(8, 6)).align(egui::Align2::LEFT_CENTER).min_size(Vec2::new(0.0, 30.0))
}

// ---------- Kartu ----------

pub fn kartu(ui: &Ui) -> egui::Frame {
    egui::Frame::new().fill(warna(ui).kartu).corner_radius(14.0).inner_margin(14.0)
}

/// Kartu yang bisa dilipat; seluruh baris judul bisa diklik.
pub fn bagian(ui: &mut Ui, nama: &str, buka: bool, isi: impl FnOnce(&mut Ui)) {
    let w = warna(ui);
    kartu(ui).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let id = egui::Id::NULL.with(("bagian", nama));
        let mut st = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, buka);
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, nama));
        if resp.clicked() {
            st.toggle(ui);
        }
        ui.painter().text(r.left_center(), egui::Align2::LEFT_CENTER, nama, tebal(14.0), w.teks);
        let warna_panah = if resp.hovered() || resp.has_focus() { w.teks } else { w.teks2 };
        panah(ui.painter(), pos2(r.right() - 8.0, r.center().y), st.openness(ui.ctx()), warna_panah);
        st.show_body_unindented(ui, isi);
    });
    ui.add_space(4.0);
}

/// Tombol panah kecil untuk membuka rincian baris.
pub fn tombol_panah(ui: &mut Ui, buka: bool) -> Response {
    let w = warna(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Detail"));
    if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(r, 8.0, w.isi);
    }
    let t = ui.ctx().animate_bool(resp.id.with("buka"), buka);
    panah(ui.painter(), r.center(), t, w.teks2);
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kontras(a: Color32, b: Color32) -> f32 {
        let l = |c: Color32| {
            let v = egui::Rgba::from(c);
            0.2126 * v.r() + 0.7152 * v.g() + 0.0722 * v.b()
        };
        let (a, b) = (l(a), l(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn teks_terbaca() {
        for w in [&TERANG, &GELAP] {
            for (teks, latar) in [(w.teks, w.isi), (w.teks2, w.kartu), (w.teks2, w.dasar), (w.teks2, w.isi), (w.di_aksen, w.aksen), (w.bahaya, w.isi)] {
                assert!(kontras(teks, latar) >= 4.5, "{teks:?} di {latar:?}: {}", kontras(teks, latar));
            }
        }
    }
}
