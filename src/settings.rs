//! Inställningar i en liten fil bredvid exe-filen (portabelt), annars i användarens profil.

use crate::folder::Sortering;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct Installningar {
    /// Vilket utseende filen är sparad med; äldre filer saknar fältet.
    #[serde(default)]
    pub utseende: u32,
    /// Tona aldrig bort knapparna ovanpå bilden.
    pub fasta_knappar: bool,
    /// Filträdet är gömt och glider fram när musen når vänsterkanten.
    pub gom_tradet: bool,
    pub statusrad: bool,
    pub utforskare: bool,
    pub utforskare_bredd: f32,
    /// Bredden är dragen för hand; annars följer den det som är utfällt.
    pub tradbredd_vald: bool,
    pub remsa: bool,
    pub metadata: bool,
    pub metadata_dock: bool,
    pub info: bool,
    pub histogram: bool,
    pub oversikt: bool,
    pub spelare: bool,
    pub dolj_allt: bool,
    pub kantutjamning: bool,
    pub rutmonster: bool,
    pub sortering: Sortering,
    pub fallande: bool,
    /// Börja om från början efter sista bilden.
    pub runt: bool,
    pub bildspel_sek: f32,
    pub jpg_kvalitet: u8,
    pub cache_mb: usize,
    pub mini_hojd: f32,
    pub galleri_storlek: f32,
    pub senaste: Vec<PathBuf>,
    pub fonster: Option<[f32; 4]>,
    pub maximerat: bool,
    pub esc_stanger: bool,
    /// Visa senast öppnade bild när programmet startas utan fil.
    pub oppna_senaste: bool,
    pub sist: Option<PathBuf>,
    /// Mappen vars lista sist visades i; med undermappar kan den ligga högre upp.
    pub sist_mapp: Option<PathBuf>,
    /// Filträdets rot. Ingen = hela datorn.
    pub trad_rot: Option<PathBuf>,
    /// Tidigare valda rötter, senaste först.
    pub trad_rotter: Vec<PathBuf>,
    /// Ta med bilderna i alla undermappar (t.ex. en mapp per dygn).
    pub undermappar: bool,
    /// Fråga GitHub vid start om det finns en nyare version.
    pub sok_uppdateringar: bool,
}

impl Default for Installningar {
    fn default() -> Self {
        Self {
            utseende: UTSEENDE,
            fasta_knappar: false,
            gom_tradet: true,
            statusrad: true,
            utforskare: false,
            utforskare_bredd: 256.0,
            tradbredd_vald: false,
            remsa: false,
            metadata: false,
            metadata_dock: false,
            info: false,
            histogram: false,
            oversikt: true,
            spelare: true,
            dolj_allt: false,
            kantutjamning: true,
            rutmonster: false,
            sortering: Sortering::Namn,
            fallande: false,
            runt: false,
            bildspel_sek: 3.0,
            jpg_kvalitet: 97,
            cache_mb: 256,
            mini_hojd: 64.0,
            galleri_storlek: 132.0,
            senaste: vec![],
            fonster: None,
            maximerat: false,
            esc_stanger: true,
            oppna_senaste: true,
            sist: None,
            sist_mapp: None,
            trad_rot: None,
            trad_rotter: vec![],
            undermappar: false,
            sok_uppdateringar: true,
        }
    }
}

const UTSEENDE: u32 = 1;

const FIL: &str = "rust-vyer.json";
/// Namn före namnbytena; läses om den nya filen saknas.
const GAMLA: [(&str, &str); 2] = [("skymt", "skymt.json"), ("nomacs-rs", "nomacs-rs.json")];

fn hemmapp() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
}

fn vagar_i(exe: Option<&Path>, hem: Option<&Path>) -> Vec<PathBuf> {
    let mut v = vec![];
    v.extend(exe.map(|d| d.join(FIL)));
    v.extend(hem.map(|d| d.join("rust-vyer").join(FIL)));
    v
}

