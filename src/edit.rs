//! Redigering och sparande. Originalfilen ändras bara när användaren sparar.

use crate::decode::{andelse, orientera};
use egui::{Color32, ColorImage};
use std::path::Path;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Andring {
    RoteraMedurs,
    RoteraMoturs,
    Rotera180,
    SpeglaH,
    SpeglaV,
    Gra,
    Invertera,
    Normalisera,
    AutoJustera,
}

impl Andring {
    /// EXIF-värdet som motsvarar ändringen, om den bara vänder på bilden.
    fn orientering(self) -> Option<u8> {
        Some(match self {
            Self::RoteraMedurs => 6,
            Self::RoteraMoturs => 8,
            Self::Rotera180 => 3,
            Self::SpeglaH => 2,
            Self::SpeglaV => 4,
            _ => return None,
        })
    }

    pub fn utfor(self, b: &ColorImage) -> ColorImage {
        if let Some(o) = self.orientering() {
            return orientera(b.clone(), o);
        }
        match self {
            Self::Gra => farg(b, |p| {
                let v = (p[0] as u32 * 299 + p[1] as u32 * 587 + p[2] as u32 * 114 + 500) / 1000;
                [v as u8; 3]
            }),
            Self::Invertera => farg(b, |p| p.map(|v| 255 - v)),
            Self::Normalisera => {
                let (lo, hi) = b.pixels().iter().fold((255u8, 0u8), |(lo, hi), p| {
                    (lo.min(p.r()).min(p.g()).min(p.b()), hi.max(p.r()).max(p.g()).max(p.b()))
                });
                strack(b, [(lo, hi); 3])
            }
            _ => {
                // Per kanal, utan den mörkaste och ljusaste halvprocenten.
                let mut h = [[0usize; 256]; 3];
                for p in b.pixels() {
                    let a = p.to_array();
                    for k in 0..3 {
                        h[k][a[k] as usize] += 1;
                    }
                }
                let kant = b.pixels().len() / 200;
                strack(
                    b,
                    h.map(|h| {
                        let sok = |mut it: Box<dyn Iterator<Item = usize>>| {
                            let mut s = 0;
                            it.find(|&i| {
                                s += h[i];
                                s > kant
                            })
                            .unwrap_or(0) as u8
                        };
                        (sok(Box::new(0..256)), sok(Box::new((0..256).rev())))
                    }),
                )
            }
        }
    }
}

fn farg(b: &ColorImage, f: impl Fn([u8; 3]) -> [u8; 3]) -> ColorImage {
    let px = b
        .pixels()
        .iter()
        .map(|p| {
            if p.a() == 255 {
                let [r, g, b] = f([p.r(), p.g(), p.b()]);
                Color32::from_rgb(r, g, b)
            } else {
                let [r, g, b, a] = p.to_srgba_unmultiplied();
                let [r, g, b] = f([r, g, b]);
                Color32::from_rgba_unmultiplied(r, g, b, a)
            }
        })
        .collect();
    ColorImage::new(b.resolution(), px)
}

fn strack(b: &ColorImage, g: [(u8, u8); 3]) -> ColorImage {
    let t = g.map(|(lo, hi)| {
        std::array::from_fn::<u8, 256, _>(|i| {
            if hi <= lo {
                return i as u8;
            }
            ((i as f32 - lo as f32) * 255.0 / (hi - lo) as f32).round().clamp(0.0, 255.0) as u8
        })
    });
    farg(b, |p| [t[0][p[0] as usize], t[1][p[1] as usize], t[2][p[2] as usize]])
}

pub fn beskar(b: &ColorImage, x: usize, y: usize, w: usize, h: usize) -> ColorImage {
    let [bw, bh] = b.resolution();
    let (x, y) = (x.min(bw - 1), y.min(bh - 1));
    let (w, h) = (w.clamp(1, bw - x), h.clamp(1, bh - y));
    let px = (y..y + h).flat_map(|r| b.pixels()[r * bw + x..r * bw + x + w].iter().copied()).collect();
    ColorImage::new([w, h], px)
}

