//! Logika inti tanpa UI: tanggal, jam, format teks, jam acak, tanggal otomatis.
use serde::{Deserialize, Serialize};

pub const BULAN: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des"];
pub const BULAN_PANJANG: [&str; 12] = [
    "Januari", "Februari", "Maret", "April", "Mei", "Juni", "Juli", "Agustus", "September", "Oktober", "November", "Desember",
];
pub const HARI: [&str; 7] = ["Minggu", "Senin", "Selasa", "Rabu", "Kamis", "Jumat", "Sabtu"];

/// Tanggal kalender (proleptic Gregorian), tanpa zona waktu.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash, Serialize, Deserialize)]
pub struct Date {
    pub y: i32,
    pub m: u32,
    pub d: u32,
}

impl Date {
    pub fn new(y: i32, m: u32, d: u32) -> Option<Date> {
        if !(1..=9999).contains(&y) || !(1..=12).contains(&m) || d == 0 || d > days_in_month(y, m) {
            return None;
        }
        Some(Date { y, m, d })
    }

    /// Hari sejak 1970-01-01 (algoritma days_from_civil).
    pub fn days(self) -> i64 {
        let y = i64::from(self.y) - i64::from(self.m <= 2);
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let mp = (i64::from(self.m) + 9) % 12;
        let doy = (153 * mp + 2) / 5 + i64::from(self.d) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe - 719468
    }

    pub fn from_days(z: i64) -> Date {
        let z = z + 719468;
        let era = z.div_euclid(146097);
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let y = (yoe + era * 400) as i32 + i32::from(m <= 2);
        Date { y, m, d }
    }

    pub fn add_days(self, n: i64) -> Date {
        let t = Date::from_days(self.days() + n);
        // Batasi ke rentang 4 digit supaya format tetap rapi.
        if (1..=9999).contains(&t.y) { t } else { self }
    }

    /// 0 = Minggu.
    pub fn weekday(self) -> usize {
        (self.days() + 4).rem_euclid(7) as usize
    }

    pub fn iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.y, self.m, self.d)
    }

    /// Terima "2026-09-16", "2026/9/16", atau "16/09/2026".
    pub fn parse(s: &str) -> Option<Date> {
        let p: Vec<&str> = s.trim().split(['-', '/', '.']).collect();
        if p.len() != 3 {
            return None;
        }
        let n: Vec<i64> = p.iter().map(|x| x.trim().parse().ok()).collect::<Option<_>>()?;
        let (y, m, d) = if p[0].trim().len() >= 3 { (n[0], n[1], n[2]) } else { (n[2], n[1], n[0]) };
        Date::new(i32::try_from(y).ok()?, u32::try_from(m).ok()?, u32::try_from(d).ok()?)
    }
}

pub fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 29 } else { 28 }
        }
    }
}

/// Detik sejak tengah malam, 0..86400.
pub type Secs = u32;

/// Terima "HH:MM", "HH:MM:SS", atau dengan pemisah titik.
pub fn parse_time(s: &str) -> Option<Secs> {
    let p: Vec<&str> = s.trim().split([':', '.']).collect();
    if !(2..=3).contains(&p.len()) {
        return None;
    }
    let n: Vec<u32> = p.iter().map(|x| x.trim().parse().ok()).collect::<Option<_>>()?;
    let sec = n.get(2).copied().unwrap_or(0);
    if n[0] > 23 || n[1] > 59 || sec > 59 {
        return None;
    }
    Some(n[0] * 3600 + n[1] * 60 + sec)
}

