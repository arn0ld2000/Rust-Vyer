//! Alla kommandon med namn och kortkommandon från nomacs.

use crate::edit::Andring;
use crate::folder::Sortering;
use egui::{Event, Key, Modifiers};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kmd {
    Oppna,
    OppnaMapp,
    VisaIUtforskaren,
    Spara,
    SparaSom,
    BytNamn,
    Senaste,
    Sortera(Sortering),
    Stigande,
    Fallande,
    GaTill,
    Filtrera,
    LasOm,
    Foregaende,
    Nasta,
    Hopp(i32),
    Forsta,
    Sista,
    NyttFonster,
    Avsluta,
    KopieraFil,
    KopieraBild,
    KlistraIn,
    TaBort,
    Andra(Andring),
    Angra,
    GorOm,
    Kortkommandon,
    Installningar,
    Beskar,
    AndraStorlek,
    Helskarm,
    NyFlik,
    StangFlik,
    NastaFlik,
    ForraFliken,
    Aterstall,
    Zoom100,
    ZoomaIn,
    ZoomaUt,
    Panorera(i8, i8),
    Rutmonster,
    Kantutjamning,
    Bildspel,
    Karta,
    FastaKnappar,
    Undermappar,
    NastaDag,
    ForraDag,
    SammaKlockslag,
    VisaStatus,
    VisaUtforskare,
    VisaMetadataDock,
    VisaMetadata,
    VisaRemsa,
    VisaGalleri,
    VisaOversikt,
    VisaSpelare,
    VisaInfo,
    VisaHistogram,
    /// Stjärnor 0..=5 på den visade bilden.
    Betyg(u8),
    DoljAllt,
    Om,
    Esc,
}

use Kmd::*;

const C: Modifiers = Modifiers::COMMAND;
const S: Modifiers = Modifiers::SHIFT;
const CS: Modifiers = Modifiers { shift: true, ..Modifiers::COMMAND };
const A: Modifiers = Modifiers::ALT;
const N: Modifiers = Modifiers::NONE;

/// Första raden för ett kommando är den som visas i menyn.
pub const TANGENTER: &[(Kmd, Modifiers, Key)] = &[
    (Oppna, C, Key::O),
    (OppnaMapp, CS, Key::O),
    (Spara, C, Key::S),
    (SparaSom, CS, Key::S),
    (BytNamn, N, Key::F2),
    (Senaste, C, Key::H),
    (GaTill, C, Key::G),
    (Filtrera, C, Key::F),
    (LasOm, N, Key::F5),
    (Foregaende, N, Key::ArrowLeft),
    (Nasta, N, Key::ArrowRight),
    (Hopp(-10), N, Key::PageUp),
    (Hopp(10), N, Key::PageDown),
    (Forsta, N, Key::Home),
    (Sista, N, Key::End),
    (NyttFonster, C, Key::N),
    (TaBort, N, Key::Delete),
    (KopieraBild, CS, Key::C),
    (KlistraIn, N, Key::Insert),
    (Andra(Andring::RoteraMedurs), N, Key::R),
    (Andra(Andring::RoteraMoturs), S, Key::R),
    (Angra, C, Key::Z),
    (GorOm, C, Key::Y),
    (GorOm, CS, Key::Z),
    (Kortkommandon, C, Key::K),
    (NastaDag, A, Key::ArrowRight),
    (ForraDag, A, Key::ArrowLeft),
    (SammaKlockslag, A, Key::T),
    (Installningar, CS, Key::P),
    (Beskar, N, Key::C),
    (AndraStorlek, C, Key::R),
    (Helskarm, N, Key::F11),
    (NyFlik, C, Key::T),
    (StangFlik, C, Key::W),
    (NastaFlik, C, Key::Tab),
    (ForraFliken, CS, Key::Tab),
    (Aterstall, C, Key::Num0),
    (Zoom100, C, Key::Num1),
    (ZoomaIn, N, Key::Plus),
    (ZoomaIn, N, Key::ArrowUp),
    (ZoomaIn, C, Key::Plus),
    (ZoomaIn, S, Key::Plus),
    (ZoomaIn, N, Key::Equals),
    (ZoomaUt, N, Key::Minus),
    (ZoomaUt, N, Key::ArrowDown),
    (ZoomaUt, C, Key::Minus),
    (Panorera(1, 0), C, Key::ArrowLeft),
    (Panorera(-1, 0), C, Key::ArrowRight),
    (Panorera(0, 1), C, Key::ArrowUp),
    (Panorera(0, -1), C, Key::ArrowDown),
    (Rutmonster, N, Key::B),
    (Kantutjamning, N, Key::A),
    (Bildspel, N, Key::Space),
    (FastaKnappar, C, Key::B),
    (VisaStatus, C, Key::I),
    (VisaUtforskare, N, Key::E),
    (VisaMetadataDock, A, Key::M),
    (VisaMetadata, N, Key::M),
    (VisaRemsa, N, Key::T),
    (VisaGalleri, S, Key::T),
    (VisaOversikt, N, Key::O),
    (VisaSpelare, N, Key::P),
    (VisaInfo, N, Key::I),
    (VisaHistogram, N, Key::H),
    (DoljAllt, N, Key::F),
    (Betyg(0), N, Key::Num0),
    (Betyg(1), N, Key::Num1),
    (Betyg(2), N, Key::Num2),
    (Betyg(3), N, Key::Num3),
    (Betyg(4), N, Key::Num4),
    (Betyg(5), N, Key::Num5),
    (Om, N, Key::F1),
    (Esc, N, Key::Escape),
];