/// Alla ställen att läsa från, i den ordning de gäller.
fn las_vagar(exe: Option<&Path>, hem: Option<&Path>) -> Vec<PathBuf> {
    let mut v = vagar_i(exe, hem);
    for (mapp, fil) in GAMLA {
        v.extend(exe.map(|d| d.join(fil)));
        v.extend(hem.map(|d| d.join(mapp).join(fil)));
    }
    v
}

fn exemapp() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf))
}

fn vagar() -> Vec<PathBuf> {
    vagar_i(exemapp().as_deref(), hemmapp().as_deref())
}

impl Installningar {
    pub fn las() -> Self {
        las_vagar(exemapp().as_deref(), hemmapp().as_deref())
            .into_iter()
            .find_map(|p| std::fs::read(p).ok())
            .and_then(|d| serde_json::from_slice(&d).ok())
            .map(Self::uppgradera)
            .unwrap_or_default()
    }

    /// Inställningar från det gamla utseendet: börja med ren bild och spelaren framme.
    fn uppgradera(mut self) -> Self {
        if self.utseende < UTSEENDE {
            self.utseende = UTSEENDE;
            self.utforskare = false;
            self.spelare = true;
            self.statusrad = false;
            self.dolj_allt = false;
        }
        self
    }

    pub fn spara(&self) {
        let Ok(d) = serde_json::to_vec_pretty(self) else { return };
        for p in vagar() {
            if let Some(m) = p.parent() {
                let _ = std::fs::create_dir_all(m);
            }
            let tmp = p.with_extension("json.tmp");
            if std::fs::write(&tmp, &d).is_ok() && std::fs::rename(&tmp, &p).is_ok() {
                return;
            }
        }
    }

    /// Bilden att visa vid start. Äldre inställningsfiler har bara listan.
    pub fn startbild(&self) -> Option<PathBuf> {
        if !self.oppna_senaste {
            return None;
        }
        self.sist.clone().or_else(|| self.senaste.first().cloned())
    }

    pub fn minns(&mut self, p: &Path) {
        self.senaste.retain(|x| x != p);
        self.senaste.insert(0, p.to_path_buf());
        self.senaste.truncate(60);
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn gammal_fil_med_saknade_falt_fungerar() {
        let i: Installningar = serde_json::from_str(r#"{"remsa":true,"okant":1}"#).unwrap();
        assert!(i.remsa && i.kantutjamning);
        assert_eq!(i.cache_mb, 256);
    }

    #[test]
    fn gammalt_utseende_uppgraderas_en_gang() {
        let i: Installningar = serde_json::from_str(r#"{"utforskare":true,"meny":true,"bildspel_sek":0.04}"#).unwrap();
        let mut i = i.uppgradera();
        assert!(!i.utforskare && i.spelare && i.bildspel_sek == 0.04);
        // Slår man på filträdet igen ska det finnas kvar.
        i.utforskare = true;
        let i: Installningar = serde_json::from_str(&serde_json::to_string(&i).unwrap()).unwrap();
        assert!(i.uppgradera().utforskare);
    }

    #[test]
    fn gamla_namn_lases_efter_det_nya() {
        let v = las_vagar(Some(Path::new("x")), Some(Path::new("h")));
        let namn: Vec<_> = v.iter().map(|p| p.file_name().unwrap().to_str().unwrap()).collect();
        assert_eq!(namn, ["rust-vyer.json", "rust-vyer.json", "skymt.json", "skymt.json", "nomacs-rs.json", "nomacs-rs.json"]);
        assert_eq!(v[3], Path::new("h").join("skymt").join("skymt.json"));
    }

    #[test]
    fn senaste_utan_dubbletter() {
        let mut i = Installningar::default();
        for n in ["a", "b", "a"] {
            i.minns(Path::new(n));
        }
        assert_eq!(i.senaste, [PathBuf::from("a"), PathBuf::from("b")]);
    }
}

#[cfg(test)]
mod test_ny_installation {
    use super::*;

    #[test]
    fn oversikt_spelare_och_statusrad_ar_pa() {
        let i = Installningar::default();
        assert!(i.spelare && i.oversikt && i.statusrad);
    }
}
