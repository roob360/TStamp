//! Penggambaran stempel (teks, kotak latar, logo) di atas foto. Semua ukuran relatif terhadap lebar foto,
//! jadi hasil pada gambar pratinjau yang diperkecil sama dengan hasil pada foto asli.
use ab_glyph::{point, Font, FontRef, PxScale, ScaleFont};
use image::{imageops, DynamicImage, ImageDecoder, ImageReader, Rgba, RgbaImage};
use std::io::Cursor;
use std::sync::{Arc, OnceLock};

static REGULAR: &[u8] = include_bytes!("../assets/Roboto-Regular.ttf");
static BOLD: &[u8] = include_bytes!("../assets/Roboto-Bold.ttf");

fn fonts() -> &'static (FontRef<'static>, FontRef<'static>) {
    static F: OnceLock<(FontRef<'static>, FontRef<'static>)> = OnceLock::new();
    F.get_or_init(|| {
        (
            FontRef::try_from_slice(REGULAR).expect("font regular"),
            FontRef::try_from_slice(BOLD).expect("font bold"),
        )
    })
}

pub fn regular_font_bytes() -> &'static [u8] {
    REGULAR
}
pub fn bold_font_bytes() -> &'static [u8] {
    BOLD
}

// Ukuran dan jarak baris, rasio terhadap lebar foto (hasil ukur foto contoh).
// size = ukuran font, gap = jarak baseline baris ini ke baseline baris di bawahnya.
const SPEC: [(f32, f32); 4] = [(0.0300, 0.0358), (0.0280, 0.0273), (0.0265, 0.0273), (0.0265, 0.0)];
const M_BOTTOM: f32 = 0.0418; // baseline baris terbawah ke tepi bawah
const M_TOP: f32 = 0.039; // tepi atas ke atas huruf baris pertama (dan logo)
const M_SIDE: f32 = 0.034; // tepi kiri atau kanan
const CAP_HEIGHT: f32 = 0.711;

/// Posisi 9 titik: indeks 0..8 baris demi baris (kiri atas ... kanan bawah).
pub type Pos = u8;

#[derive(Clone, PartialEq, Debug)]
pub struct TextOpts {
    /// Tanggal+jam, lokasi, hashtag, tambahan. Kosong dilewati.
    pub lines: [String; 4],
    pub pos: Pos,
    pub scale: f32,
    pub margin: f32,
    pub bold: bool,
    pub color: [u8; 3],
    pub opacity: f32,
    pub shadow: f32,
    pub box_on: bool,
    pub box_color: [u8; 3],
    pub box_opacity: f32,
}

#[derive(Clone)]
pub struct LogoOpts {
    pub img: Arc<RgbaImage>,
    pub pos: Pos,
    pub scale: f32,
    pub opacity: f32,
}

impl PartialEq for LogoOpts {
    fn eq(&self, o: &Self) -> bool {
        Arc::ptr_eq(&self.img, &o.img) && self.pos == o.pos && self.scale == o.scale && self.opacity == o.opacity
    }
}

#[derive(Clone, PartialEq)]
pub struct Stamp {
    pub text: TextOpts,
    pub logo: Option<LogoOpts>,
}

// ---------- Baca gambar ----------

/// Baca gambar, terapkan orientasi EXIF, dan ratakan transparansi ke latar putih.
pub fn decode(bytes: &[u8]) -> Result<RgbaImage, String> {
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    let mut dec = reader.into_decoder().map_err(|e| e.to_string())?;
    let orient = dec.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(dec).map_err(|e| e.to_string())?;
    img.apply_orientation(orient);
    let mut rgba = img.into_rgba8();
    flatten_white(&mut rgba);
    Ok(rgba)
}

fn flatten_white(img: &mut RgbaImage) {
    for p in img.pixels_mut() {
        let a = u32::from(p[3]);
        if a != 255 {
            for c in 0..3 {
                p[c] = ((u32::from(p[c]) * a + 255 * (255 - a)) / 255) as u8;
            }
            p[3] = 255;
        }
    }
}

/// Perkecil bila sisi terpanjang melebihi `max`.
pub fn fit_within(img: &RgbaImage, max: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    if w.max(h) <= max {
        return img.clone();
    }
    let s = max as f32 / w.max(h) as f32;
    imageops::resize(img, ((w as f32 * s).round() as u32).max(1), ((h as f32 * s).round() as u32).max(1), imageops::FilterType::Triangle)
}

/// Logo: pertahankan transparansi, batasi ukuran supaya ringan disimpan dan digambar ulang.
pub fn decode_logo(bytes: &[u8]) -> Result<RgbaImage, String> {
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    let img = reader.decode().map_err(|e| e.to_string())?.into_rgba8();
    Ok(fit_within(&img, 600))
}