pub fn skala(b: &ColorImage, w: usize, h: usize) -> ColorImage {
    let r = image::imageops::resize(&till_rgba(b), w as u32, h as u32, image::imageops::FilterType::Lanczos3);
    ColorImage::from_rgba_unmultiplied([w, h], r.as_raw())
}

fn till_rgba(b: &ColorImage) -> image::RgbaImage {
    let px = b.pixels().iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
    image::RgbaImage::from_raw(b.resolution()[0] as u32, b.resolution()[1] as u32, px).expect("storleken stämmer alltid")
}

/// Ångra-historik för den öppna bilden.
pub struct Historik {
    steg: Vec<(Arc<ColorImage>, Option<u8>)>,
    nu: usize,
}

impl Historik {
    pub fn ny(b: Arc<ColorImage>) -> Self {
        Self { steg: vec![(b, Some(1))], nu: 0 }
    }
    pub fn bild(&self) -> &Arc<ColorImage> {
        &self.steg[self.nu].0
    }
    pub fn andrad(&self) -> bool {
        self.nu > 0
    }
    pub fn kan_gora_om(&self) -> bool {
        self.nu + 1 < self.steg.len()
    }
    pub fn angra(&mut self) {
        self.nu = self.nu.saturating_sub(1);
    }
    pub fn gor_om(&mut self) {
        self.nu = (self.nu + 1).min(self.steg.len() - 1);
    }
    pub fn andra(&mut self, a: Andring) {
        let ny = a.utfor(self.bild());
        let o = match (self.steg[self.nu].1, a.orientering()) {
            (Some(f), Some(e)) => Some(kombinera(f, e)),
            _ => None,
        };
        self.lagg(ny, o);
    }
    /// Steg som ändrar pixlarna på annat sätt (beskärning, storlek).
    pub fn ersatt(&mut self, b: ColorImage) {
        self.lagg(b, None);
    }
    fn lagg(&mut self, b: ColorImage, o: Option<u8>) {
        self.steg.truncate(self.nu + 1);
        self.steg.push((Arc::new(b), o));
        // Behåll originalet och släng de äldsta mellanstegen över 512 MB.
        while self.steg.len() > 2 && self.steg.iter().map(|s| s.0.pixels().len() * 4).sum::<usize>() > 512 << 20 {
            self.steg.remove(1);
        }
        self.nu = self.steg.len() - 1;
    }
    /// Bara vriden/speglad jämfört med originalet? Då kan JPEG sparas utan kvalitetsförlust.
    pub fn bara_vriden(&self) -> Option<u8> {
        self.steg[self.nu].1
    }
}

/// EXIF-orientering som ger samma resultat som `f` följt av `e`.
fn kombinera(f: u8, e: u8) -> u8 {
    let prov = || ColorImage::new([3, 2], (0..6).map(Color32::from_gray).collect());
    let mal = orientera(orientera(prov(), f), e);
    (1..=8).find(|&o| orientera(prov(), o) == mal).expect("åtta lägen är slutna")
}

pub fn kan_sparas(p: &Path) -> bool {
    matches!(
        andelse(p).as_str(),
        "jpg" | "jpeg" | "jpe" | "jfif" | "png" | "bmp" | "tif" | "tiff" | "webp" | "tga" | "qoi" | "gif" | "ico" | "ppm"
    )
}

