//! Läser en bildfil till färdiga pixlar, rättvänd enligt EXIF.

use crate::{psd, raw, wic};
use egui::{Color32, ColorImage};
use image::{AnimationDecoder, ImageFormat};
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// Tak för avkodade pixlar i en enda bild (skydd mot trasiga filer).
const MAX_PIXLAR: u64 = 500_000_000;
/// Tak för alla rutor i en animering.
const MAX_ANIM: usize = 512 << 20;

pub const RAW: &[&str] = &[
    "nef", "nrw", "crw", "cr2", "cr3", "arw", "dng", "raw", "rw2", "mrw", "srw", "orf", "3fr", "x3f", "mos", "pef",
    "iiq", "raf", "erf", "srf", "sr2",
];
pub const VANLIGA: &[&str] = &[
    "png", "jpg", "jpeg", "jpe", "jfif", "tif", "tiff", "bmp", "ppm", "pgm", "pbm", "pnm", "webp", "ico", "gif", "tga",
    "qoi", "hdr", "exr", "dds", "ff", "svg", "svgz", "psd", "psb", "jxl", "avif", "heic", "heif", "jxr", "wdp", "mpo",
    "jps",
];

pub fn andelse(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

pub fn ar_bild(p: &Path) -> bool {
    let e = andelse(p);
    VANLIGA.contains(&e.as_str()) || RAW.contains(&e.as_str())
}

#[derive(Default, Clone, Debug)]
pub struct Meta {
    /// Etikett och värde, i filens ordning.
    /// En rad utan värde är en rubrik.
    pub falt: Vec<(String, String)>,
    /// Filformat och färgdjup.
    pub fil: Vec<(String, String)>,
    pub gps: Option<(f64, f64)>,
    pub betyg: u8,
    pub orientering: u8,
}

pub struct Bild {
    pub px: Arc<ColorImage>,
    /// Fler än en ruta = animering.
    pub rutor: Vec<(Arc<ColorImage>, Duration)>,
    pub meta: Meta,
    pub histogram: Box<[[u32; 256]; 3]>,
}

impl Bild {
    pub fn ny(px: ColorImage, meta: Meta) -> Self {
        let histogram = histogram(&px);
        Self { px: Arc::new(px), rutor: vec![], meta, histogram }
    }
    pub fn bytes(&self) -> usize {
        let n: usize = self.rutor.iter().map(|r| r.0.pixels().len()).sum();
        n.max(self.px.pixels().len()) * 4
    }
}

fn histogram(px: &ColorImage) -> Box<[[u32; 256]; 3]> {
    let mut h = Box::new([[0u32; 256]; 3]);
    // Högst ~2 miljoner prov, räcker gott för kurvan.
    let steg = (px.pixels().len() / 2_000_000).max(1);
    for p in px.pixels().iter().step_by(steg) {
        h[0][p.r() as usize] += 1;
        h[1][p.g() as usize] += 1;
        h[2][p.b() as usize] += 1;
    }
    h
}

fn las_exif(d: &[u8]) -> Meta {
    let mut m = Meta { orientering: 1, ..Default::default() };
    let Ok(e) = exif::Reader::new().read_from_container(&mut Cursor::new(d)) else {
        return m;
    };
    let (mut kamera, mut foto, mut plats) = (vec![], vec![], vec![]);
    for f in e.fields() {
        if f.ifd_num != exif::In::PRIMARY {
            continue;
        }
        // Windows stjärnor: 0x4746 betyg och 0x4749 samma i procent. Visas för sig.
        if f.tag.number() == 0x4746 {
            m.betyg = f.value.get_uint(0).unwrap_or(0).min(5) as u8;
            continue;
        }
        if f.tag.number() == 0x4749 || matches!(f.tag, exif::Tag::MakerNote) {
            continue;
        }
        let v = f.display_value().with_unit(&e).to_string();
        let v = v.trim_matches('"').trim();
        if v.is_empty() || v.len() >= 400 {
            continue;
        }
        let lista = match f.tag.context() {
            exif::Context::Exif => &mut foto,
            exif::Context::Gps => &mut plats,
            _ => &mut kamera,
        };
        lista.push((f.tag.to_string(), v.to_string()));
    }
    for (rubrik, lista) in [("Camera", kamera), ("Exposure", foto), ("GPS", plats)] {
        if !lista.is_empty() {
            m.falt.push((rubrik.to_string(), String::new()));
            m.falt.extend(lista);
        }
    }
    if let Some(o) = e.get_field(exif::Tag::Orientation, exif::In::PRIMARY).and_then(|f| f.value.get_uint(0)) {
        if (1..=8).contains(&o) {
            m.orientering = o as u8;
        }
    }
    let grad = |t, r, neg: u8| -> Option<f64> {
        let exif::Value::Rational(ref v) = e.get_field(t, exif::In::PRIMARY)?.value else { return None };
        let g = v.first()?.to_f64() + v.get(1)?.to_f64() / 60.0 + v.get(2)?.to_f64() / 3600.0;
        let s = match e.get_field(r, exif::In::PRIMARY)?.value {
            exif::Value::Ascii(ref a) => a.first()?.first().copied()?,
            _ => return None,
        };
        g.is_finite().then_some(if s == neg { -g } else { g })
    };
    if let (Some(a), Some(b)) = (
        grad(exif::Tag::GPSLatitude, exif::Tag::GPSLatitudeRef, b'S'),
        grad(exif::Tag::GPSLongitude, exif::Tag::GPSLongitudeRef, b'W'),
    ) {
        m.gps = Some((a, b));
    }
    m
}

fn fran_rgba(w: usize, h: usize, rgba: &[u8], tat: bool) -> ColorImage {
    if tat {
        ColorImage::from_rgba_premultiplied([w, h], rgba)
    } else {
        ColorImage::from_rgba_unmultiplied([w, h], rgba)
    }
}

fn fran_dynamisk(b: image::DynamicImage) -> ColorImage {
    let tat = !b.color().has_alpha();
    let b = b.into_rgba8();
    fran_rgba(b.width() as usize, b.height() as usize, b.as_raw(), tat)
}

fn jpeg(d: &[u8]) -> Result<ColorImage, String> {
    use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
    let opt = DecoderOptions::default()
        .jpeg_set_out_colorspace(ColorSpace::RGBA)
        .set_strict_mode(false)
        .set_max_width(65_535)
        .set_max_height(65_535);
    let mut a = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(d), opt);
    let fel = |e| format!("JPEG: {e:?}");
    a.decode_headers().map_err(fel)?;
    let Some((w, h)) = a.dimensions() else { return Err("JPEG: okänd storlek".into()) };
    if w as u64 * h as u64 > MAX_PIXLAR {
        return Err("Bilden är för stor".into());
    }
    if a.output_buffer_size() != Some(w * h * 4) {
        return Err("JPEG: oväntad storlek".into());
    }
    let mut px = vec![Color32::BLACK; w * h];
    // SAFETY: Color32 är fyra u8 (repr(C)); bufferten lever hela anropet och längden stämmer.
    let buf = unsafe { std::slice::from_raw_parts_mut(px.as_mut_ptr().cast::<u8>(), w * h * 4) };
    a.decode_into(buf).map_err(fel)?;
    Ok(ColorImage::new([w, h], px))
}

