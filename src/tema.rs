//! Färger, typsnitt, ikoner och datum.

use egui::{Color32, ColorImage, FontId, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::SystemTime;

pub const BG: Color32 = Color32::from_rgb(0x14, 0x15, 0x17);
/// Paneler vid sidan av bilden.
pub const MORK: Color32 = Color32::from_rgb(0x1C, 0x1E, 0x20);
pub const LINJE: Color32 = Color32::from_rgb(0x2A, 0x2C, 0x2F);
pub const HUVUD: Color32 = Color32::from_rgb(0x2F, 0x32, 0x35);
pub const HOVER: Color32 = Color32::from_rgb(0x3D, 0x41, 0x45);
pub const TEXT: Color32 = Color32::from_rgb(0xE8, 0xE8, 0xE5);
pub const SVAG: Color32 = Color32::from_rgb(0xA3, 0xA6, 0xA6);
/// Bakgrund för det som är valt.
pub const VALD: Color32 = Color32::from_rgb(0x0F, 0x6E, 0x56);
/// Påslagna knappar, tidslinjen och ramar.
pub const ACCENT: Color32 = Color32::from_rgb(0x5D, 0xCA, 0xA5);
/// Nästan tät bakgrund bakom det som svävar ovanpå bilden.
pub const HUD: Color32 = Color32::from_rgba_premultiplied(0x15, 0x16, 0x18, 0xE6);
/// Genomskinligare bakgrund för menyn och spelaren, så att bilden syns igenom.
pub const HUD_LATT: Color32 = Color32::from_rgba_premultiplied(0x0D, 0x0D, 0x0F, 0x9C);
pub const fn typ(s: f32) -> FontId {
    FontId::proportional(s)
}

pub fn satt_upp(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    // Systemets typsnitt. Finns det inte tas egui:s eget.
    let vagar = [
        "C:/Windows/Fonts/segoeui.ttf",
        "/System/Library/Fonts/SFNS.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ];
    if let Some(d) = vagar.iter().find_map(|p| std::fs::read(p).ok()) {
        let mut f = egui::FontDefinitions::default();
        f.font_data.insert("system".into(), Arc::new(egui::FontData::from_owned(d)));
        f.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "system".into());
        ctx.set_fonts(f);
    }
    ctx.all_styles_mut(|s| {
        for (t, f) in &mut s.text_styles {
            f.size = if *t == egui::TextStyle::Heading { 19.0 } else { 14.0 };
        }
        let v = &mut s.visuals;
        v.panel_fill = BG;
        v.window_fill = MORK;
        v.window_stroke = egui::Stroke::new(1.0, HUVUD);
        v.menu_corner_radius = 10.into();
        v.window_corner_radius = 14.into();
        v.extreme_bg_color = LINJE;
        v.selection.bg_fill = VALD;
        v.override_text_color = Some(TEXT);
        v.popup_shadow = egui::Shadow { offset: [2, 2], blur: 14, spread: 0, color: Color32::from_black_alpha(90) };
        for w in [&mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.weak_bg_fill = HOVER;
            w.bg_fill = HOVER;
            w.bg_stroke = egui::Stroke::NONE;
            w.corner_radius = 7.into();
            w.expansion = 0.0;
        }
        v.widgets.inactive.corner_radius = 7.into();
        v.widgets.inactive.weak_bg_fill = HUVUD;
        v.widgets.inactive.bg_fill = HUVUD;
        v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, LINJE);
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(8.0, 4.0);
        s.animation_time = 0.12;
        s.interaction.selectable_labels = false;
    });
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
}

macro_rules! ikoner {
    ($($n:literal),* $(,)?) => {
        fn svg(n: &str) -> &'static [u8] {
            match n {
                $($n => include_bytes!(concat!("../assets/img/", $n, ".svg")),)*
                _ => unreachable!("ikonen {n} finns inte"),
            }
        }
        #[cfg(test)]
        const ALLA: &[&str] = &[$($n),*];
    };
}
ikoner!(
    "rust-vyer", "meny", "mapp", "undermappar", "slinga", "dagbak", "dagfram", "klocka", "bakat", "framat", "spela", "paus", "rotera", "beskar", "radera",
    "helskarm", "helskarm-av", "angra", "spara", "stjarna", "stjarna-tom",
);

