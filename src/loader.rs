//! Bakgrundstrådar: hela bilder (med förladdning av grannar) och miniatyrer (med diskcache).

use crate::decode::{self, Bild};
use crate::folder::Post;
use egui::ColorImage;
use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::SystemTime;

pub const MINI: usize = 256;

type Resultat<T> = Result<Arc<T>, String>;

#[derive(Default)]
struct Inre {
    bild_ko: VecDeque<PathBuf>,
    mini_ko: VecDeque<Post>,
    pagar: HashSet<PathBuf>,
    mini_pagar: HashSet<PathBuf>,
    bilder: HashMap<PathBuf, (Resultat<Bild>, u64)>,
    minier: HashMap<PathBuf, Resultat<ColorImage>>,
    onskade: Vec<PathBuf>,
    klocka: u64,
    budget: usize,
}

pub struct Laddare {
    inre: Mutex<Inre>,
    bild_signal: Condvar,
    mini_signal: Condvar,
    ctx: OnceLock<egui::Context>,
    cachemapp: Option<PathBuf>,
}

impl Laddare {
    pub fn starta(budget_mb: usize) -> Arc<Self> {
        let cachemapp = std::env::temp_dir().join("rust-vyer-miniatyrer");
        let l = Arc::new(Self {
            inre: Mutex::new(Inre { budget: budget_mb << 20, ..Default::default() }),
            bild_signal: Condvar::new(),
            mini_signal: Condvar::new(),
            ctx: OnceLock::new(),
            cachemapp: std::fs::create_dir_all(&cachemapp).is_ok().then_some(cachemapp),
        });
        let karnor = std::thread::available_parallelism().map_or(4, |n| n.get());
        for _ in 0..(karnor / 2).clamp(2, 4) {
            let l = l.clone();
            std::thread::spawn(move || l.bildtrad());
        }
        for _ in 0..(karnor / 2).clamp(2, 6) {
            let l = l.clone();
            std::thread::spawn(move || l.minitrad());
        }
        if let Some(d) = l.cachemapp.clone() {
            std::thread::spawn(move || stada(&d, 200 << 20));
        }
        l
    }

    pub fn satt_ctx(&self, ctx: egui::Context) {
        let _ = self.ctx.set(ctx);
    }

    fn rita_om(&self) {
        if let Some(c) = self.ctx.get() {
            c.request_repaint();
        }
    }

    /// Säger vilka bilder som behövs, viktigast först. Allt annat i kön stryks.
    pub fn onska(&self, vagar: Vec<PathBuf>) {
        let mut i = self.inre.lock().unwrap();
        if i.onskade == vagar {
            return;
        }
        i.bild_ko = vagar
            .iter()
            .filter(|p| !i.bilder.contains_key(*p) && !i.pagar.contains(*p))
            .cloned()
            .collect();
        i.onskade = vagar;
        rensa(&mut i);
        drop(i);
        self.bild_signal.notify_all();
    }

    pub fn bild(&self, p: &Path) -> Option<Resultat<Bild>> {
        let mut i = self.inre.lock().unwrap();
        i.klocka += 1;
        let k = i.klocka;
        i.bilder.get_mut(p).map(|b| {
            b.1 = k;
            b.0.clone()
        })
    }

    /// Glöm en fil (ändrad, sparad eller borttagen).
    pub fn glom(&self, p: &Path) {
        let mut i = self.inre.lock().unwrap();
        i.bilder.remove(p);
        i.minier.remove(p);
        i.onskade.clear();
    }

    pub fn mini(&self, post: &Post) -> Option<Resultat<ColorImage>> {
        let mut i = self.inre.lock().unwrap();
        if let Some(m) = i.minier.get(&post.path) {
            return Some(m.clone());
        }
        if i.mini_pagar.insert(post.path.clone()) {
            // Sist begärd först: det som syns nu är viktigast.
            i.mini_ko.push_front(post.clone());
            while i.mini_ko.len() > 400 {
                if let Some(b) = i.mini_ko.pop_back() {
                    i.mini_pagar.remove(&b.path);
                }
            }
            drop(i);
            self.mini_signal.notify_one();
        }
        None
    }