fn animering(d: &[u8], f: ImageFormat) -> Option<Vec<(Arc<ColorImage>, Duration)>> {
    let rutor = match f {
        ImageFormat::Gif => image::codecs::gif::GifDecoder::new(Cursor::new(d)).ok()?.into_frames(),
        ImageFormat::WebP => {
            let a = image::codecs::webp::WebPDecoder::new(Cursor::new(d)).ok()?;
            if !a.has_animation() {
                return None;
            }
            a.into_frames()
        }
        _ => return None,
    };
    let mut ut = vec![];
    let mut minne = 0;
    for r in rutor {
        let Ok(r) = r else { break };
        let (t, n) = r.delay().numer_denom_ms();
        let ms = t as u64 / n.max(1) as u64;
        // Webbläsarnas praxis: orimligt korta tider visas som 100 ms.
        let ms = if ms < 20 { 100 } else { ms };
        let b = r.into_buffer();
        minne += b.as_raw().len();
        if minne > MAX_ANIM {
            break;
        }
        ut.push((
            Arc::new(fran_rgba(b.width() as usize, b.height() as usize, b.as_raw(), false)),
            Duration::from_millis(ms),
        ));
    }
    (!ut.is_empty()).then_some(ut)
}

fn svg(d: &[u8]) -> Result<ColorImage, String> {
    use resvg::{tiny_skia, usvg};
    // Systemets typsnitt läses bara in om bilden innehåller text.
    let typsnitt = usvg::FontdbResolver::new(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_system_fonts();
        db
    });
    let res = usvg::Resolvers { font: &typsnitt, ..Default::default() };
    let t = usvg::Tree::from_data(d, &usvg::Options::default(), &res).map_err(|e| format!("SVG: {e}"))?;
    let s = t.size();
    // Små ikoner ritas större så att de går att titta på.
    let skala = (1024.0 / s.width().max(s.height())).clamp(1.0, 16.0).min(8192.0 / s.width().max(s.height()));
    let (w, h) = ((s.width() * skala).ceil() as u32, (s.height() * skala).ceil() as u32);
    let mut p = tiny_skia::Pixmap::new(w, h).ok_or("SVG: ogiltig storlek")?;
    resvg::render(&t, tiny_skia::Transform::from_scale(skala, skala), &mut p.as_mut());
    Ok(ColorImage::from_rgba_premultiplied([w as usize, h as usize], p.data()))
}