fn koda(b: &ColorImage, ext: &str, kvalitet: u8) -> Result<Vec<u8>, String> {
    use image::ImageFormat as F;
    let rgba = till_rgba(b);
    let tat = b.pixels().iter().all(|p| p.a() == 255);
    let mut c = std::io::Cursor::new(vec![]);
    let rgb = || {
        // JPEG saknar genomskinlighet: lägg mot vitt.
        let mut r = image::RgbImage::new(rgba.width(), rgba.height());
        for (u, p) in r.pixels_mut().zip(rgba.pixels()) {
            let a = p[3] as u32;
            *u = image::Rgb(std::array::from_fn(|k| ((p[k] as u32 * a + 255 * (255 - a) + 127) / 255) as u8));
        }
        r
    };
    let r = match ext {
        "jpg" | "jpeg" | "jpe" | "jfif" => {
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut c, kvalitet).encode_image(&rgb())
        }
        "ppm" => rgb().write_to(&mut c, F::Pnm),
        "bmp" if tat => rgb().write_to(&mut c, F::Bmp),
        _ => {
            let f = F::from_extension(ext).ok_or("Okänt format")?;
            if tat && f != F::Ico { image::DynamicImage::from(rgb()).write_to(&mut c, f) } else { rgba.write_to(&mut c, f) }
        }
    };
    r.map_err(|e| e.to_string())?;
    Ok(c.into_inner())
}

/// (start, längd) för JPEG-filens EXIF-segment, inklusive markör.
fn exif_segment(d: &[u8]) -> Option<(usize, usize)> {
    let mut i = 2;
    while d.get(i) == Some(&0xFF) {
        let m = *d.get(i + 1)?;
        let l = u16::from_be_bytes([*d.get(i + 2)?, *d.get(i + 3)?]) as usize;
        if !(0xE0..=0xEF).contains(&m) && m != 0xFE || l < 2 {
            return None;
        }
        if m == 0xE1 && d.get(i + 4..i + 10)? == b"Exif\0\0" {
            return (i + 2 + l <= d.len()).then_some((i, l + 2));
        }
        i += 2 + l;
    }
    None
}

/// Byter orienteringen i ett EXIF-segment. `None` om taggen saknas.
fn satt_orientering(seg: &mut [u8], o: u8) -> Option<()> {
    let t = seg.get_mut(10..)?;
    let le = match t.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let u16_ = |t: &[u8], i: usize| -> Option<u16> {
        let b = [*t.get(i)?, *t.get(i + 1)?];
        Some(if le { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) })
    };
    let b = [*t.get(4)?, *t.get(5)?, *t.get(6)?, *t.get(7)?];
    let ifd = if le { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) } as usize;
    for n in 0..u16_(t, ifd)? as usize {
        let e = ifd + 2 + n * 12;
        if u16_(t, e)? == 0x0112 {
            let v = if le { [o, 0] } else { [0, o] };
            t.get_mut(e + 8..e + 10)?.copy_from_slice(&v);
            return Some(());
        }
    }
    None
}

fn nytt_exif(o: u8) -> Vec<u8> {
    let mut s = vec![0xFF, 0xE1, 0, 34];
    s.extend(b"Exif\0\0MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01");
    s.extend([0, o, 0, 0, 0, 0, 0, 0]);
    s
}

/// Vrider en JPEG genom att bara ändra orienteringen. Bilddatan rörs inte.
fn jpeg_utan_forlust(d: &[u8], vriden: u8, tidigare: u8) -> Option<Vec<u8>> {
    if !d.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let ny = kombinera(tidigare.clamp(1, 8), vriden);
    if let Some((s, l)) = exif_segment(d) {
        let mut ut = d.to_vec();
        satt_orientering(&mut ut[s..s + l], ny)?;
        return Some(ut);
    }
    // EXIF läggs först; finns JFIF ska det ligga kvar direkt efter starten.
    let mut plats = 2;
    if d.get(2..4) == Some(&[0xFF, 0xE0]) {
        plats += 2 + u16::from_be_bytes([*d.get(4)?, *d.get(5)?]) as usize;
    }
    let mut ut = d.get(..plats)?.to_vec();
    ut.extend(nytt_exif(ny));
    ut.extend(d.get(plats..)?);
    Some(ut)
}