impl Kmd {
    pub fn namn(self) -> &'static str {
        match self {
            Oppna => "Open",
            OppnaMapp => "Open Directory",
            VisaIUtforskaren => "Show in Explorer",
            Spara => "Save",
            SparaSom => "Save As",
            BytNamn => "Rename",
            Senaste => "Recent Files",
            Sortera(Sortering::Namn) => "by Filename",
            Sortera(Sortering::Storlek) => "by File Size",
            Sortera(Sortering::Skapad) => "by Date Created",
            Sortera(Sortering::Andrad) => "by Date Modified",
            Sortera(Sortering::Slump) => "Random",
            Stigande => "Ascending",
            Fallande => "Descending",
            GaTill => "Go To",
            Filtrera => "Find & Filter",
            LasOm => "Reload File",
            Foregaende => "Previous File",
            Nasta => "Next File",
            Hopp(n) if n < 0 => "Skip 10 Back",
            Hopp(_) => "Skip 10 Forward",
            Forsta => "First File",
            Sista => "Last File",
            NyttFonster => "Start New Instance",
            Avsluta => "Exit",
            KopieraFil => "Copy",
            KopieraBild => "Copy Buffer",
            KlistraIn => "Paste",
            TaBort => "Delete",
            Andra(a) => match a {
                Andring::RoteraMedurs => "90° Clockwise",
                Andring::RoteraMoturs => "90° Counter Clockwise",
                Andring::Rotera180 => "180°",
                Andring::SpeglaH => "Flip Horizontal",
                Andring::SpeglaV => "Flip Vertical",
                Andring::Gra => "Grayscale",
                Andring::Invertera => "Invert",
                Andring::Normalisera => "Normalize",
                Andring::AutoJustera => "Auto Adjust",
            },
            Angra => "Undo",
            GorOm => "Redo",
            Kortkommandon => "Keyboard Shortcuts",
            Installningar => "Settings",
            Beskar => "Crop Image",
            AndraStorlek => "Resize Image",
            Helskarm => "Fullscreen",
            NyFlik => "New Tab",
            StangFlik => "Close Tab",
            NastaFlik => "Next Tab",
            ForraFliken => "Previous Tab",
            Aterstall => "Zoom to Fit",
            Zoom100 => "Show 100%",
            ZoomaIn => "Zoom In",
            ZoomaUt => "Zoom Out",
            Panorera(..) => "Pan",
            Rutmonster => "Transparency Pattern",
            Kantutjamning => "Anti Aliasing",
            Bildspel => "Toggle Slideshow",
            Karta => "Show GPS Coordinates",
            Undermappar => "All Subfolders",
            NastaDag => "Next Day",
            ForraDag => "Previous Day",
            SammaKlockslag => "Same Time Every Day",
            FastaKnappar => "Always Show Buttons",
            VisaStatus => "Statusbar",
            VisaUtforskare => "File Explorer",
            VisaMetadataDock => "Metadata Info",
            VisaMetadata => "Metadata Ribbon",
            VisaRemsa => "Thumbnails",
            VisaGalleri => "Thumbnail Preview",
            VisaOversikt => "Overview",
            VisaSpelare => "Player",
            VisaInfo => "File Info",
            VisaHistogram => "Histogram",
            DoljAllt => "Hide All Panels",
            Betyg(0) => "No Rating",
            Betyg(1) => "1 Star",
            Betyg(2) => "2 Stars",
            Betyg(3) => "3 Stars",
            Betyg(4) => "4 Stars",
            Betyg(_) => "5 Stars",
            Om => "About Rust-Vyer",
            Esc => "Close",
        }
    }

    pub fn tangent(self) -> String {
        if self == KopieraFil {
            return "Ctrl+C".into();
        }
        TANGENTER.iter().find(|t| t.0 == self).map_or(String::new(), |t| tangentnamn(t.1, t.2))
    }
}