    fn bildtrad(&self) {
        loop {
            let p = {
                let mut i = self.inre.lock().unwrap();
                loop {
                    if let Some(p) = i.bild_ko.pop_front() {
                        i.pagar.insert(p.clone());
                        break p;
                    }
                    i = self.bild_signal.wait(i).unwrap();
                }
            };
            let r = decode::las(&p).map(Arc::new);
            let mut i = self.inre.lock().unwrap();
            i.klocka += 1;
            let k = i.klocka;
            i.pagar.remove(&p);
            i.bilder.insert(p, (r, k));
            rensa(&mut i);
            drop(i);
            self.rita_om();
        }
    }

    fn minitrad(&self) {
        loop {
            let post = {
                let mut i = self.inre.lock().unwrap();
                loop {
                    if let Some(p) = i.mini_ko.pop_front() {
                        break p;
                    }
                    i = self.mini_signal.wait(i).unwrap();
                }
            };
            let fardig = {
                let i = self.inre.lock().unwrap();
                i.bilder.get(&post.path).and_then(|b| b.0.as_ref().ok().cloned())
            };
            let r = self.gor_mini(&post, fardig).map(Arc::new);
            let mut i = self.inre.lock().unwrap();
            i.mini_pagar.remove(&post.path);
            // ~150 kB styck: 3000 miniatyrer är högst ungefär 450 MB, börja om innan dess.
            if i.minier.len() > 1500 {
                i.minier.clear();
            }
            i.minier.insert(post.path, r);
            drop(i);
            self.rita_om();
        }
    }

    fn gor_mini(&self, post: &Post, fardig: Option<Arc<Bild>>) -> Result<ColorImage, String> {
        let fil = self.cachemapp.as_ref().map(|d| d.join(nyckel(post)));
        if let Some(b) = fil.as_ref().and_then(|f| std::fs::read(f).ok()) {
            if let Ok(b) = image::load_from_memory(&b) {
                let b = b.into_rgba8();
                return Ok(ColorImage::from_rgba_unmultiplied([b.width() as usize, b.height() as usize], b.as_raw()));
            }
        }
        let m = match fardig {
            Some(b) => decode::forminska(&b.px, MINI),
            None => decode::forminska(&decode::las(&post.path)?.px, MINI),
        };
        if let Some(f) = fil {
            // Skriv till tillfälligt namn först, så att en avbruten skrivning aldrig läses.
            let tmp = f.with_extension(format!("{:?}.tmp", std::thread::current().id()).replace(['(', ')'], ""));
            if std::fs::write(&tmp, koda_mini(&m)).is_ok() && std::fs::rename(&tmp, &f).is_err() {
                let _ = std::fs::remove_file(&tmp);
            }
        }
        Ok(m)
    }
}

/// Släng de bilder som inte används, äldst först, tills minnesbudgeten håller.
fn rensa(i: &mut Inre) {
    let mut summa: usize = i.bilder.values().map(|b| b.0.as_ref().map_or(0, |b| b.bytes())).sum();
    while summa > i.budget {
        let bort = i
            .bilder
            .iter()
            .filter(|(p, _)| !i.onskade.contains(p))
            .min_by_key(|(_, b)| b.1)
            .map(|(p, _)| p.clone())
            // Räcker inte det: offra den minst viktiga grannen, men aldrig bilden som visas.
            .or_else(|| i.onskade.iter().skip(1).rev().find(|p| i.bilder.contains_key(*p)).cloned());
        let Some(p) = bort else { break };
        if let Some((Ok(b), _)) = i.bilder.remove(&p) {
            summa -= b.bytes();
        }
    }
}