fn jxl(d: &[u8]) -> Result<ColorImage, String> {
    let b = jxl_oxide::JxlImage::builder().read(Cursor::new(d)).map_err(|e| format!("JPEG XL: {e}"))?;
    if b.width() as u64 * b.height() as u64 > MAX_PIXLAR {
        return Err("Bilden är för stor".into());
    }
    let r = b.render_frame(0).map_err(|e| format!("JPEG XL: {e}"))?;
    let mut s = r.stream();
    let (w, h, k) = (s.width() as usize, s.height() as usize, s.channels() as usize);
    let mut buf = vec![0f32; w * h * k];
    s.write_to_buffer(&mut buf);
    let u = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    let mut ut = Vec::with_capacity(w * h * 4);
    for p in buf.chunks_exact(k) {
        match k {
            1 => ut.extend([u(p[0]), u(p[0]), u(p[0]), 255]),
            2 => ut.extend([u(p[0]), u(p[0]), u(p[0]), u(p[1])]),
            3 => ut.extend([u(p[0]), u(p[1]), u(p[2]), 255]),
            _ => ut.extend([u(p[0]), u(p[1]), u(p[2]), u(p[3])]),
        }
    }
    Ok(fran_rgba(w, h, &ut, k == 1 || k == 3))
}

/// Vrider/speglar enligt EXIF-värdet 1..=8.
pub fn orientera(b: ColorImage, o: u8) -> ColorImage {
    if !(2..=8).contains(&o) {
        return b;
    }
    let [w, h] = b.resolution();
    let (nw, nh) = if o >= 5 { (h, w) } else { (w, h) };
    let mut ut = Vec::with_capacity(b.pixels().len());
    for y in 0..nh {
        for x in 0..nw {
            let (sx, sy) = match o {
                2 => (w - 1 - x, y),
                3 => (w - 1 - x, h - 1 - y),
                4 => (x, h - 1 - y),
                5 => (y, x),
                6 => (y, h - 1 - x),
                7 => (w - 1 - y, h - 1 - x),
                _ => (w - 1 - y, x),
            };
            ut.push(b.pixels()[sy * w + sx]);
        }
    }
    ColorImage::new([nw, nh], ut)
}