/// Ritar en SVG som ryms i en kvadrat med sidan `n`.
pub fn rita_svg(d: &[u8], n: u32) -> Option<ColorImage> {
    use resvg::{tiny_skia, usvg};
    let t = usvg::Tree::from_data(d, &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    let s = t.size();
    let k = n as f32 / s.width().max(s.height());
    let mut p = tiny_skia::Pixmap::new(n, n)?;
    let tr = tiny_skia::Transform::from_scale(k, k)
        .post_translate((n as f32 - s.width() * k) / 2.0, (n as f32 - s.height() * k) / 2.0);
    resvg::render(&t, tr, &mut p.as_mut());
    Some(ColorImage::from_rgba_premultiplied([n as usize, n as usize], p.data()))
}

pub fn logga(n: u32) -> Option<ColorImage> {
    rita_svg(svg("rust-vyer"), n)
}

#[derive(Default)]
pub struct Ikoner(HashMap<(&'static str, u32), TextureHandle>);

impl Ikoner {
    /// Enfärgad ikon (vit, färgas vid ritning).
    pub fn hamta(&mut self, ctx: &egui::Context, n: &'static str, punkter: f32) -> egui::TextureId {
        let px = (punkter * ctx.pixels_per_point()).round().max(1.0) as u32;
        self.0
            .entry((n, px))
            .or_insert_with(|| {
                let mut b = rita_svg(svg(n), px).unwrap_or_else(|| ColorImage::filled([1, 1], Color32::TRANSPARENT));
                for p in b.pixels_mut() {
                    *p = Color32::from_white_alpha(p.a());
                }
                ctx.load_texture(n, b, TextureOptions::LINEAR)
            })
            .id()
    }
}

/// Lokal tid: (år, månad, dag, timme, minut, sekund, veckodag 0 = söndag).
#[cfg(windows)]
fn lokal(t: SystemTime) -> Option<[u16; 7]> {
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    let s = t.duration_since(SystemTime::UNIX_EPOCH).ok()?;
    let ft = (s.as_nanos() / 100) as u64 + 116_444_736_000_000_000;
    let ft = FILETIME { dwLowDateTime: ft as u32, dwHighDateTime: (ft >> 32) as u32 };
    let (mut utc, mut l) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    // SAFETY: rena omräkningar mellan strukturer på stacken.
    unsafe {
        FileTimeToSystemTime(&ft, &mut utc).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &utc, &mut l).ok()?;
    }
    Some([l.wYear, l.wMonth, l.wDay, l.wHour, l.wMinute, l.wSecond, l.wDayOfWeek])
}

/// Andra system: UTC, för att slippa ett tidszonsbibliotek.
#[cfg(not(windows))]
fn lokal(t: SystemTime) -> Option<[u16; 7]> {
    let s = t.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_secs();
    let (dag, r) = ((s / 86400) as i64, s % 86400);
    let z = dag + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let ar = yoe + era * 400 + i64::from(m <= 2);
    Some([
        ar as u16,
        m as u16,
        (doy - (153 * mp + 2) / 5 + 1) as u16,
        (r / 3600) as u16,
        (r / 60 % 60) as u16,
        (r % 60) as u16,
        ((dag + 4) % 7) as u16,
    ])
}

/// Som nomacs skriver datum: "Wed Dec 30 11:09:48 2026".
pub fn datum(t: SystemTime) -> String {
    const D: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const M: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let Some([ar, m, d, h, min, s, v]) = lokal(t) else { return String::new() };
    let (v, m) = (D.get(v as usize).unwrap_or(&""), M.get(m as usize - 1).unwrap_or(&""));
    format!("{v} {m} {d} {h:02}:{min:02}:{s:02} {ar}")
}

pub fn storlek(b: u64) -> String {
    match b {
        0..1024 => format!("{b} B"),
        1024..1_048_576 => format!("{:.2} KB", b as f64 / 1024.0),
        1_048_576..1_073_741_824 => format!("{:.2} MB", b as f64 / 1_048_576.0),
        _ => format!("{:.2} GB", b as f64 / 1_073_741_824.0),
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn alla_ikoner_gar_att_rita() {
        for n in ALLA {
            let b = rita_svg(svg(n), 32).unwrap_or_else(|| panic!("{n}"));
            assert!(b.pixels().iter().any(|p| p.a() > 0), "{n} är tom");
        }
    }

    /// Skapar exe-filens ikon ur rust-vyer.svg. Körs för hand: cargo test skapa_ikon -- --ignored
    #[test]
    #[ignore]
    fn skapa_ikon() {
        use image::codecs::ico::{IcoEncoder, IcoFrame};
        let rutor: Vec<_> = [16, 24, 32, 48, 64, 256]
            .iter()
            .map(|&n| {
                let rgba: Vec<u8> = logga(n).unwrap().pixels().iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
                IcoFrame::as_png(&rgba, n, n, image::ExtendedColorType::Rgba8).unwrap()
            })
            .collect();
        let f = std::fs::File::create(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/rust-vyer.ico")).unwrap();
        IcoEncoder::new(f).encode_images(&rutor).unwrap();
    }

    #[test]
    fn storlekar_och_datum() {
        assert_eq!(storlek(409_508), "399.91 KB");
        assert_eq!(storlek(12), "12 B");
        let d = datum(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_782_000_000));
        assert!(d.ends_with("2026") && d.contains("Jun"), "{d}");
    }
}
