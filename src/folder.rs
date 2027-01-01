//! Listar bilder i en mapp och sorterar dem som nomacs/Utforskaren.

use crate::decode::ar_bild;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Sortering {
    Namn,
    Storlek,
    Skapad,
    Andrad,
    Slump,
}

#[derive(Clone, Debug)]
pub struct Post {
    pub path: PathBuf,
    pub namn: String,
    pub storlek: u64,
    pub andrad: SystemTime,
    pub skapad: SystemTime,
}

impl Post {
    pub fn las(path: &Path) -> Option<Self> {
        let m = std::fs::metadata(path).ok()?;
        m.is_file().then(|| Self::ny(path.to_path_buf(), &m))
    }
    fn ny(path: PathBuf, m: &std::fs::Metadata) -> Self {
        Self {
            namn: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            path,
            storlek: m.len(),
            andrad: m.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            skapad: m.created().unwrap_or(SystemTime::UNIX_EPOCH),
        }
    }
}

/// Naturlig ordning: bild2 före bild10, utan hänsyn till versaler.
pub fn naturlig(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return a.cmp(b),
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(p), Some(q)) if p.is_ascii_digit() && q.is_ascii_digit() => {
                let tal = |i: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut s = String::new();
                    while let Some(c) = i.next_if(|c| c.is_ascii_digit()) {
                        s.push(c);
                    }
                    s
                };
                let (s, t) = (tal(&mut x), tal(&mut y));
                let (s, t) = (s.trim_start_matches('0'), t.trim_start_matches('0'));
                match s.len().cmp(&t.len()).then_with(|| s.cmp(t)) {
                    Ordering::Equal => {}
                    o => return o,
                }
            }
            (Some(p), Some(q)) => {
                match p.to_lowercase().cmp(q.to_lowercase()) {
                    Ordering::Equal => {}
                    o => return o,
                }
                x.next();
                y.next();
            }
        }
    }
}

pub fn sortera(v: &mut [Post], s: Sortering, fallande: bool) {
    match s {
        Sortering::Namn => v.sort_by(|a, b| naturlig(&a.namn, &b.namn)),
        Sortering::Storlek => v.sort_by(|a, b| a.storlek.cmp(&b.storlek).then_with(|| naturlig(&a.namn, &b.namn))),
        Sortering::Skapad => v.sort_by(|a, b| a.skapad.cmp(&b.skapad).then_with(|| naturlig(&a.namn, &b.namn))),
        Sortering::Andrad => v.sort_by(|a, b| a.andrad.cmp(&b.andrad).then_with(|| naturlig(&a.namn, &b.namn))),
        Sortering::Slump => {
            use std::hash::{BuildHasher, Hash, Hasher};
            let r = std::collections::hash_map::RandomState::new();
            v.sort_by_cached_key(|p| {
                let mut h = r.build_hasher();
                p.namn.hash(&mut h);
                h.finish()
            });
        }
    }
    if fallande {
        v.reverse();
    }
    // Bilder ur flera mappar: håll ihop mapp för mapp, annars blandas dygnen.
    if s != Sortering::Slump {
        let mapp = |p: &Post| p.path.parent().map(|m| m.to_string_lossy().into_owned()).unwrap_or_default();
        v.sort_by(|a, b| {
            let o = naturlig(&mapp(a), &mapp(b));
            if fallande { o.reverse() } else { o }
        });
    }
}

/// Bilderna i mappen och i alla undermappar. Dolda mappar och länkar hoppas över.
pub fn bilder_djupt(dir: &Path) -> std::io::Result<Vec<Post>> {
    const MAX_DJUP: usize = 6;
    const MAX_BILDER: usize = 200_000;
    let mut ut = bilder(dir)?;
    let mut ko = vec![(dir.to_path_buf(), 0)];
    while let Some((m, djup)) = ko.pop() {
        let Ok(l) = std::fs::read_dir(&m) else { continue };
        for e in l.flatten() {
            let ar_mapp = e.file_type().is_ok_and(|t| t.is_dir());
            if !ar_mapp || dold(&e) || e.file_name().to_string_lossy().starts_with('.') || ut.len() >= MAX_BILDER {
                continue;
            }
            if let Ok(v) = bilder(&e.path()) {
                ut.extend(v);
            }
            if djup + 1 < MAX_DJUP {
                ko.push((e.path(), djup + 1));
            }
        }
    }
    Ok(ut)
}