fn avkoda(d: &[u8], ext: &str) -> Result<Bild, String> {
    let mut meta = las_exif(d);
    let klar = |b: ColorImage, meta: Meta| {
        let o = meta.orientering;
        Ok(Bild::ny(orientera(b, o), meta))
    };
    if d.is_empty() {
        return Err("Filen är tom".into());
    }
    if d.starts_with(b"8BPS") {
        let p = psd::avkoda(d)?;
        meta.orientering = 1;
        return klar(fran_rgba(p.w, p.h, &p.rgba, false), meta);
    }
    if RAW.contains(&ext) {
        if let Some(j) = raw::storsta_jpeg(d) {
            if meta.falt.is_empty() {
                meta = las_exif(j);
            }
            if let Ok(b) = jpeg(j) {
                return klar(b, meta);
            }
        }
        let (w, h, px) = wic::avkoda(d).map_err(|_| "RAW-filen saknar läsbar förhandsbild".to_string())?;
        meta.orientering = 1;
        return klar(fran_rgba(w, h, &px, false), meta);
    }
    if d.starts_with(&[0xFF, 0xD8]) {
        return klar(jpeg(d)?, meta);
    }
    if d.starts_with(&[0xFF, 0x0A]) || d.starts_with(b"\0\0\0\x0CJXL ") {
        meta.orientering = 1; // jxl-oxide vrider själv
        return klar(jxl(d)?, meta);
    }
    if ext == "svg" || ext == "svgz" {
        return klar(svg(d)?, meta);
    }
    let f = image::guess_format(d).ok().or_else(|| ImageFormat::from_extension(ext));
    if let Some(f) = f.filter(|f| f.reading_enabled()) {
        if let Some(mut r) = animering(d, f) {
            let mut b = Bild::ny((*r[0].0).clone(), meta);
            if r.len() > 1 {
                r[0].0 = b.px.clone();
                b.rutor = r;
            }
            return Ok(b);
        }
        let mut las = image::ImageReader::with_format(Cursor::new(d), f);
        let mut g = image::Limits::default();
        g.max_alloc = Some(MAX_PIXLAR * 4);
        las.limits(g);
        match las.decode() {
            Ok(b) => return klar(fran_dynamisk(b), meta),
            Err(e) => {
                return match wic::avkoda(d) {
                    Ok((w, h, px)) => klar(fran_rgba(w, h, &px, false), meta),
                    Err(_) => Err(e.to_string()),
                };
            }
        }
    }
    let (w, h, px) = wic::avkoda(d)?;
    if matches!(ext, "heic" | "heif" | "avif") {
        meta.orientering = 1; // Windows vrider själv
    }
    klar(fran_rgba(w, h, &px, false), meta)
}

type Rader = Vec<(String, String)>;

fn rad(v: &mut Rader, namn: &str, d: &[u8]) {
    let t = String::from_utf8_lossy(d);
    let t = t.trim_matches(|c: char| c.is_control() || c.is_whitespace());
    if !t.is_empty() {
        let mut kort: String = t.chars().take(4000).collect();
        if kort.len() < t.len() {
            kort.push('…');
        }
        v.push((namn.to_string(), kort));
    }
}