pub fn tangentnamn(m: Modifiers, k: Key) -> String {
    let mut s = String::new();
    for (pa, n) in [(m.command, "Ctrl+"), (m.alt, "Alt+"), (m.shift, "Shift+")] {
        if pa {
            s += n;
        }
    }
    s + match k {
        Key::ArrowLeft => "Left",
        Key::ArrowRight => "Right",
        Key::ArrowUp => "Up",
        Key::ArrowDown => "Down",
        Key::Plus => "+",
        Key::Minus => "-",
        Key::Escape => "Esc",
        Key::Delete => "Del",
        Key::PageUp => "PgUp",
        Key::PageDown => "PgDown",
        k => k.name(),
    }
}

/// Kommandon för tangenterna som tryckts sedan förra rutan, i ordning.
pub fn fran_tangenter(ev: &[Event]) -> Vec<Kmd> {
    let mut ut = vec![];
    for e in ev {
        match e {
            Event::Copy => ut.push(KopieraFil),
            // Ctrl+V fångas av egui; släppet kommer alltid fram.
            Event::Key { key: Key::V, pressed: false, modifiers, .. } if modifiers.command && !modifiers.alt => {
                ut.push(KlistraIn);
            }
            Event::Key { key, pressed: true, modifiers: m, repeat, .. } => {
                let t = TANGENTER.iter().find(|(_, tm, tk)| {
                    tk == key && tm.command == m.command && tm.shift == m.shift && tm.alt == m.alt
                });
                if let Some(&(k, ..)) = t {
                    // Hållen tangent upprepas bara där det är meningsfullt.
                    let upprepas = matches!(k, Nasta | Foregaende | Hopp(_) | ZoomaIn | ZoomaUt | Panorera(..) | Angra | GorOm | NastaDag | ForraDag);
                    if !repeat || upprepas {
                        ut.push(k);
                    }
                }
            }
            _ => {}
        }
    }
    ut
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn inga_krockande_tangenter() {
        for (i, a) in TANGENTER.iter().enumerate() {
            for b in &TANGENTER[i + 1..] {
                assert!(!(a.1 == b.1 && a.2 == b.2), "{:?} och {:?}", a.0, b.0);
            }
        }
    }

    fn tryck(key: Key, m: Modifiers, repeat: bool) -> Event {
        Event::Key { key, physical_key: None, pressed: true, repeat, modifiers: m }
    }

    #[test]
    fn tolkning() {
        let ctrl = Modifiers { ctrl: true, command: true, ..Default::default() };
        assert_eq!(fran_tangenter(&[tryck(Key::ArrowRight, N, true)]), [Nasta]);
        assert_eq!(fran_tangenter(&[tryck(Key::R, S, false)]), [Andra(Andring::RoteraMoturs)]);
        assert_eq!(fran_tangenter(&[tryck(Key::R, N, true)]), []);
        assert_eq!(fran_tangenter(&[tryck(Key::R, ctrl, false)]), [AndraStorlek]);
        assert_eq!(Kmd::SparaSom.tangent(), "Ctrl+Shift+S");
    }
}

#[cfg(test)]
mod dagtest {
    use super::*;

    #[test]
    fn alt_pil_upprepas() {
        let e = Event::Key { key: Key::ArrowRight, physical_key: None, pressed: true, repeat: true, modifiers: Modifiers::ALT };
        assert!(matches!(fran_tangenter(&[e])[..], [NastaDag]));
    }
}