const ORIENTERING: u16 = 0x0112;
const BETYG: u16 = 0x4746;
const BETYG_PROCENT: u16 = 0x4749;

/// Sätter SHORT-taggar i EXIF-segmentets första katalog. Saknas någon läggs en ny, sorterad
/// katalog sist, så att alla gamla lägen i segmentet fortfarande gäller.
fn satt_taggar(seg: &[u8], satt: &[(u16, u16)], om_saknas: &[(u16, u16)]) -> Option<Vec<u8>> {
    let mut seg = seg.to_vec();
    let t = seg.get(10..)?;
    let le = match t.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let tal16 = |v: u16| if le { v.to_le_bytes() } else { v.to_be_bytes() };
    let tal32 = |v: u32| if le { v.to_le_bytes() } else { v.to_be_bytes() };
    let las16 = |t: &[u8], i: usize| -> Option<u16> {
        let b = [*t.get(i)?, *t.get(i + 1)?];
        Some(if le { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) })
    };
    let b: [u8; 4] = t.get(4..8)?.try_into().ok()?;
    let ifd = if le { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) } as usize;
    let n = las16(t, ifd)? as usize;
    let mut poster: Vec<[u8; 12]> = (0..n).map(|i| t.get(ifd + 2 + i * 12..ifd + 14 + i * 12)?.try_into().ok()).collect::<Option<_>>()?;
    let nasta: [u8; 4] = t.get(ifd + 2 + n * 12..ifd + 6 + n * 12)?.try_into().ok()?;
    let post = |tagg: u16, v: u16| {
        let mut p = [0u8; 12];
        p[..2].copy_from_slice(&tal16(tagg));
        p[2..4].copy_from_slice(&tal16(3));
        p[4..8].copy_from_slice(&tal32(1));
        p[8..10].copy_from_slice(&tal16(v));
        p
    };
    let mut nya = false;
    for (lista, skriv_over) in [(satt, true), (om_saknas, false)] {
        for &(tagg, v) in lista {
            match poster.iter().position(|p| las16(p, 0) == Some(tagg)) {
                Some(i) if skriv_over => poster[i] = post(tagg, v),
                Some(_) => {}
                None => {
                    poster.push(post(tagg, v));
                    nya = true;
                }
            }
        }
    }
    if nya {
        poster.sort_by_key(|p| las16(p, 0));
        if (seg.len() - 10) % 2 == 1 {
            seg.push(0);
        }
        let plats = (seg.len() - 10) as u32;
        seg.extend(tal16(u16::try_from(poster.len()).ok()?));
        seg.extend(poster.concat());
        seg.extend(nasta);
        seg[14..18].copy_from_slice(&tal32(plats));
        let l = u16::try_from(seg.len() - 2).ok()?;
        seg[2..4].copy_from_slice(&l.to_be_bytes());
    } else {
        let t = &mut seg[10..];
        for (i, p) in poster.iter().enumerate() {
            t[ifd + 2 + i * 12..ifd + 14 + i * 12].copy_from_slice(p);
        }
    }
    Some(seg)
}

/// JPEG-filen med nytt betyg. Bilddatan kopieras oförändrad.
fn jpeg_med_betyg(d: &[u8], betyg: u8) -> Option<Vec<u8>> {
    if !d.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let b = betyg.min(5) as u16;
    let satt = [(BETYG, b), (BETYG_PROCENT, [0, 1, 25, 50, 75, 99][b as usize])];
    let (start, langd, seg) = match exif_segment(d) {
        Some((s, l)) => (s, l, satt_taggar(&d[s..s + l], &satt, &[])?),
        None => {
            // Tom katalog att fylla; finns JFIF ska det ligga kvar direkt efter starten.
            let mut tom = vec![0xFF, 0xE1, 0, 22];
            tom.extend(b"Exif\0\0MM\0*\0\0\0\x08\0\0\0\0\0\0");
            let mut plats = 2;
            if d.get(2..4) == Some(&[0xFF, 0xE0]) {
                plats += 2 + u16::from_be_bytes([*d.get(4)?, *d.get(5)?]) as usize;
            }
            (plats, 0, satt_taggar(&tom, &satt, &[(ORIENTERING, 1)])?)
        }
    };
    let mut ut = d.get(..start)?.to_vec();
    ut.extend(seg);
    ut.extend(d.get(start + langd..)?);
    Some(ut)
}