fn nyckel(p: &Post) -> String {
    let mut h = DefaultHasher::new();
    p.path.hash(&mut h);
    let a = h.finish();
    p.storlek.hash(&mut h);
    p.andrad.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_nanos()).hash(&mut h);
    format!("{a:016x}{:016x}.mini", h.finish())
}

fn koda_mini(m: &ColorImage) -> Vec<u8> {
    let mut c = std::io::Cursor::new(vec![]);
    let (w, h) = (m.resolution()[0] as u32, m.resolution()[1] as u32);
    if m.pixels().iter().all(|p| p.a() == 255) {
        let rgb: Vec<u8> = m.pixels().iter().flat_map(|p| [p.r(), p.g(), p.b()]).collect();
        let k = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut c, 88);
        let _ = image::ImageEncoder::write_image(k, &rgb, w, h, image::ExtendedColorType::Rgb8);
    } else {
        let px: Vec<u8> = m.pixels().iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
        let k = image::codecs::png::PngEncoder::new(&mut c);
        let _ = image::ImageEncoder::write_image(k, &px, w, h, image::ExtendedColorType::Rgba8);
    }
    c.into_inner()
}

/// Håller miniatyrcachen under taket. Rör bara programmets egna .mini-filer.
fn stada(d: &Path, tak: u64) {
    let Ok(l) = std::fs::read_dir(d) else { return };
    let mut v: Vec<_> = l
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "mini"))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some((m.modified().ok()?, m.len(), e.path()))
        })
        .collect();
    let mut summa: u64 = v.iter().map(|x| x.1).sum();
    v.sort();
    for (_, n, p) in v {
        if summa <= tak {
            break;
        }
        if std::fs::remove_file(p).is_ok() {
            summa -= n;
        }
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use std::time::{Duration, Instant};

    fn vanta<T>(mut f: impl FnMut() -> Option<T>) -> T {
        let t = Instant::now();
        loop {
            if let Some(v) = f() {
                return v;
            }
            assert!(t.elapsed() < Duration::from_secs(20), "tog för lång tid");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn laddar_forladdar_och_haller_budget() {
        let d = std::env::temp_dir().join(format!("nomacs-rs-test-ladda-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let v: Vec<PathBuf> = (0..6)
            .map(|i| {
                let p = d.join(format!("{i}.png"));
                image::RgbImage::from_pixel(512, 512, image::Rgb([i as u8, 0, 0])).save(&p).unwrap();
                p
            })
            .collect();
        // 1 MB per bild, plats för 3.
        let l = Laddare::starta(3);
        l.onska(v[0..3].to_vec());
        for (i, p) in v[0..3].iter().enumerate() {
            assert_eq!(vanta(|| l.bild(p)).unwrap().px.pixels()[0].r(), i as u8);
        }
        l.onska(v[3..6].to_vec());
        for p in &v[3..6] {
            vanta(|| l.bild(p)).unwrap();
        }
        let summa: usize = l.inre.lock().unwrap().bilder.values().map(|b| b.0.as_ref().unwrap().bytes()).sum();
        assert!(summa <= 3 << 20, "{summa}");
        assert!(l.bild(&v[3]).is_some(), "bilden som visas får aldrig slängas");

        let post = Post::las(&v[5]).unwrap();
        let m = vanta(|| l.mini(&post)).unwrap();
        assert_eq!(m.resolution(), [256, 256]);
        let cache = l.cachemapp.as_ref().unwrap().join(nyckel(&post));
        assert!(cache.exists());
        std::fs::remove_file(cache).unwrap();

        std::fs::write(d.join("trasig.jpg"), b"nej").unwrap();
        l.onska(vec![d.join("trasig.jpg"), d.join("saknas.jpg")]);
        assert!(vanta(|| l.bild(&d.join("trasig.jpg"))).is_err());
        assert!(vanta(|| l.bild(&d.join("saknas.jpg"))).is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