/// Alla bilder i mappen. På Windows följer storlek och datum med listningen, så det blir inga extra nätanrop.
pub fn bilder(dir: &Path) -> std::io::Result<Vec<Post>> {
    Ok(std::fs::read_dir(dir)?
        .flatten()
        .filter(|e| ar_bild(Path::new(&e.file_name())))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            let m = if m.is_symlink() { std::fs::metadata(e.path()).ok()? } else { m };
            m.is_file().then(|| Post::ny(e.path(), &m))
        })
        .collect())
}

/// Undermappar och bilder till filträdet.
pub fn trad(dir: &Path) -> Vec<(PathBuf, String, bool)> {
    let Ok(l) = std::fs::read_dir(dir) else { return vec![] };
    let mut v: Vec<_> = l
        .flatten()
        .filter(|e| !dold(e))
        .filter_map(|e| {
            // Typen följer med listningen; bara länkar kostar ett anrop till.
            let ar_mapp = e.file_type().is_ok_and(|t| t.is_dir() || (t.is_symlink() && e.path().is_dir()));
            (ar_mapp || ar_bild(&e.path())).then(|| (e.path(), e.file_name().to_string_lossy().into_owned(), ar_mapp))
        })
        .collect();
    v.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| naturlig(&a.1, &b.1)));
    v
}

#[cfg(windows)]
fn dold(e: &std::fs::DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;
    // Dold eller systemfil.
    e.metadata().is_ok_and(|m| m.file_attributes() & 6 != 0)
}

#[cfg(not(windows))]
fn dold(e: &std::fs::DirEntry) -> bool {
    e.file_name().to_string_lossy().starts_with('.')
}

#[cfg(test)]
mod test_djupt {
    use super::*;

    #[test]
    fn flera_dygn_blandas_inte() {
        let d = std::env::temp_dir().join(format!("rust-vyer-test-djupt-{}", std::process::id()));
        for f in ["2026-12-02/00-00-00.jpg", "2026-12-02/00-15-00.jpg", "2026-12-01/00-15-00.jpg", "2026-12-01/00-00-00.jpg", ".dold/x.jpg"] {
            let p = d.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"x").unwrap();
        }
        let namn = |fallande| {
            let mut v = bilder_djupt(&d).unwrap();
            sortera(&mut v, Sortering::Namn, fallande);
            v.iter().map(|p| p.path.strip_prefix(&d).unwrap().to_string_lossy().replace('\\', "/")).collect::<Vec<_>>()
        };
        let mut vantat = vec!["2026-12-01/00-00-00.jpg", "2026-12-01/00-15-00.jpg", "2026-12-02/00-00-00.jpg", "2026-12-02/00-15-00.jpg"];
        assert_eq!(namn(false), vantat);
        vantat.reverse();
        assert_eq!(namn(true), vantat);
        std::fs::remove_dir_all(&d).unwrap();
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn naturlig_ordning() {
        let mut v = vec!["bild10.jpg", "Bild2.jpg", "bild1.jpg", "07-30-00.jpg", "07-05-00.jpg", "a", "bild02b.jpg"];
        v.sort_by(|a, b| naturlig(a, b));
        assert_eq!(v, ["07-05-00.jpg", "07-30-00.jpg", "a", "bild1.jpg", "Bild2.jpg", "bild02b.jpg", "bild10.jpg"]);
        assert_eq!(naturlig("99999999999999999999999", "100000000000000000000000"), Ordering::Less);
    }

    #[test]
    fn listar_bara_bilder() {
        let d = std::env::temp_dir().join(format!("nomacs-rs-test-lista-{}", std::process::id()));
        std::fs::create_dir_all(d.join("undermapp.jpg")).unwrap();
        for n in ["b.JPG", "a.png", "text.txt", "c.cr2"] {
            std::fs::write(d.join(n), b"x").unwrap();
        }
        let mut v = bilder(&d).unwrap();
        sortera(&mut v, Sortering::Namn, false);
        assert_eq!(v.iter().map(|p| p.namn.as_str()).collect::<Vec<_>>(), ["a.png", "b.JPG", "c.cr2"]);
        sortera(&mut v, Sortering::Namn, true);
        assert_eq!(v[0].namn, "c.cr2");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