/// Sparar stjärnorna i filen. Ändringsdatumet behålls, så att sorteringen inte rubbas.
pub fn satt_betyg(p: &Path, betyg: u8) -> Result<(), String> {
    let d = std::fs::read(p).map_err(|e| format!("Could not read the file: {e}"))?;
    if !d.starts_with(&[0xFF, 0xD8]) {
        return Err("Ratings can only be saved in JPEG files".into());
    }
    let ny = jpeg_med_betyg(&d, betyg).ok_or("Could not write the rating into this file")?;
    let fore = std::fs::metadata(p).ok();
    if fore.as_ref().is_some_and(|m| m.permissions().readonly()) {
        return Err("The file is read-only".into());
    }
    skriv(p, &ny)?;
    if let Some(t) = fore.and_then(|m| m.modified().ok()) {
        let _ = std::fs::File::options().write(true).open(p).and_then(|f| f.set_modified(t));
    }
    Ok(())
}

/// Sparar `h` till `mal`. `kalla` är filen bilden lästes från.
pub fn spara(h: &Historik, kalla: &Path, tidigare: u8, mal: &Path, kvalitet: u8) -> Result<(), String> {
    let ext = andelse(mal);
    let ar_jpeg = matches!(ext.as_str(), "jpg" | "jpeg" | "jpe" | "jfif");
    if !kan_sparas(mal) {
        return Err(format!("Kan inte spara som .{ext}. Välj Save As och till exempel .jpg eller .png."));
    }
    let original = if ar_jpeg { std::fs::read(kalla).ok().filter(|d| d.starts_with(&[0xFF, 0xD8])) } else { None };
    let forlustfri = match (&original, h.bara_vriden()) {
        (Some(d), Some(o)) => jpeg_utan_forlust(d, o, tidigare),
        _ => None,
    };
    let data = match forlustfri {
        Some(d) => d,
        None => {
            let mut ut = koda(h.bild(), &ext, kvalitet)?;
            // Behåll kamerans uppgifter. Pixlarna är redan rättvända, så orienteringen nollställs.
            if let Some((d, (s, l))) = original.as_ref().and_then(|d| Some((d, exif_segment(d)?))) {
                let mut seg = d[s..s + l].to_vec();
                if satt_orientering(&mut seg, 1).is_some() || tidigare <= 1 {
                    ut.splice(2..2, seg);
                }
            }
            ut
        }
    };
    skriv(mal, &data)
}