pub fn fmt_hms(s: Secs) -> String {
    format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum DateFormat {
    Short,
    Slash,
    Long,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct DtFormat {
    pub show_date: bool,
    pub show_time: bool,
    pub date_format: DateFormat,
    pub dot_sep: bool,
    pub hour12: bool,
    pub seconds: bool,
}

impl Default for DtFormat {
    fn default() -> Self {
        DtFormat { show_date: true, show_time: true, date_format: DateFormat::Short, dot_sep: true, hour12: false, seconds: true }
    }
}

/// Bawaan menghasilkan "16 Sep 2026 16.22.41".
pub fn format_datetime(date: Date, time: Secs, f: &DtFormat) -> String {
    let mut parts: Vec<String> = Vec::new();
    if f.show_date {
        parts.push(match f.date_format {
            DateFormat::Slash => format!("{:02}/{:02}/{}", date.d, date.m, date.y),
            DateFormat::Long => format!("{}, {} {} {}", HARI[date.weekday()], date.d, BULAN_PANJANG[date.m as usize - 1], date.y),
            DateFormat::Short => format!("{:02} {} {}", date.d, BULAN[date.m as usize - 1], date.y),
        });
    }
    if f.show_time {
        let (mut hh, mm, ss) = (time / 3600, (time % 3600) / 60, time % 60);
        let mut suffix = "";
        if f.hour12 {
            suffix = if hh >= 12 { " PM" } else { " AM" };
            hh = if hh % 12 == 0 { 12 } else { hh % 12 };
        }
        let sep = if f.dot_sep { '.' } else { ':' };
        let sec = if f.seconds { format!("{sep}{ss:02}") } else { String::new() };
        parts.push(format!("{hh:02}{sep}{mm:02}{sec}{suffix}"));
    }
    parts.join(" ")
}

/// Pembangkit angka acak xorshift64*. Cukup untuk jam acak, bukan untuk keamanan.
pub struct Rng(u64);

impl Rng {
    pub fn new() -> Rng {
        Rng::seeded(crate::platform::now_ms() as u64)
    }
    pub fn seeded(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// Bilangkat bulat acak di [lo, hi] inklusif.
    pub fn range(&mut self, lo: u32, hi: u32) -> u32 {
        lo + (self.next_u64() % u64::from(hi - lo + 1)) as u32
    }
}

impl Default for Rng {
    fn default() -> Self {
        Rng::new()
    }
}

/// Detik "diperpanjang": nilai >= 86400 berarti lewat tengah malam (hari berikutnya).
pub type ExtSecs = u32;
pub const DAY: u32 = 86_400;

/// Rentang jam harian. Bila akhir <= awal, rentang melewati tengah malam (mis. shift malam 20:00-05:00).
pub fn span(a: Secs, b: Secs) -> (ExtSecs, ExtSecs) {
    if b <= a { (a, b + DAY) } else { (a, b) }
}

/// Jam acak dalam rentang (boleh melewati tengah malam), hasil dalam detik diperpanjang.
pub fn random_ext(rng: &mut Rng, a: Secs, b: Secs) -> ExtSecs {
    let (lo, hi) = span(a, b);
    rng.range(lo, hi)
}

/// n jam acak dalam rentang, diurutkan naik.
pub fn sorted_random_ext(rng: &mut Rng, n: usize, a: Secs, b: Secs) -> Vec<ExtSecs> {
    let mut v: Vec<ExtSecs> = (0..n).map(|_| random_ext(rng, a, b)).collect();
    v.sort_unstable();
    v
}

/// Pecah detik diperpanjang jadi (jam dalam hari, lewat tengah malam?).
pub fn split_ext(t: ExtSecs) -> (Secs, bool) {
    (t % DAY, t >= DAY)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum Shift {
    #[default]
    Custom,
    Day,
    Night,
}

pub fn is_weekend(d: Date) -> bool {
    matches!(d.weekday(), 0 | 6)
}

/// Hari kerja (atau semua hari) dari start sampai end, inklusif. Kosong bila end < start.
pub fn working_days(start: Date, end: Date, skip_weekend: bool) -> Vec<Date> {
    let n = end.days() - start.days();
    if n < 0 {
        return Vec::new();
    }
    (0..=n.min(3660)).map(|i| start.add_days(i)).filter(|d| !(skip_weekend && is_weekend(*d))).collect()
}

/// Hari ke-`n` (mulai 0) dari start; hari libur dilewati bila diminta.
pub fn nth_day(start: Date, n: usize, skip_weekend: bool) -> Date {
    let mut d = start;
    let mut left = n as i64;
    while skip_weekend && is_weekend(d) {
        d = d.add_days(1);
    }
    while left > 0 {
        d = d.add_days(1);
        if !(skip_weekend && is_weekend(d)) {
            left -= 1;
        }
    }
    d
}

/// Tanggal untuk count foto: tiap `every` foto pindah ke hari berikutnya.
pub fn auto_dates(count: usize, start: Date, every: u32, skip_weekend: bool) -> Vec<Date> {
    let every = every.max(1) as usize;
    (0..count).map(|i| nth_day(start, i / every, skip_weekend)).collect()
}

/// Sebar count foto merata ke semua hari dalam rentang start..end (urutan foto dipertahankan).
pub fn spread_dates(count: usize, start: Date, end: Date, skip_weekend: bool) -> Vec<Date> {
    let mut days = working_days(start, end, skip_weekend);
    if days.is_empty() {
        days.push(start);
    }
    (0..count).map(|k| days[k * days.len() / count.max(1)]).collect()
}

/// Isi pola nama berkas. Token: {nama} {no} {tanggal} {jam} {lokasi}.
pub fn expand_pattern(pattern: &str, nama: &str, no: u32, digits: usize, date: Date, time: Secs, lokasi: &str) -> String {
    pattern
        .replace("{nama}", nama)
        .replace("{no}", &format!("{no:0digits$}"))
        .replace("{tanggal}", &format!("{:04}{:02}{:02}", date.y, date.m, date.d))
        .replace("{jam}", &format!("{:02}{:02}{:02}", time / 3600, (time % 3600) / 60, time % 60))
        .replace("{lokasi}", &lokasi.split_whitespace().collect::<Vec<_>>().join("_"))
}

/// Bersihkan nama file keluaran: buang karakter terlarang, titik/spasi ujung, dan nama cadangan Windows.
pub fn sanitize_name(s: &str) -> String {
    let t: String = s.chars().filter(|c| !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') && !c.is_control()).collect();
    let mut t = t.trim().trim_end_matches('.').trim().to_string();
    for ext in [".jpg", ".jpeg", ".png"] {
        if t.to_lowercase().ends_with(ext) {
            t.truncate(t.len() - ext.len());
            break;
        }
    }
    let up = t.to_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&up.as_str())
        || (up.len() == 4 && (up.starts_with("COM") || up.starts_with("LPT")) && up.as_bytes()[3].is_ascii_digit());
    if reserved {
        t.push('_');
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_default() {
        let d = Date::new(2026, 9, 16).unwrap();
        assert_eq!(format_datetime(d, 16 * 3600 + 22 * 60 + 41, &DtFormat::default()), "16 Sep 2026 16.22.41");
        let long = DtFormat { date_format: DateFormat::Long, show_time: false, ..Default::default() };
        assert_eq!(format_datetime(d, 0, &long), "Rabu, 16 September 2026");
        let h12 = DtFormat { hour12: true, dot_sep: false, seconds: false, show_date: false, ..Default::default() };
        assert_eq!(format_datetime(d, 0, &h12), "12:00 AM");
        assert_eq!(format_datetime(d, 13 * 3600 + 5 * 60, &h12), "01:05 PM");
    }

    #[test]
    fn date_math() {
        let d = Date::new(2024, 2, 28).unwrap();
        assert_eq!(d.add_days(2).iso(), "2024-03-01");
        assert_eq!(Date::new(2026, 12, 31).unwrap().add_days(1).iso(), "2027-01-01");
        assert!(Date::new(2025, 2, 29).is_none());
        assert_eq!(Date::parse("16/09/2026").unwrap().iso(), "2026-09-16");
        assert_eq!(Date::parse("2026-9-6").unwrap().iso(), "2026-09-06");
        assert!(Date::parse("2026-13-01").is_none());
        assert_eq!(Date::new(1970, 1, 1).unwrap().days(), 0);
    }

    #[test]
    fn times() {
        assert_eq!(parse_time("9.05"), Some(9 * 3600 + 300));
        assert_eq!(parse_time("24:00"), None);
        let mut r = Rng::seeded(7);
        let v = sorted_random_ext(&mut r, 50, 9 * 3600, 17 * 3600);
        assert!(v.windows(2).all(|w| w[0] <= w[1]) && v.iter().all(|t| (9 * 3600..=17 * 3600).contains(t)));
        // Shift malam melewati tengah malam.
        let n = sorted_random_ext(&mut r, 200, 20 * 3600, 5 * 3600);
        assert!(n.iter().all(|&t| (20 * 3600..=DAY + 5 * 3600).contains(&t)));
        assert!(n.iter().any(|&t| split_ext(t).1) && n.iter().any(|&t| !split_ext(t).1));
        assert_eq!(split_ext(DAY + 3600), (3600, true));
    }

    #[test]
    fn dates_and_names() {
        let s = Date::new(2026, 1, 30).unwrap();
        let v = auto_dates(5, s, 2, false);
        assert_eq!(v.iter().map(|d| d.iso()).collect::<Vec<_>>(), ["2026-01-30", "2026-01-30", "2026-01-31", "2026-01-31", "2026-02-01"]);
        assert_eq!(sanitize_name("a/b:c.JPG"), "abc");
        assert_eq!(sanitize_name("con"), "con_");
        // 2026-09-18 Jumat: dengan lewati akhir pekan, hari ke-1 = Senin 21.
        let fri = Date::new(2026, 9, 18).unwrap();
        assert_eq!(nth_day(fri, 1, true).iso(), "2026-09-21");
        assert_eq!(nth_day(Date::new(2026, 9, 19).unwrap(), 0, true).iso(), "2026-09-21");
        let sp = spread_dates(6, fri, Date::new(2026, 9, 23).unwrap(), true);
        assert_eq!(sp.iter().map(|d| d.d).collect::<Vec<_>>(), [18, 18, 21, 22, 22, 23]);
        assert_eq!(expand_pattern("{no}_{tanggal}_{jam}_{nama}_{lokasi}", "a", 7, 3, fri, 3661, "Kec Sepaku"), "007_20260918_010101_a_Kec_Sepaku");
    }
}