pub fn encode_png(img: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    img.write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(out)
}

pub fn encode_jpeg(img: &RgbaImage, quality: u8) -> Result<Vec<u8>, String> {
    let rgb = DynamicImage::ImageRgba8(img.clone()).into_rgb8();
    let mut out = Vec::new();
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality.clamp(1, 100));
    rgb.write_with_encoder(enc).map_err(|e| e.to_string())?;
    Ok(out)
}

// ---------- Penggambaran ----------

fn blend(p: &mut Rgba<u8>, rgb: [u8; 3], a: f32) {
    if a <= 0.0 {
        return;
    }
    let a = a.min(1.0);
    for c in 0..3 {
        p[c] = (f32::from(p[c]) * (1.0 - a) + f32::from(rgb[c]) * a).round() as u8;
    }
}

fn text_width(font: &impl Font, fs: f32, s: &str) -> f32 {
    let sc = font.pt_to_px_scale(fs).unwrap_or(PxScale::from(fs));
    let sf = font.as_scaled(sc);
    let mut w = 0.0;
    let mut prev = None;
    for ch in s.chars() {
        let id = sf.glyph_id(ch);
        if let Some(p) = prev {
            w += sf.kern(p, id);
        }
        w += sf.h_advance(id);
        prev = Some(id);
    }
    w
}

/// Region kerja untuk teks: tutupan huruf (0..1) per piksel.
struct Cover {
    x0: i32,
    y0: i32,
    w: usize,
    h: usize,
    v: Vec<f32>,
}

fn box_blur_pass(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize, horizontal: bool) {
    let (len, lines, stride_in, stride_line) = if horizontal { (w, h, 1, w) } else { (h, w, w, 1) };
    let norm = 1.0 / (2 * r + 1) as f32;
    for l in 0..lines {
        let base = l * stride_line;
        let at = |i: isize| -> f32 {
            if i < 0 || i >= len as isize { 0.0 } else { src[base + i as usize * stride_in] }
        };
        let mut sum = 0.0;
        for i in -(r as isize)..=(r as isize) {
            sum += at(i);
        }
        for i in 0..len {
            dst[base + i * stride_in] = sum * norm;
            sum += at(i as isize + r as isize + 1) - at(i as isize - r as isize);
        }
    }
}

/// Aproksimasi gaussian dengan tiga kali box blur.
fn gaussian(v: &mut Vec<f32>, w: usize, h: usize, sigma: f32) {
    if sigma < 0.3 {
        return;
    }
    let r = (((12.0 * sigma * sigma / 3.0 + 1.0).sqrt() - 1.0) / 2.0).round().max(1.0) as usize;
    let mut tmp = vec![0.0; v.len()];
    for _ in 0..3 {
        box_blur_pass(v, &mut tmp, w, h, r, true);
        box_blur_pass(&tmp, v, w, h, r, false);
    }
}