/// Skriver hela filen vid sidan om och byter sedan namn, så att originalet aldrig blir halvskrivet.
fn skriv(mal: &Path, d: &[u8]) -> Result<(), String> {
    let namn = mal.file_name().ok_or("Filnamn saknas")?.to_string_lossy();
    let tmp = mal.with_file_name(format!(".{namn}.rust-vyer-tmp"));
    let r = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        std::io::Write::write_all(&mut f, d)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, mal)
    })();
    r.map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("Kunde inte spara: {e}")
    })
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::decode::las;

    fn mapp(n: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("nomacs-rs-test-{n}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn testbild() -> ColorImage {
        let px = (0..48 * 32).map(|i| Color32::from_rgb(((i % 48) * 5) as u8, ((i / 48) * 8) as u8, 60)).collect();
        ColorImage::new([48, 32], px)
    }

    fn lika(a: &ColorImage, b: &ColorImage, tal: u8) -> bool {
        a.resolution() == b.resolution()
            && a.pixels().iter().zip(b.pixels()).all(|(p, q)| (0..4).all(|k| p.to_array()[k].abs_diff(q.to_array()[k]) <= tal))
    }

    #[test]
    fn jpeg_vrids_utan_forlust() {
        let d = mapp("vrid");
        let f = d.join("a.jpg");
        std::fs::write(&f, koda(&testbild(), "jpg", 95).unwrap()).unwrap();
        let fore = std::fs::read(&f).unwrap();
        let mut visad = las(&f).unwrap();
        // Två varv i följd: första lägger till EXIF, andra ändrar det.
        for a in [Andring::RoteraMedurs, Andring::SpeglaH, Andring::RoteraMoturs] {
            let mut h = Historik::ny(visad.px.clone());
            h.andra(a);
            spara(&h, &f, visad.meta.orientering, &f, 97).unwrap();
            let ny = las(&f).unwrap();
            assert_eq!(*ny.px, **h.bild(), "{a:?}");
            visad = ny;
        }
        // Bilddatan är oförändrad byte för byte, bara EXIF har tillkommit.
        let efter = std::fs::read(&f).unwrap();
        assert_eq!(efter.len(), fore.len() + 36);
        assert!(efter.ends_with(&fore[20..]));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn omkodad_jpeg_blir_inte_dubbelvriden() {
        let d = mapp("omkod");
        let f = d.join("a.jpg");
        let ra = koda(&testbild(), "jpg", 98).unwrap();
        std::fs::write(&f, jpeg_utan_forlust(&ra, 6, 1).unwrap()).unwrap();
        let b = las(&f).unwrap();
        assert_eq!((b.px.resolution(), b.meta.orientering), ([32, 48], 6));
        let mut h = Historik::ny(b.px.clone());
        h.andra(Andring::Invertera);
        spara(&h, &f, 6, &f, 98).unwrap();
        let ny = las(&f).unwrap();
        assert_eq!(ny.meta.orientering, 1);
        assert!(lika(&ny.px, h.bild(), 14));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn sparar_alla_format() {
        let d = mapp("format");
        let mut h = Historik::ny(Arc::new(testbild()));
        h.andra(Andring::RoteraMedurs);
        for e in ["png", "bmp", "tif", "webp", "tga", "qoi", "ppm", "jpg", "gif", "ico"] {
            let f = d.join(format!("x.{e}"));
            spara(&h, Path::new("finns-inte"), 1, &f, 97).unwrap_or_else(|x| panic!("{e}: {x}"));
            // JPEG är förstörande och GIF har bara 256 färger; allt annat ska vara exakt.
            let tal = match e {
                "jpg" => 24,
                "gif" => 40,
                _ => 0,
            };
            let ny = las(&f).unwrap().px;
            let skillnad = ny
                .pixels()
                .iter()
                .zip(h.bild().pixels())
                .flat_map(|(p, q)| (0..4).map(|k| p.to_array()[k].abs_diff(q.to_array()[k])))
                .max();
            assert!(lika(&ny, h.bild(), tal), "{e}: {:?}, största skillnad {skillnad:?}", ny.resolution());
        }
        assert!(spara(&h, Path::new("x"), 1, &d.join("x.psd"), 97).is_err());
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 10, "inga tillfälliga filer kvar");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn historik() {
        let mut h = Historik::ny(Arc::new(testbild()));
        assert!(!h.andrad());
        h.andra(Andring::RoteraMedurs);
        h.andra(Andring::RoteraMoturs);
        assert_eq!((h.bara_vriden(), **h.bild() == testbild()), (Some(1), true));
        h.angra();
        assert!(h.andrad() && h.kan_gora_om());
        h.andra(Andring::Gra);
        assert!(!h.kan_gora_om() && h.bara_vriden().is_none());
        h.angra();
        h.angra();
        h.angra();
        assert!(!h.andrad());
    }

    #[test]
    fn justeringar() {
        let b = ColorImage::new([2, 1], vec![Color32::from_rgb(50, 50, 50), Color32::from_rgb(150, 150, 150)]);
        let n = Andring::Normalisera.utfor(&b);
        assert_eq!((n.pixels()[0], n.pixels()[1]), (Color32::BLACK, Color32::WHITE));
        assert_eq!(Andring::Invertera.utfor(&n).pixels()[0], Color32::WHITE);
        let enfargad = ColorImage::filled([4, 4], Color32::from_rgb(9, 9, 9));
        assert_eq!(Andring::AutoJustera.utfor(&enfargad), enfargad);
        assert_eq!(beskar(&testbild(), 40, 30, 100, 100).resolution(), [8, 2]);
        assert_eq!(skala(&testbild(), 24, 16).resolution(), [24, 16]);
    }
}

#[cfg(test)]
mod betygtest {
    use super::*;

    fn jpeg() -> Vec<u8> {
        let mut c = std::io::Cursor::new(vec![]);
        image::RgbImage::from_pixel(16, 8, image::Rgb([10, 200, 30])).write_to(&mut c, image::ImageFormat::Jpeg).unwrap();
        c.into_inner()
    }

    fn betyg_i(d: &[u8]) -> (u32, Option<u32>) {
        let e = exif::Reader::new().read_from_container(&mut std::io::Cursor::new(d)).unwrap();
        let tal = |n| e.fields().find(|f| f.tag.number() == n).and_then(|f| f.value.get_uint(0));
        (tal(BETYG).unwrap(), tal(ORIENTERING))
    }

    /// Allt från första kvantiseringstabellen: det är bilden.
    fn bilddata(d: &[u8]) -> &[u8] {
        &d[d.windows(2).rposition(|w| w == [0xFF, 0xDB]).unwrap()..]
    }

    #[test]
    fn utan_exif_och_andra_gangen() {
        let d = jpeg();
        let a = jpeg_med_betyg(&d, 3).unwrap();
        assert_eq!(betyg_i(&a), (3, Some(1)));
        assert_eq!(bilddata(&a), bilddata(&d));
        let b = jpeg_med_betyg(&a, 5).unwrap();
        assert_eq!(betyg_i(&b), (5, Some(1)));
        assert_eq!(a.len(), b.len());
        assert!(image::load_from_memory(&b).is_ok());
        // Vridning går fortfarande utan att bilden kodas om.
        let v = jpeg_utan_forlust(&b, 6, 1).unwrap();
        assert_eq!(betyg_i(&v), (5, Some(6)));
        assert_eq!(bilddata(&v), bilddata(&d));
    }

    #[test]
    fn exif_utan_betyg_behaller_ovriga_falt() {
        let d = jpeg();
        let v = jpeg_utan_forlust(&d, 6, 1).unwrap();
        let a = jpeg_med_betyg(&v, 4).unwrap();
        assert_eq!(betyg_i(&a), (4, Some(6)));
        assert_eq!(betyg_i(&jpeg_med_betyg(&a, 0).unwrap()), (0, Some(6)));
        assert_eq!(bilddata(&a), bilddata(&d));
    }

    #[test]
    fn filen_behaller_sitt_datum() {
        let m = std::env::temp_dir().join(format!("rust-vyer-betyg-{}", std::process::id()));
        std::fs::create_dir_all(&m).unwrap();
        let p = m.join("a.jpg");
        std::fs::write(&p, jpeg()).unwrap();
        let gammal = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
        std::fs::File::options().write(true).open(&p).unwrap().set_modified(gammal).unwrap();
        satt_betyg(&p, 2).unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().modified().unwrap(), gammal);
        assert_eq!(crate::decode::las(&p).unwrap().meta.betyg, 2);
        std::fs::write(m.join("b.png"), b"nej").unwrap();
        assert!(satt_betyg(&m.join("b.png"), 2).is_err());
        std::fs::remove_dir_all(&m).unwrap();
    }
}