/// Format och färgdjup, samt text som ligger i filen utanför EXIF.
fn ovrigt(d: &[u8], ext: &str) -> (Rader, Rader) {
    let (mut fil, mut text) = (Rader::new(), Rader::new());
    let mut format = ext.to_uppercase();
    if d.starts_with(&[0xFF, 0xD8]) {
        format = "JPEG".into();
        let mut i = 2;
        while d.get(i) == Some(&0xFF) {
            let Some(&m) = d.get(i + 1) else { break };
            if m == 0xDA || m == 0xD9 {
                break;
            }
            let Some(l) = d.get(i + 2..i + 4).map(|l| u16::from_be_bytes([l[0], l[1]]) as usize) else { break };
            let Some(s) = d.get(i + 4..i + 2 + l.max(2)) else { break };
            match m {
                0xC0..=0xCF if ![0xC4, 0xC8, 0xCC].contains(&m) && s.len() > 5 => {
                    let farg = match s[5] { 1 => "grayscale", 3 => "colour", 4 => "CMYK", _ => "other" };
                    fil.push(("Color".into(), format!("{} bit, {farg}", s[0])));
                    if m == 0xC2 {
                        format = "JPEG (progressive)".into();
                    }
                }
                0xFE => rad(&mut text, "Comment", s),
                0xE1 if s.starts_with(b"http://ns.adobe.com/xap/1.0/\0") => rad(&mut text, "XMP", &s[29..]),
                0xE2 if s.starts_with(b"ICC_PROFILE\0") => fil.push(("Color profile".into(), "Embedded ICC".into())),
                _ => {}
            }
            i += 2 + l;
        }
    } else if d.starts_with(b"\x89PNG\r\n\x1a\n") {
        format = "PNG".into();
        let mut i = 8;
        while let Some(h) = d.get(i..i + 8) {
            let l = u32::from_be_bytes([h[0], h[1], h[2], h[3]]) as usize;
            let Some(s) = d.get(i + 8..).and_then(|r| r.get(..l)) else { break };
            match &h[4..] {
                b"IHDR" if s.len() > 9 => {
                    let farg = match s[9] { 0 => "grayscale", 2 => "colour", 3 => "palette", 4 => "grayscale + alpha", 6 => "colour + alpha", _ => "other" };
                    fil.push(("Color".into(), format!("{} bit, {farg}", s[8])));
                }
                b"tEXt" => {
                    let mut del = s.splitn(2, |&b| b == 0);
                    let namn = String::from_utf8_lossy(del.next().unwrap_or_default()).into_owned();
                    rad(&mut text, &namn, del.next().unwrap_or_default());
                }
                b"iTXt" => {
                    let mut del = s.splitn(2, |&b| b == 0);
                    let namn = String::from_utf8_lossy(del.next().unwrap_or_default()).into_owned();
                    let rest = del.next().unwrap_or_default();
                    // Komprimerad text hoppas över.
                    if rest.first() == Some(&0) {
                        if let Some(t) = rest.get(2..).and_then(|r| r.splitn(3, |&b| b == 0).nth(2)) {
                            rad(&mut text, &namn, t);
                        }
                    }
                }
                b"iCCP" => fil.push(("Color profile".into(), "Embedded ICC".into())),
                b"IEND" => break,
                _ => {}
            }
            i += 12 + l;
        }
    }
    if !format.is_empty() {
        fil.insert(0, ("Format".into(), format));
    }
    (fil, text)
}

/// Läser och avkodar. En krasch i en avkodare blir ett felmeddelande, inte ett stängt program.
pub fn las(p: &Path) -> Result<Bild, String> {
    let d = std::fs::read(p).map_err(|e| format!("Kan inte läsa filen: {e}"))?;
    let ext = andelse(p);
    std::panic::catch_unwind(|| {
        avkoda(&d, &ext).map(|mut b| {
            let (fil, text) = ovrigt(&d, &ext);
            b.meta.fil = fil;
            if !text.is_empty() {
                b.meta.falt.push(("Text in file".to_string(), String::new()));
                b.meta.falt.extend(text);
            }
            b
        })
    })
    .unwrap_or_else(|_| Err("Filen är trasig".into()))
}

/// Förminskar genom att medelvärdesbilda ytor. Förstorar aldrig.
pub fn forminska(b: &ColorImage, max: usize) -> ColorImage {
    let [w, h] = b.resolution();
    let s = (max as f64 / w.max(h) as f64).min(1.0);
    let nw = ((w as f64 * s).round() as usize).max(1);
    let nh = ((h as f64 * s).round() as usize).max(1);
    if (nw, nh) == (w, h) {
        return b.clone();
    }
    let mut ut = Vec::with_capacity(nw * nh);
    for y in 0..nh {
        let (y0, y1) = (y * h / nh, ((y + 1) * h / nh).max(y * h / nh + 1));
        for x in 0..nw {
            let (x0, x1) = (x * w / nw, ((x + 1) * w / nw).max(x * w / nw + 1));
            // Högst 8x8 prov per punkt räcker för en miniatyr.
            let (sx, sy) = (((x1 - x0) / 8).max(1), ((y1 - y0) / 8).max(1));
            let (mut a, mut n) = ([0u32; 4], 0u32);
            for yy in (y0..y1).step_by(sy) {
                for p in b.pixels()[yy * w + x0..yy * w + x1].iter().step_by(sx) {
                    let v = p.to_array();
                    for i in 0..4 {
                        a[i] += v[i] as u32;
                    }
                    n += 1;
                }
            }
            let m = |i: usize| ((a[i] + n / 2) / n) as u8;
            ut.push(Color32::from_rgba_premultiplied(m(0), m(1), m(2), m(3)));
        }
    }
    ColorImage::new([nw, nh], ut)
}