/// Gambar semua stempel pada salinan foto.
pub fn render(base: &RgbaImage, st: &Stamp) -> RgbaImage {
    let mut out = base.clone();
    let (w, h) = out.dimensions();
    let wf = w as f32;
    let hf = h as f32;

    if let Some(l) = &st.logo {
        draw_logo(&mut out, l);
    }

    let o = &st.text;
    let present: Vec<usize> = (0..4).filter(|&i| !o.lines[i].is_empty()).collect();
    if present.is_empty() {
        return out;
    }

    let (reg, bold) = fonts();
    let font = if o.bold { bold } else { reg };
    let size_of = |i: usize| wf * SPEC[i].0 * o.scale;
    let mut rel = vec![0.0f32];
    for k in 1..present.len() {
        rel.push(rel[k - 1] + wf * SPEC[present[k - 1]].1 * o.scale);
    }
    let last = *rel.last().unwrap();
    let cap0 = CAP_HEIGHT * size_of(present[0]);
    let (v, hz) = ((o.pos / 3) as usize, (o.pos % 3) as usize);
    let shift = match v {
        0 => wf * M_TOP * o.margin + cap0,
        1 => (hf - (cap0 + last)) / 2.0 + cap0,
        _ => hf - wf * M_BOTTOM * o.margin - last,
    };
    let m_side = wf * M_SIDE * o.margin;
    let x = match hz {
        0 => m_side,
        2 => wf - m_side,
        _ => wf / 2.0,
    };

    let widths: Vec<f32> = present.iter().map(|&i| text_width(font, size_of(i), &o.lines[i])).collect();
    let max_w = widths.iter().cloned().fold(0.0, f32::max);
    let max_fs = present.iter().map(|&i| size_of(i)).fold(0.0, f32::max);
    let left_of = |tw: f32| match hz {
        0 => x,
        2 => x - tw,
        _ => x - tw / 2.0,
    };

    if o.box_on {
        let pad_x = max_fs * 0.7;
        let pad_y = max_fs * 0.45;
        let bw = max_w + pad_x * 2.0;
        let bx = left_of(max_w) - pad_x;
        let by = shift - cap0 - pad_y;
        let bh = cap0 + last + size_of(*present.last().unwrap()) * 0.25 + pad_y * 2.0;
        fill_round_rect(&mut out, bx, by, bw, bh, max_fs * 0.5, o.box_color, o.box_opacity);
    }

    // Tutupan huruf dalam satu region di sekitar teks (cukup besar untuk bayangan).
    let sigma = max_fs * 0.125;
    let pad = (sigma * 3.0 + max_fs * 0.2).ceil() as i32 + 2;
    let rx0 = ((left_of(max_w)).floor() as i32 - pad).max(0);
    let rx1 = ((left_of(max_w) + max_w).ceil() as i32 + pad).min(w as i32);
    let ry0 = ((shift - cap0 * 1.4).floor() as i32 - pad).max(0);
    let ry1 = ((shift + last + max_fs * 0.4).ceil() as i32 + pad).min(h as i32);
    if rx1 <= rx0 || ry1 <= ry0 {
        return out;
    }
    let mut cov = Cover { x0: rx0, y0: ry0, w: (rx1 - rx0) as usize, h: (ry1 - ry0) as usize, v: vec![0.0; (rx1 - rx0) as usize * (ry1 - ry0) as usize] };

    for (k, &i) in present.iter().enumerate() {
        let fs = size_of(i);
        let sc = font.pt_to_px_scale(fs).unwrap_or(PxScale::from(fs));
        let sf = font.as_scaled(sc);
        let mut pen = left_of(widths[k]);
        let base_y = shift + rel[k];
        let mut prev = None;
        for ch in o.lines[i].chars() {
            let id = sf.glyph_id(ch);
            if let Some(p) = prev {
                pen += sf.kern(p, id);
            }
            let g = id.with_scale_and_position(sc, point(pen, base_y));
            pen += sf.h_advance(id);
            prev = Some(id);
            if let Some(og) = font.outline_glyph(g) {
                let b = og.px_bounds();
                og.draw(|gx, gy, c| {
                    let px = b.min.x as i32 + gx as i32 - cov.x0;
                    let py = b.min.y as i32 + gy as i32 - cov.y0;
                    if px >= 0 && py >= 0 && (px as usize) < cov.w && (py as usize) < cov.h {
                        let idx = py as usize * cov.w + px as usize;
                        cov.v[idx] = (cov.v[idx] + c).min(1.0);
                    }
                });
            }
        }
    }

    if o.shadow > 0.0 {
        let dy = (max_fs * 0.03).round() as isize;
        let mut sh = vec![0.0f32; cov.v.len()];
        for y in 0..cov.h {
            let ty = y as isize + dy;
            if ty < 0 || ty >= cov.h as isize {
                continue;
            }
            sh[ty as usize * cov.w..(ty as usize + 1) * cov.w].copy_from_slice(&cov.v[y * cov.w..(y + 1) * cov.w]);
        }
        gaussian(&mut sh, cov.w, cov.h, sigma);
        for y in 0..cov.h {
            for x in 0..cov.w {
                let a = sh[y * cov.w + x] * o.shadow * o.opacity;
                blend(out.get_pixel_mut((cov.x0 as usize + x) as u32, (cov.y0 as usize + y) as u32), [0, 0, 0], a);
            }
        }
    }
    for y in 0..cov.h {
        for x in 0..cov.w {
            let c = cov.v[y * cov.w + x];
            if c > 0.0 {
                blend(out.get_pixel_mut((cov.x0 as usize + x) as u32, (cov.y0 as usize + y) as u32), o.color, c * o.opacity);
            }
        }
    }
    out
}