#[cfg(test)]
mod test {
    use super::*;

    fn prov() -> image::RgbImage {
        image::RgbImage::from_fn(64, 32, |x, y| image::Rgb([(x * 4) as u8, (y * 8) as u8, 90]))
    }

    fn koda(f: ImageFormat) -> Vec<u8> {
        let mut c = Cursor::new(vec![]);
        prov().write_to(&mut c, f).unwrap();
        c.into_inner()
    }

    #[test]
    fn vanliga_format() {
        for (f, ext) in [
            (ImageFormat::Jpeg, "jpg"),
            (ImageFormat::Png, "png"),
            (ImageFormat::Bmp, "bmp"),
            (ImageFormat::Tiff, "tif"),
            (ImageFormat::WebP, "webp"),
            (ImageFormat::Gif, "gif"),
            (ImageFormat::Tga, "tga"),
            (ImageFormat::Qoi, "qoi"),
            (ImageFormat::Pnm, "ppm"),
        ] {
            let b = avkoda(&koda(f), ext).unwrap_or_else(|e| panic!("{ext}: {e}"));
            assert_eq!(b.px.resolution(), [64, 32], "{ext}");
            let p = b.px.pixels()[16 * 64 + 32];
            assert!(p.r().abs_diff(128) < 14 && p.g().abs_diff(128) < 14 && p.b().abs_diff(90) < 14, "{ext}: {p:?}");
        }
    }

    #[test]
    fn fel_andelse_avgors_av_innehallet() {
        assert_eq!(avkoda(&koda(ImageFormat::Png), "jpg").unwrap().px.resolution(), [64, 32]);
    }

    #[test]
    fn trasig_och_avklippt() {
        assert!(avkoda(&[], "jpg").is_err());
        assert!(avkoda(b"detta ar ingen bild", "png").is_err());
        let j = koda(ImageFormat::Jpeg);
        // Avklippt JPEG får gärna visas delvis men aldrig krascha.
        for n in (0..j.len()).step_by(37) {
            let _ = std::panic::catch_unwind(|| avkoda(&j[..n], "jpg").is_ok()).expect("krasch");
        }
    }

    #[test]
    fn orientering_ar_ratt() {
        let c = |v: u8| Color32::from_rgb(v, 0, 0);
        // 1 2 3
        // 4 5 6
        let b = || ColorImage::new([3, 2], (1..=6).map(c).collect());
        let v = |o: u8| {
            let r = orientera(b(), o);
            (r.resolution(), r.pixels().iter().map(|p| p.r()).collect::<Vec<_>>())
        };
        assert_eq!(v(1), ([3, 2], vec![1, 2, 3, 4, 5, 6]));
        assert_eq!(v(2), ([3, 2], vec![3, 2, 1, 6, 5, 4]));
        assert_eq!(v(3), ([3, 2], vec![6, 5, 4, 3, 2, 1]));
        assert_eq!(v(4), ([3, 2], vec![4, 5, 6, 1, 2, 3]));
        assert_eq!(v(5), ([2, 3], vec![1, 4, 2, 5, 3, 6]));
        assert_eq!(v(6), ([2, 3], vec![4, 1, 5, 2, 6, 3])); // 90 grader medurs
        assert_eq!(v(7), ([2, 3], vec![6, 3, 5, 2, 4, 1]));
        assert_eq!(v(8), ([2, 3], vec![3, 6, 2, 5, 1, 4])); // 90 grader moturs
    }

    #[test]
    fn svg_ritas() {
        let b = avkoda(br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="5"><rect width="10" height="5" fill="red"/></svg>"#, "svg").unwrap();
        assert_eq!(b.px.resolution(), [160, 80]);
        assert_eq!(b.px.pixels()[0], Color32::RED);
    }

    #[test]
    fn forminskning() {
        let b = ColorImage::filled([400, 200], Color32::from_rgb(10, 20, 30));
        let t = forminska(&b, 100);
        assert_eq!(t.resolution(), [100, 50]);
        assert!(t.pixels().iter().all(|p| *p == Color32::from_rgb(10, 20, 30)));
        assert_eq!(forminska(&t, 500).resolution(), [100, 50]);
    }
}