fn draw_logo(out: &mut RgbaImage, l: &LogoOpts) {
    let (w, h) = out.dimensions();
    let (iw, ih) = l.img.dimensions();
    if iw == 0 || ih == 0 {
        return;
    }
    let lw = (w as f32 * 0.18 * l.scale).max(1.0);
    let lh = (lw * ih as f32 / iw as f32).max(1.0);
    let scaled = imageops::resize(&*l.img, lw.round().max(1.0) as u32, lh.round().max(1.0) as u32, imageops::FilterType::Lanczos3);
    let (v, hz) = ((l.pos / 3) as usize, (l.pos % 3) as usize);
    let (mx, my) = (w as f32 * M_SIDE, w as f32 * M_TOP);
    let x = match hz {
        0 => mx,
        1 => (w as f32 - lw) / 2.0,
        _ => w as f32 - lw - mx,
    };
    let y = match v {
        0 => my,
        1 => (h as f32 - lh) / 2.0,
        _ => h as f32 - lh - my,
    };
    let (x, y) = (x.round() as i64, y.round() as i64);
    for (sx, sy, p) in scaled.enumerate_pixels() {
        let (dx, dy) = (x + i64::from(sx), y + i64::from(sy));
        if dx < 0 || dy < 0 || dx >= i64::from(w) || dy >= i64::from(h) {
            continue;
        }
        let a = f32::from(p[3]) / 255.0 * l.opacity;
        blend(out.get_pixel_mut(dx as u32, dy as u32), [p[0], p[1], p[2]], a);
    }
}

#[allow(clippy::too_many_arguments)]
fn fill_round_rect(out: &mut RgbaImage, x: f32, y: f32, w: f32, h: f32, r: f32, rgb: [u8; 3], opacity: f32) {
    let (iw, ih) = out.dimensions();
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let (hx, hy) = (w / 2.0 - r, h / 2.0 - r);
    let x0 = (x.floor() as i32 - 1).max(0);
    let x1 = ((x + w).ceil() as i32 + 1).min(iw as i32);
    let y0 = (y.floor() as i32 - 1).max(0);
    let y1 = ((y + h).ceil() as i32 + 1).min(ih as i32);
    for py in y0..y1 {
        for px in x0..x1 {
            let qx = ((px as f32 + 0.5 - cx).abs() - hx).max(0.0);
            let qy = ((py as f32 + 0.5 - cy).abs() - hy).max(0.0);
            let d = (qx * qx + qy * qy).sqrt() - r;
            let c = (0.5 - d).clamp(0.0, 1.0);
            blend(out.get_pixel_mut(px as u32, py as u32), rgb, c * opacity);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(lines: [&str; 4], pos: Pos) -> Stamp {
        Stamp {
            text: TextOpts {
                lines: lines.map(String::from),
                pos,
                scale: 1.0,
                margin: 1.0,
                bold: false,
                color: [255, 255, 255],
                opacity: 1.0,
                shadow: 0.5,
                box_on: false,
                box_color: [0, 0, 0],
                box_opacity: 0.4,
            },
            logo: None,
        }
    }

    #[test]
    fn text_lands_at_bottom_center() {
        let base = RgbaImage::from_pixel(1000, 750, Rgba([0, 0, 0, 255]));
        let out = render(&base, &opts(["16 Sep 2026 16.22.41", "", "", ""], 7));
        let mut min = (u32::MAX, u32::MAX);
        let mut max = (0, 0);
        for (x, y, p) in out.enumerate_pixels() {
            if p[0] > 200 {
                min = (min.0.min(x), min.1.min(y));
                max = (max.0.max(x), max.1.max(y));
            }
        }
        assert!(max.0 > 0, "tidak ada teks tergambar");
        assert!(min.1 > 650 && max.1 < 750, "teks di bawah: {min:?} {max:?}");
        let cx = (min.0 + max.0) / 2;
        assert!((cx as i32 - 500).abs() < 15, "teks di tengah: {cx}");
    }

    #[test]
    fn empty_lines_leave_image_untouched() {
        let base = RgbaImage::from_pixel(200, 100, Rgba([10, 20, 30, 255]));
        assert_eq!(render(&base, &opts(["", "", "", ""], 7)), base);
    }

    #[test]
    fn jpeg_roundtrip() {
        let base = RgbaImage::from_pixel(64, 48, Rgba([200, 100, 50, 255]));
        let bytes = encode_jpeg(&base, 90).unwrap();
        assert_eq!(decode(&bytes).unwrap().dimensions(), (64, 48));
    }

    #[test]
    fn box_and_logo_draw() {
        let base = RgbaImage::from_pixel(800, 600, Rgba([255, 255, 255, 255]));
        let mut s = opts(["a", "b", "", ""], 0);
        s.text.box_on = true;
        s.logo = Some(LogoOpts { img: Arc::new(RgbaImage::from_pixel(20, 10, Rgba([255, 0, 0, 255]))), pos: 8, scale: 1.0, opacity: 1.0 });
        let out = render(&base, &s);
        assert!(out.pixels().any(|p| p[0] == 255 && p[1] == 0), "logo tergambar");
        assert!(out.pixels().any(|p| p[0] < 200 && p[0] == p[1]), "kotak tergambar");
    }
}
