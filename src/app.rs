//! Programmets tillstånd och kommandon. Utseendet ligger i `ram.rs` och `bildyta.rs`.

use crate::decode::{Bild, ar_bild};
use crate::edit::{self, Historik};
use crate::bevaka::Bevakare;
use crate::uppdatera;
use crate::folder::{self, Post, Sortering};
use crate::fonster::Fonster;
use crate::kommando::{Kmd, fran_tangenter};
use crate::loader::Laddare;
use crate::settings::Installningar;
use crate::tema::{self, Ikoner};
use crate::vy::{self, Vy};
use egui::{ColorImage, Context, Pos2, Rect, TextureHandle, TextureId, TextureOptions, Vec2, ViewportCommand, vec2};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{self, AtomicBool};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

pub type Gren = Vec<(PathBuf, String, bool)>;

enum Handelse {
    Mapp { flik: u64, mapp: PathBuf, djupt: bool, r: Result<Vec<Post>, String> },
    Gren(PathBuf, Gren),
    Rotter(Vec<(PathBuf, String)>),
    Senaste(Vec<Post>),
    NyVersion(uppdatera::Ny),
    Uppdaterad(PathBuf, Result<(), String>),
    Koll(Result<Option<uppdatera::Ny>, String>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lage {
    Bild,
    Galleri,
    Senaste,
}

pub struct Flik {
    pub id: u64,
    pub lage: Lage,
    pub mapp: Option<PathBuf>,
    pub alla: Vec<Post>,
    /// Det som visas efter filtrering.
    pub poster: Vec<Post>,
    pub idx: usize,
    /// Bilden som ska visas.
    pub vag: Option<PathBuf>,
    /// Bilden som faktiskt visas (den förra ligger kvar tills nästa är klar).
    pub visad: Option<(PathBuf, Arc<Bild>)>,
    pub fel: Option<String>,
    pub hist: Option<Historik>,
    pub vy: Vy,
    pub filter: String,
    /// Samma klockslag varje dag: en bild per dagmapp, närmast detta antal sekunder efter midnatt.
    pub klockslag: Option<u32>,
    framat: bool,
    ruta: (usize, Instant),
    pub rulla: bool,
}

impl Flik {
    fn ny(id: u64, lage: Lage) -> Self {
        Self {
            id,
            lage,
            mapp: None,
            alla: vec![],
            poster: vec![],
            idx: 0,
            vag: None,
            visad: None,
            fel: None,
            hist: None,
            vy: Vy::default(),
            filter: String::new(),
            klockslag: None,
            framat: true,
            ruta: (0, Instant::now()),
            rulla: true,
        }
    }

    pub fn namn(&self) -> String {
        match self.lage {
            Lage::Senaste => "Recent Files".into(),
            Lage::Galleri => self.mapp.as_ref().map(|m| filnamn(m)).unwrap_or_default(),
            Lage::Bild => self.vag.as_ref().map(|m| filnamn(m)).unwrap_or_else(|| "New Tab".into()),
        }
    }

    pub fn andrad(&self) -> bool {
        self.hist.as_ref().is_some_and(|h| h.andrad())
    }

    /// Pixlarna som visas just nu, med redigeringar och animering.
    pub fn px(&self) -> Option<Arc<ColorImage>> {
        if let Some(h) = &self.hist {
            return Some(h.bild().clone());
        }
        let b = &self.visad.as_ref()?.1;
        Some(b.rutor.get(self.ruta.0).map_or(&b.px, |r| &r.0).clone())
    }

    fn filtrera(&mut self) {
        let f = self.filter.to_lowercase();
        self.poster = if f.is_empty() {
            self.alla.clone()
        } else {
            self.alla.iter().filter(|p| p.namn.to_lowercase().contains(&f)).cloned().collect()
        };
        if let Some(t) = self.klockslag {
            self.poster = en_per_dag(&self.poster, t);
        }
        if let Some(v) = &self.vag {
            if let Some(i) = self.poster.iter().position(|p| samma(&p.path, v)) {
                self.idx = i;
            }
        }
        self.idx = self.idx.min(self.poster.len().saturating_sub(1));
        self.rulla = true;
    }
}

/// Klockslaget ur ett namn som "09-15-00.jpg", i sekunder efter midnatt.
pub fn klockslag(namn: &str) -> Option<u32> {
    let mut d = namn.get(..8)?.split('-').map(|x| x.parse::<u32>().ok().filter(|_| x.len() == 2));
    let (t, m, s) = (d.next()??, d.next()??, d.next()??);
    (t < 24 && m < 60 && s < 60).then_some(t * 3600 + m * 60 + s)
}

/// Var nästa mapps bilder börjar. Listan har varje mapps bilder i följd.
pub fn gruppslut(v: &[Post], start: usize) -> usize {
    let mapp = v[start].path.parent();
    start + v[start..].iter().take_while(|p| p.path.parent() == mapp).count()
}

/// Bilden närmast klockslaget i varje mapp. Mappar utan någon inom en timme hoppas över.
fn en_per_dag(v: &[Post], mal: u32) -> Vec<Post> {
    let mut ut = vec![];
    let mut start = 0;
    while start < v.len() {
        let slut = gruppslut(v, start);
        let basta = v[start..slut]
            .iter()
            .filter_map(|p| Some((klockslag(&p.namn)?.abs_diff(mal), p)))
            .min_by_key(|x| x.0);
        if let Some((_, p)) = basta.filter(|x| x.0 <= 3600) {
            ut.push(p.clone());
        }
        start = slut;
    }
    ut
}

pub fn filnamn(p: &Path) -> String {
    p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned())
}

/// Samma fil? Windows skiljer inte på stora och små bokstäver.
pub fn samma(a: &Path, b: &Path) -> bool {
    a == b || cfg!(windows) && a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}

#[derive(Clone)]
pub enum Atgard {
    GaTill(usize),
    Oppna(PathBuf),
    StangFlik(usize),
    LasOm,
    Avsluta,
}

pub enum Dialog {
    Osparat(Atgard),
    SkrivOver,
    TaBort { vag: PathBuf, for_alltid: bool },
    BytNamn { vag: PathBuf, text: String },
    GaTill(usize),
    Filter(String),
    Storlek { w: usize, h: usize, las: bool, orig: [usize; 2] },
    Installningar,
    Kortkommandon,
    Om,
}

pub struct Textur {
    kalla: Arc<ColorImage>,
    opt: TextureOptions,
    delning: usize,
    pub delar: Vec<(Rect, TextureHandle)>,
}

#[derive(Default)]
pub struct Trad {
    pub oppna: HashSet<PathBuf>,
    pub barn: HashMap<PathBuf, Option<Gren>>,
    pub rotter: Vec<(PathBuf, String)>,
    pub rulla_till: Option<PathBuf>,
    /// Piltangenterna styr trädet (senaste klicket var där).
    pub fokus: bool,
    /// Markerad mapp; markerade filer är samma som den visade bilden.
    pub markor: Option<PathBuf>,
    /// Rad som ska rullas fram om den inte syns.
    pub visa_rad: Option<PathBuf>,
    pub rullat: f32,
}

pub type Rad<'a> = (usize, &'a Path, &'a str, bool);

impl Trad {
    /// Grenar att läsa om från disk (bara under `under`, om angiven). Stängda grenar glöms.
    pub fn att_lasa_om(&mut self, under: Option<&Path>) -> Vec<PathBuf> {
        let oppna = &self.oppna;
        let inom = |p: &Path| under.is_none_or(|u| p.starts_with(u));
        self.barn.retain(|p, g| g.is_none() || oppna.contains(p) || !inom(p));
        self.barn.iter().filter(|(p, g)| g.is_some() && inom(p)).map(|(p, _)| p.clone()).collect()
    }

    /// Synliga rader uppifrån och ned. Med `rot` visas bara den mappen.
    pub fn rader<'a>(&'a self, rot: Option<(&'a Path, &'a str)>) -> Vec<Rad<'a>> {
        fn lagg<'a>(t: &'a Trad, p: &'a Path, n: &'a str, mapp: bool, djup: usize, ut: &mut Vec<Rad<'a>>) {
            ut.push((djup, p, n, mapp));
            if mapp && t.oppna.contains(p) {
                if let Some(Some(b)) = t.barn.get(p) {
                    for (q, n, m) in b {
                        lagg(t, q, n, *m, djup + 1, ut);
                    }
                }
            }
        }
        let mut ut = vec![];
        match rot {
            Some((p, n)) => lagg(self, p, n, true, 0, &mut ut),
            None => {
                for (p, n) in &self.rotter {
                    lagg(self, p, n, true, 0, &mut ut);
                }
            }
        }
        ut
    }
}

/// Namnet på en vald rot i filträdet.
pub fn rotetikett(p: &Path) -> String {
    p.file_name().map_or_else(|| rotnamn(p), |n| n.to_string_lossy().into_owned())
}

/// Panelerna ovanpå bilden. I helskärm börjar alla avstängda, som i nomacs.
#[derive(Default, Clone, Copy)]
pub struct Paneler {
    pub remsa: bool,
    pub metadata: bool,
    pub info: bool,
    pub histogram: bool,
    pub oversikt: bool,
    pub spelare: bool,
}

pub struct App {
    pub inst: Installningar,
    pub hel: Paneler,
    pub ladd: Arc<Laddare>,
    pub ikoner: Ikoner,
    pub flikar: Vec<Flik>,
    pub aktiv: usize,
    nasta_id: u64,
    pub senaste: Vec<Post>,
    tex: Option<Textur>,
    minier: HashMap<PathBuf, (TextureHandle, Vec2, u64)>,
    varv: u64,
    pub trad: Trad,
    pub dialog: Option<Dialog>,
    pub dialog_ny: bool,
    pub besked: Option<(String, Instant)>,
    pub helskarm: bool,
    pub bildspel: Option<Instant>,
    /// Beskärning pågår; hörnen i bildpunkter när en ruta är dragen.
    pub beskar: Option<Option<(Pos2, Pos2)>>,
    pub yta: Rect,
    pub remsa_x: f32,
    tx: Sender<Handelse>,
    rx: Receiver<Handelse>,
    titel: String,
    /// Listningar som pågår: (flik, med undermappar).
    listar: HashSet<(u64, bool, PathBuf)>,
    /// Bildytans storlek att ge fönstret när det får bildens form.
    pub passa: Option<Vec2>,
    passad: bool,
    /// Musens senaste läge, även sedan den lämnat fönstret.
    pub trad_mus: Option<(Pos2, Instant)>,
    /// Det gömda filträdet: framme nu, hållet framme med E, och när musen sist var där.
    pub trad_oppen: bool,
    pub trad_hall: bool,
    pub trad_sist: Instant,
    gom_forra: bool,
    fokus: bool,
    /// Bevakningen av den visade mappen: (flik, med undermappar, mapp).
    bevakning: Option<((u64, bool, PathBuf), Bevakare)>,
    /// Mappen har ändrats och ska läsas om.
    andrad_mapp: Arc<AtomicBool>,
    /// Flik vars omläsning kom från bevakningen: då ska vyn inte flytta sig.
    tyst: Option<u64>,
    far_stanga: bool,
    /// Nyare version på GitHub, och om den hämtas just nu.
    pub uppdatering: Option<(uppdatera::Ny, bool)>,
    /// Svaret på "Check for updates" i About-rutan.
    pub koll: Option<String>,
    /// Svävande knappar: musens senaste läge, när den rördes och var knapparna ligger.
    pub mus_sist: Option<Pos2>,
    pub ror: Instant,
    pub kontrollytor: Vec<Rect>,
    /// Filträdets yta när det syns; hjulet där hör till trädet, inte till bilden.
    pub trad_yta: Option<Rect>,
    /// Samma sak för informationspanelen.
    pub info_yta: Option<Rect>,
    /// Zoomen efter Ctrl+0/1, tills fönstret har fått sin nya storlek.
    pub zoom_efter: Option<(Kmd, Instant)>,
    /// Spelaren är framme, och när musen sist var där.
    pub spelare_framme: bool,
    pub spelare_sist: Instant,
    fonster: Option<Fonster>,
    pub max_tex: usize,
    pub yta_ppp: f32,
    pub hjulrest: f32,
    pub galleri_kolumner: usize,
    pub galleri_rullat: f32,
}

impl App {
    pub fn ny(ctx: &Context, inst: Installningar, ladd: Arc<Laddare>, vagar: Vec<PathBuf>, fonster: Option<Fonster>) -> Self {
        tema::satt_upp(ctx);
        ladd.satt_ctx(ctx.clone());
        let (tx, rx) = channel();
        let mut a = Self {
            gom_forra: inst.gom_tradet,
            inst,
            hel: Paneler { spelare: true, ..Default::default() },
            ladd,
            ikoner: Ikoner::default(),
            flikar: vec![],
            aktiv: 0,
            nasta_id: 0,
            senaste: vec![],
            tex: None,
            minier: HashMap::new(),
            varv: 0,
            trad: Trad::default(),
            dialog: None,
            dialog_ny: false,
            besked: None,
            helskarm: false,
            bildspel: None,
            beskar: None,
            yta: Rect::ZERO,
            remsa_x: 0.0,
            tx,
            rx,
            titel: String::new(),
            listar: HashSet::new(),
            passa: None,
            passad: false,
            trad_mus: None,
            trad_oppen: false,
            trad_hall: false,
            trad_sist: Instant::now(),
            fokus: true,
            bevakning: None,
            andrad_mapp: Arc::default(),
            tyst: None,
            far_stanga: false,
            uppdatering: None,
            koll: None,
            mus_sist: None,
            ror: Instant::now(),
            kontrollytor: vec![],
            trad_yta: None,
            info_yta: None,
            zoom_efter: None,
            spelare_framme: false,
            spelare_sist: Instant::now(),
            fonster,
            max_tex: 8192,
            yta_ppp: 1.0,
            hjulrest: 0.0,
            galleri_kolumner: 1,
            galleri_rullat: 0.0,
        };
        a.bakgrund(ctx, || Handelse::Rotter(rotter()));
        // Testerna ska inte gå ut på nätet.
        if a.inst.sok_uppdateringar && !cfg!(test) {
            let (tx, ctx) = (a.tx.clone(), ctx.clone());
            std::thread::spawn(move || {
                if let Ok(exe) = std::env::current_exe() {
                    uppdatera::stada(&exe);
                }
                if let Ok(Some(ny)) = uppdatera::sok() {
                    let _ = tx.send(Handelse::NyVersion(ny));
                    ctx.request_repaint();
                }
            });
        }
        if let Some(r) = a.inst.trad_rot.clone() {
            a.oppna_gren(ctx, &r);
        }
        for v in &vagar {
            a.ny_flik(ctx, Lage::Bild);
            a.oppna(ctx, v);
        }
        // Utan fil på kommandoraden: fortsätt där man var.
        if vagar.is_empty() {
            if let Some(p) = a.inst.startbild() {
                a.ny_flik(ctx, Lage::Bild);
                let mapp = a.inst.sist_mapp.clone().filter(|m| a.inst.undermappar && p.starts_with(m));
                a.visa_fil(ctx, p);
                if let Some(m) = mapp {
                    a.flik_mut().mapp = Some(m);
                    a.lista(ctx);
                }
            }
        }
        if a.flikar.is_empty() {
            a.ny_flik(ctx, Lage::Senaste);
        }
        a.aktiv = 0;
        a
    }

    fn bakgrund(&self, ctx: &Context, f: impl FnOnce() -> Handelse + Send + 'static) {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(f());
            ctx.request_repaint();
        });
    }

    pub fn flik(&self) -> &Flik {
        &self.flikar[self.aktiv]
    }
    pub fn flik_mut(&mut self) -> &mut Flik {
        &mut self.flikar[self.aktiv]
    }

    pub fn saga(&mut self, s: impl Into<String>) {
        self.besked = Some((s.into(), Instant::now()));
    }

    pub fn paneler(&self) -> Paneler {
        if self.helskarm {
            return self.hel;
        }
        if self.inst.dolj_allt {
            return Paneler::default();
        }
        let i = &self.inst;
        Paneler {
            remsa: i.remsa,
            metadata: i.metadata,
            info: i.info,
            histogram: i.histogram,
            oversikt: i.oversikt,
            spelare: i.spelare,
        }
    }

    pub fn fraga(&mut self, d: Dialog) {
        self.dialog = Some(d);
        self.dialog_ny = true;
    }

    // ---- flikar och mappar ----

    pub fn ny_flik(&mut self, ctx: &Context, l: Lage) {
        self.nasta_id += 1;
        self.flikar.push(Flik::ny(self.nasta_id, l));
        self.aktiv = self.flikar.len() - 1;
        if l == Lage::Senaste {
            self.las_senaste(ctx);
        }
    }

    fn las_senaste(&self, ctx: &Context) {
        let v = self.inst.senaste.clone();
        self.bakgrund(ctx, move || {
            // Var fil för sig: en NAS som sover ska inte hålla upp resten.
            let t: Vec<_> = v.into_iter().map(|p| std::thread::spawn(move || Post::las(&p))).collect();
            Handelse::Senaste(t.into_iter().filter_map(|t| t.join().ok()?).collect())
        });
    }

    pub fn oppna(&mut self, ctx: &Context, p: &Path) {
        if self.flik().andrad() {
            self.fraga(Dialog::Osparat(Atgard::Oppna(p.to_path_buf())));
            return;
        }
        let p = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
        if p.is_dir() {
            self.oppna_mapp(ctx, &p);
            return;
        }
        if self.passad {
            self.passa = Some(self.yta.size());
        }
        self.visa_fil(ctx, p);
    }

    /// Som `oppna` för en känd fil: inga väntande anrop mot disk eller nät här.
    fn visa_fil(&mut self, ctx: &Context, p: PathBuf) {
        if !ar_bild(&p) {
            self.saga(format!("{} is not a supported image", filnamn(&p)));
        }
        self.trad.markor = None;
        self.inst.minns(&p);
        let f = self.flik_mut();
        f.lage = Lage::Bild;
        f.hist = None;
        f.vag = Some(p.clone());
        self.onska();
        if let Some(m) = p.parent() {
            // Med undermappar får listan för mappen ovanför ligga kvar.
            let i_listan = self.inst.undermappar && self.flik().mapp.as_deref().is_some_and(|x| p.starts_with(x));
            if i_listan || self.flik().mapp.as_deref().is_some_and(|x| samma(x, m)) {
                self.flik_mut().filtrera();
            } else {
                let f = self.flik_mut();
                f.alla.clear();
                f.poster.clear();
                f.filter.clear();
                f.mapp = Some(m.to_path_buf());
                self.lista(ctx);
            }
            self.visa_i_trad(ctx, m);
        }
    }

    pub fn oppna_mapp(&mut self, ctx: &Context, p: &Path) {
        if self.flik().andrad() {
            self.fraga(Dialog::Osparat(Atgard::Oppna(p.to_path_buf())));
            return;
        }
        self.trad.markor = Some(p.to_path_buf());
        let id = self.flik().id;
        let forra = self.flik().vag.clone().filter(|v| v.starts_with(p));
        *self.flik_mut() = Flik { mapp: Some(p.to_path_buf()), vag: forra, ..Flik::ny(id, Lage::Galleri) };
        self.lista(ctx);
        self.visa_i_trad(ctx, p);
    }

    pub fn vaxla_undermappar(&mut self, ctx: &Context) {
        // En markerad mapp i filträdet: visa den med alla undermappar.
        let markerad = self.trad.markor.clone().filter(|m| self.flik().mapp.as_ref() != Some(m) && m.is_dir());
        if let Some(m) = markerad {
            self.inst.undermappar = true;
            self.inst.spara();
            self.oppna_mapp(ctx, &m);
            return;
        }
        self.inst.undermappar = !self.inst.undermappar;
        // Utan undermappar finns bara en dag; klockslaget skulle lämna en enda bild.
        self.flik_mut().klockslag = None;
        self.inst.spara();
        self.lista(ctx);
    }

    fn lista(&mut self, ctx: &Context) {
        let (flik, Some(mapp)) = (self.flik().id, self.flik().mapp.clone()) else { return };
        let (s, f, djupt) = (self.inst.sortering, self.inst.fallande, self.inst.undermappar);
        self.listar.insert((flik, djupt, mapp.clone()));
        self.bakgrund(ctx, move || {
            let lasta = if djupt { folder::bilder_djupt(&mapp) } else { folder::bilder(&mapp) };
            let r = lasta
                .map(|mut v| {
                    folder::sortera(&mut v, s, f);
                    v
                })
                .map_err(|e| format!("{}: {e}", mapp.display()));
            Handelse::Mapp { flik, mapp, djupt, r }
        });
    }

    /// Följer den visade mappen, så att nya bilder syns direkt.
    fn bevaka(&mut self, ctx: &Context) {
        let f = self.flik();
        let vill = f.mapp.clone().map(|m| (f.id, self.inst.undermappar, m));
        if self.bevakning.as_ref().map(|b| &b.0) != vill.as_ref() {
            // Vid flikbyte kan mappen ha ändrats medan ingen tittade.
            let bytt_flik = self.bevakning.as_ref().is_some_and(|b| b.0.0 != f.id) && !f.alla.is_empty();
            self.andrad_mapp = Arc::new(AtomicBool::new(bytt_flik));
            self.bevakning = vill.map(|v| {
                let (andrad, ctx) = (self.andrad_mapp.clone(), ctx.clone());
                let b = Bevakare::ny(v.2.clone(), v.1, move || {
                    andrad.store(true, atomic::Ordering::Relaxed);
                    ctx.request_repaint();
                });
                (v, b)
            });
        }
        // Pågår en listning väntar omläsningen tills den är klar.
        if !self.listas() && self.andrad_mapp.swap(false, atomic::Ordering::Relaxed) {
            self.tyst = Some(self.flik().id);
            if let Some(m) = self.flik().mapp.clone() {
                self.uppdatera_trad(ctx, Some(&m));
            }
            self.lista(ctx);
        }
    }

    fn visa_i_trad(&mut self, ctx: &Context, m: &Path) {
        let mut led: Vec<PathBuf> = m.ancestors().map(Path::to_path_buf).collect();
        // Med vald rot behöver inget ovanför den läsas.
        if let Some(r) = &self.inst.trad_rot {
            match led.iter().position(|l| samma(l, r)) {
                Some(i) => led.truncate(i + 1),
                None => return,
            }
        }
        if let Some(rot) = led.last().filter(|_| self.inst.trad_rot.is_none()) {
            if !self.trad.rotter.iter().any(|r| samma(&r.0, rot)) {
                self.trad.rotter.push((rot.clone(), rotnamn(rot)));
            }
        }
        for l in led {
            self.oppna_gren(ctx, &l);
        }
        self.trad.rulla_till = Some(m.to_path_buf());
    }

    /// Byter mellan hela datorn (`None`) och en enda mapp i filträdet.
    pub fn satt_tradrot(&mut self, ctx: &Context, p: Option<PathBuf>) {
        self.inst.trad_rot = p.clone();
        self.trad.markor = None;
        self.trad.rulla_till = None;
        if let Some(p) = p {
            self.inst.trad_rotter.retain(|x| !samma(x, &p));
            self.inst.trad_rotter.insert(0, p.clone());
            self.inst.trad_rotter.truncate(8);
            self.oppna_gren(ctx, &p);
            if !self.vald().is_some_and(|v| v.starts_with(&p)) {
                self.trad.markor = Some(p);
                self.trad.fokus = true;
            }
        }
        if let Some(m) = self.flik().mapp.clone() {
            self.visa_i_trad(ctx, &m);
        }
        self.inst.spara();
    }

    pub fn valj_tradrot(&mut self, ctx: &Context) {
        let mut d = self.fildialog();
        if let Some(m) = self.inst.trad_rot.as_ref().or(self.flik().mapp.as_ref()) {
            d = d.set_directory(m);
        }
        if let Some(p) = d.pick_folder() {
            self.satt_tradrot(ctx, Some(p));
        }
    }

    /// Piltangent eller Enter när filträdet har fokus. Sant om trädet tog hand om den.
    fn tradtangent(&mut self, ctx: &Context, tangent: egui::Key) -> bool {
        use egui::Key;
        let namn = self.inst.trad_rot.as_deref().map(rotetikett).unwrap_or_default();
        let rot = self.inst.trad_rot.as_deref().map(|p| (p, namn.as_str()));
        let rader: Vec<(usize, PathBuf, bool)> =
            self.trad.rader(rot).into_iter().map(|r| (r.0, r.1.to_path_buf(), r.3)).collect();
        let Some(vald) = self.trad.markor.clone().or_else(|| self.vald()).or_else(|| self.flik().mapp.clone()) else {
            return false;
        };
        let Some(i) = rader.iter().position(|r| samma(&r.1, &vald)) else { return false };
        let (djup, vag, mapp) = rader[i].clone();
        let mal = match tangent {
            Key::ArrowUp => i.checked_sub(1),
            Key::ArrowDown => (i + 1 < rader.len()).then_some(i + 1),
            // På en mapp fäller höger och vänster ut och in; på en fil byter de bild.
            Key::ArrowRight if mapp => {
                if !self.trad.oppna.contains(&vag) {
                    self.oppna_gren(ctx, &vag);
                    return true;
                }
                rader.get(i + 1).filter(|r| r.0 > djup).map(|_| i + 1)
            }
            Key::ArrowLeft if mapp => {
                if self.trad.oppna.remove(&vag) {
                    return true;
                }
                rader[..i].iter().rposition(|r| r.0 < djup)
            }
            Key::Enter if mapp => {
                self.oppna_mapp(ctx, &vag);
                self.trad.rulla_till = None;
                self.trad.visa_rad = Some(vag);
                return true;
            }
            _ => return false,
        };
        let Some((_, ny, ny_mapp)) = mal.map(|j| rader[j].clone()) else { return true };
        if ny_mapp {
            self.trad.markor = Some(ny.clone());
        } else {
            self.trad.markor = None;
            match self.flik().poster.iter().position(|p| samma(&p.path, &ny)) {
                Some(j) => self.ga_till(j),
                None => self.oppna(ctx, &ny),
            }
        }
        self.trad.rulla_till = None;
        self.trad.visa_rad = Some(ny);
        true
    }

    pub fn oppna_gren(&mut self, ctx: &Context, p: &Path) {
        self.trad.oppna.insert(p.to_path_buf());
        if !self.trad.barn.contains_key(p) {
            self.trad.barn.insert(p.to_path_buf(), None);
            self.las_gren(ctx, p.to_path_buf());
        }
    }

    fn las_gren(&self, ctx: &Context, p: PathBuf) {
        self.bakgrund(ctx, move || {
            let v = folder::trad(&p);
            Handelse::Gren(p, v)
        });
    }

    /// Filträdet följer disken. Den gamla grenen syns tills den nya är läst.
    fn uppdatera_trad(&mut self, ctx: &Context, under: Option<&Path>) {
        for p in self.trad.att_lasa_om(under) {
            self.las_gren(ctx, p);
        }
    }

    pub fn sok_uppdatering(&mut self, ctx: &Context) {
        self.koll = Some("Checking…".into());
        self.bakgrund(ctx, || Handelse::Koll(uppdatera::sok()));
    }

    pub fn uppdatera(&mut self, ctx: &Context, ny: uppdatera::Ny) {
        // Sökvägen hämtas före bytet; efteråt ligger den nya filen där.
        let Ok(exe) = std::env::current_exe() else { return };
        self.uppdatering = Some((ny.clone(), true));
        self.bakgrund(ctx, move || {
            let r = uppdatera::installera(&ny, &exe);
            Handelse::Uppdaterad(exe, r)
        });
    }

    fn uppdaterad(&mut self, ctx: &Context, exe: PathBuf, r: Result<(), String>) {
        let text = match r {
            Err(e) => {
                if let Some((_, hamtar)) = &mut self.uppdatering {
                    *hamtar = false;
                }
                format!("Update failed: {e}")
            }
            // Med osparade ändringar startas inget om; nästa start blir den nya versionen.
            Ok(()) if self.flikar.iter().any(|f| f.andrad()) => {
                self.uppdatering = None;
                "Updated. Restart the program when you have saved.".into()
            }
            Ok(()) => {
                self.uppdatering = None;
                crate::starta_om_efterat(exe);
                self.avsluta(ctx);
                return;
            }
        };
        self.besked = Some((text, Instant::now()));
    }

    fn ta_emot(&mut self, ctx: &Context) {
        while let Ok(h) = self.rx.try_recv() {
            match h {
                Handelse::Rotter(v) => {
                    let extra: Vec<_> = self.trad.rotter.drain(..).filter(|r| !v.iter().any(|x| samma(&x.0, &r.0))).collect();
                    self.trad.rotter = v;
                    self.trad.rotter.extend(extra);
                }
                Handelse::Gren(p, v) => {
                    self.trad.barn.insert(p, Some(v));
                }
                Handelse::Senaste(v) => self.senaste = v,
                Handelse::NyVersion(ny) => self.uppdatering = Some((ny, false)),
                Handelse::Uppdaterad(exe, r) => self.uppdaterad(ctx, exe, r),
                Handelse::Koll(r) => {
                    self.koll = match r {
                        Ok(Some(ny)) => {
                            // En pågående hämtning får vara ifred.
                            if !self.uppdatering.as_ref().is_some_and(|u| u.1) {
                                self.uppdatering = Some((ny, false));
                            }
                            None
                        }
                        Ok(None) => Some("You have the latest version.".into()),
                        Err(e) => Some(format!("Could not check: {e}")),
                    };
                }
                Handelse::Mapp { flik, mapp, djupt, r } => {
                    self.listar.remove(&(flik, djupt, mapp.clone()));
                    if djupt != self.inst.undermappar {
                        continue;
                    }
                    let tyst = self.tyst.take_if(|t| *t == flik).is_some();
                    let Some(f) = self.flikar.iter_mut().find(|f| f.id == flik) else { continue };
                    if f.mapp.as_ref() != Some(&mapp) {
                        continue;
                    }
                    match r {
                        Ok(mut v) => {
                            f.fel = None;
                            if tyst && self.inst.sortering == Sortering::Slump {
                                // Blanda inte om när en ny bild kommer; nya läggs sist.
                                let plats: HashMap<_, _> = f.alla.iter().enumerate().map(|(i, p)| (&p.path, i)).collect();
                                v.sort_by_key(|p| plats.get(&p.path).copied().unwrap_or(usize::MAX));
                            }
                            let gamla: HashMap<_, _> = f.alla.iter().map(|p| (&p.path, (p.storlek, p.andrad))).collect();
                            for p in &v {
                                if gamla.get(&p.path).is_some_and(|g| *g != (p.storlek, p.andrad)) {
                                    self.ladd.glom(&p.path);
                                    self.minier.remove(&p.path);
                                    if f.vag.as_ref() == Some(&p.path) && !f.hist.as_ref().is_some_and(|h| h.andrad()) {
                                        f.visad = None;
                                        f.hist = None;
                                    }
                                }
                            }
                            let forsta = f.alla.is_empty();
                            let rulla = f.rulla;
                            // I galleriet: håll markeringen på samma bild även när listan förskjuts.
                            if f.lage == Lage::Galleri && !forsta {
                                f.vag = f.poster.get(f.idx).map(|p| p.path.clone());
                            }
                            f.alla = v;
                            f.filtrera();
                            if tyst && !forsta {
                                f.rulla = rulla;
                            }
                            // Markeringen är satt; glöm bilden så att pilarna sedan får flytta den fritt.
                            if f.lage == Lage::Galleri {
                                f.vag = None;
                            }
                            if f.vag.is_none() && f.lage == Lage::Bild {
                                f.vag = f.poster.first().map(|p| p.path.clone());
                            }
                        }
                        Err(e) => {
                            f.fel = Some(e.clone());
                            self.besked = Some((e, Instant::now()));
                        }
                    }
                    self.onska();
                }
            }
        }
    }

    /// Beställer aktuell bild och dess grannar.
    fn onska(&self) {
        let f = self.flik();
        if f.lage != Lage::Bild {
            return;
        }
        let Some(v) = &f.vag else { return };
        let mut ut = vec![v.clone()];
        if f.poster.get(f.idx).is_some_and(|p| samma(&p.path, v)) {
            if self.bildspel.is_some() {
                let storlek = f.visad.as_ref().map_or(8 << 20, |x| x.1.bytes()).max(1);
                let fler = ((self.inst.cache_mb << 20) / storlek).saturating_sub(2).min(24);
                ut.extend((1..=fler).map(|d| f.poster[(f.idx + d) % f.poster.len()].path.clone()));
            }
            ut.extend(
                vy::grannar(f.idx, f.poster.len(), f.framat, self.inst.runt)[1..]
                    .iter()
                    .map(|&i| f.poster[i].path.clone())
                    .filter(|p| !ut.contains(p))
                    .collect::<Vec<_>>(),
            );
        }
        self.ladd.onska(ut);
    }

    /// Byter till den önskade bilden så fort den är avkodad.
    fn hamta_bild(&mut self) {
        let aktiv = self.aktiv;
        let f = &mut self.flikar[aktiv];
        let Some(v) = f.vag.clone().filter(|_| f.lage == Lage::Bild) else { return };
        if f.visad.as_ref().is_some_and(|x| x.0 == v) || f.fel.is_some() && f.visad.is_none() && f.poster.is_empty() {
            return;
        }
        match self.ladd.bild(&v) {
            Some(Ok(b)) => {
                // Behåll zoomen om nästa bild är lika stor, som nomacs gör.
                if f.visad.as_ref().is_none_or(|x| x.1.px.resolution() != b.px.resolution()) {
                    f.vy = Vy::default();
                }
                f.ruta = (0, Instant::now());
                f.visad = Some((v, b));
                f.hist = None;
                f.fel = None;
                self.beskar = None;
            }
            Some(Err(e)) => {
                f.visad = None;
                f.hist = None;
                f.fel = Some(e);
            }
            None => self.onska(),
        }
    }

    pub fn ga_till(&mut self, i: usize) {
        if self.flik().andrad() {
            self.fraga(Dialog::Osparat(Atgard::GaTill(i)));
            return;
        }
        self.trad.markor = None;
        let f = self.flik_mut();
        let Some(p) = f.poster.get(i) else { return };
        f.vag = Some(p.path.clone());
        f.framat = i >= f.idx;
        f.idx = i;
        f.fel = None;
        f.hist = None;
        f.rulla = true;
        f.lage = Lage::Bild;
        self.remsa_x = 0.0;
        self.onska();
    }

    /// Har listan bilder från mer än en mapp?
    pub fn flera_dagar(&self) -> bool {
        let a = &self.flik().alla;
        // Slumpad ordning blandar dagarna.
        if self.inst.sortering == Sortering::Slump {
            return false;
        }
        a.first().zip(a.last()).is_some_and(|(x, y)| x.path.parent() != y.path.parent())
    }

    /// Till nästa eller förra mappen, till bilden närmast samma klockslag.
    fn hoppa_dag(&mut self, d: i32) {
        let f = self.flik();
        if f.poster.is_empty() {
            return;
        }
        let v = &f.poster;
        let nu = klockslag(&v[f.idx].namn);
        let mut start = 0;
        while gruppslut(v, start) <= f.idx {
            start = gruppslut(v, start);
        }
        let ny = if d > 0 {
            Some(gruppslut(v, start)).filter(|&i| i < v.len())
        } else {
            start.checked_sub(1).map(|sista| {
                let mapp = v[sista].path.parent();
                sista - v[..sista].iter().rev().take_while(|p| p.path.parent() == mapp).count()
            })
        };
        let Some(ny) = ny else {
            self.saga(if d > 0 { "No later day" } else { "No earlier day" });
            return;
        };
        let i = nu
            .and_then(|t| (ny..gruppslut(v, ny)).min_by_key(|&i| klockslag(&v[i].namn).map_or(u32::MAX, |k| k.abs_diff(t))))
            .unwrap_or(ny);
        self.ga_till(i);
    }

    fn vaxla_klockslag(&mut self) {
        let f = self.flik();
        let ny = if f.klockslag.is_some() {
            None
        } else {
            let t = f.poster.get(f.idx).and_then(|p| klockslag(&p.namn));
            if t.is_none() {
                self.saga("File names need a time, like 09-00-00.jpg");
                return;
            }
            t
        };
        let f = self.flik_mut();
        f.klockslag = ny;
        f.filtrera();
        let vag = f.poster.get(f.idx).map(|p| p.path.clone());
        if f.lage == Lage::Bild && vag.is_some() {
            f.vag = vag;
        }
        let text = match ny {
            Some(t) => format!("Every day at {:02}:{:02}: {} pictures", t / 3600, t / 60 % 60, f.poster.len()),
            None => "All pictures".into(),
        };
        self.saga(text);
        self.onska();
    }

    fn stega(&mut self, d: i32) {
        let f = self.flik();
        let n = f.poster.len() as i64;
        if n == 0 {
            return;
        }
        let mut j = f.idx as i64 + d as i64;
        if !(0..n).contains(&j) {
            if self.inst.runt {
                j = j.rem_euclid(n);
            } else {
                j = j.clamp(0, n - 1);
                if j == f.idx as i64 {
                    self.saga(if d > 0 { "You have reached the end" } else { "You have reached the beginning" });
                    return;
                }
            }
        }
        self.ga_till(j as usize);
    }

    pub fn stang_flik(&mut self, ctx: &Context, i: usize) {
        if self.flikar[i].andrad() {
            self.aktiv = i;
            self.fraga(Dialog::Osparat(Atgard::StangFlik(i)));
            return;
        }
        self.flikar.remove(i);
        if self.flikar.is_empty() {
            self.ny_flik(ctx, Lage::Senaste);
        } else if self.aktiv > i || self.aktiv >= self.flikar.len() {
            self.aktiv -= 1;
        }
        self.onska();
    }

    pub fn byt_flik(&mut self, i: usize) {
        self.aktiv = i;
        self.beskar = None;
        self.bildspel = None;
        self.onska();
    }

    pub fn utfor(&mut self, ctx: &Context, a: Atgard) {
        self.flik_mut().hist = None;
        match a {
            Atgard::GaTill(i) => self.ga_till(i),
            Atgard::Oppna(p) => self.oppna(ctx, &p),
            Atgard::StangFlik(i) => self.stang_flik(ctx, i),
            Atgard::LasOm => self.kor(ctx, Kmd::LasOm),
            Atgard::Avsluta => self.avsluta(ctx),
        }
    }

    pub fn avsluta(&mut self, ctx: &Context) {
        if let Some(i) = self.flikar.iter().position(|f| f.andrad()) {
            self.aktiv = i;
            self.fraga(Dialog::Osparat(Atgard::Avsluta));
            return;
        }
        self.far_stanga = true;
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }

    // ---- spara och ändra filer ----

    /// Sparar den visade bilden. Returnerar om det lyckades.
    pub fn spara_till(&mut self, ctx: &Context, mal: &Path) -> bool {
        let Some((kalla, b)) = self.flik().visad.clone() else { return false };
        let ny = Historik::ny(b.px.clone());
        let h = self.flik().hist.as_ref().unwrap_or(&ny);
        match edit::spara(h, &kalla, b.meta.orientering, mal, self.inst.jpg_kvalitet) {
            Ok(()) => {
                self.ladd.glom(mal);
                self.minier.remove(mal);
                self.saga(format!("Saved {}", filnamn(mal)));
                let f = self.flik_mut();
                f.hist = None;
                f.vag = Some(mal.to_path_buf());
                // Den sparade bilden läses om; den gamla syns tills dess.
                if let Some(v) = &mut f.visad {
                    v.0 = PathBuf::new();
                }
                let mapp = mal.parent().map(Path::to_path_buf);
                if f.mapp != mapp {
                    f.mapp = mapp;
                    f.alla.clear();
                    f.poster.clear();
                }
                self.lista(ctx);
                self.onska();
                true
            }
            Err(e) => {
                self.saga(e);
                false
            }
        }
    }

    /// Filruta som ägs av huvudfönstret: den hamnar överst och fönstret kan inte ändras medan den är öppen.
    fn fildialog(&self) -> rfd::FileDialog {
        let d = rfd::FileDialog::new();
        match &self.fonster {
            Some(f) => d.set_parent(f),
            None => d,
        }
    }

    pub fn spara_som(&mut self, ctx: &Context) -> bool {
        let Some((v, _)) = self.flik().visad.clone() else { return false };
        let namn = if edit::kan_sparas(&v) { filnamn(&v) } else { filnamn(&v.with_extension("jpg")) };
        let mut d = self.fildialog()
            .set_file_name(namn)
            .add_filter("JPEG", &["jpg", "jpeg"])
            .add_filter("PNG", &["png"])
            .add_filter("WebP", &["webp"])
            .add_filter("TIFF", &["tif", "tiff"])
            .add_filter("Bitmap", &["bmp"])
            .add_filter("All files", &["*"]);
        if let Some(m) = v.parent() {
            d = d.set_directory(m);
        }
        d.save_file().is_some_and(|p| self.spara_till(ctx, &p))
    }

    pub fn ta_bort(&mut self, ctx: &Context, vag: &Path, for_alltid: bool) {
        let r = if for_alltid {
            std::fs::remove_file(vag).map_err(|e| e.to_string())
        } else {
            trash::delete(vag).map_err(|e| e.to_string())
        };
        if let Err(e) = r {
            self.saga(format!("Could not delete: {e}"));
            return;
        }
        self.ladd.glom(vag);
        self.saga(format!("Deleted {}", filnamn(vag)));
        let f = self.flik_mut();
        f.hist = None;
        f.alla.retain(|p| p.path != vag);
        let i = f.idx;
        f.vag = None;
        f.filtrera();
        if f.poster.is_empty() {
            f.visad = None;
            f.lage = Lage::Galleri;
        } else if f.lage == Lage::Bild {
            let i = i.min(f.poster.len() - 1);
            self.ga_till(i);
        }
        self.lista(ctx);
    }

    pub fn byt_namn(&mut self, ctx: &Context, vag: &Path, namn: &str) {
        let namn = namn.trim();
        if namn.is_empty() || namn.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) {
            self.saga("Invalid file name");
            return;
        }
        let ny = vag.with_file_name(namn);
        if ny == vag {
            return;
        }
        if ny.exists() && !samma(&ny, vag) {
            self.saga(format!("{namn} already exists"));
            return;
        }
        match std::fs::rename(vag, &ny) {
            Ok(()) => {
                self.ladd.glom(vag);
                let f = self.flik_mut();
                if let Some(v) = &mut f.visad {
                    v.0 = ny.clone();
                }
                f.vag = Some(ny);
                self.lista(ctx);
            }
            Err(e) => self.saga(format!("Could not rename: {e}")),
        }
    }

    fn klistra_in(&mut self, ctx: &Context) {
        let Ok(mut c) = arboard::Clipboard::new() else { return };
        if let Some(p) = c.get().file_list().ok().and_then(|v| v.into_iter().next()) {
            self.oppna(ctx, &p);
            return;
        }
        let Ok(b) = c.get_image() else {
            self.saga("Clipboard has no image");
            return;
        };
        let d = std::env::temp_dir().join("rust-vyer-pasted");
        let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_millis());
        let p = d.join(format!("pasted-{ms}.png"));
        let r = std::fs::create_dir_all(&d).map_err(|e| e.to_string()).and_then(|()| {
            image::save_buffer(&p, &b.bytes, b.width as u32, b.height as u32, image::ExtendedColorType::Rgba8)
                .map_err(|e| e.to_string())
        });
        match r {
            Ok(()) => {
                self.ny_flik(ctx, Lage::Bild);
                self.oppna(ctx, &p);
            }
            Err(e) => self.saga(format!("Could not paste: {e}")),
        }
    }

    fn kopiera_bild(&mut self) {
        let Some(px) = self.flik().px() else { return };
        let [width, height] = px.resolution();
        let bytes: Vec<u8> = px.pixels().iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
        let r = arboard::Clipboard::new()
            .and_then(|mut c| c.set_image(arboard::ImageData { width, height, bytes: bytes.into() }));
        self.saga(if r.is_ok() { "Image copied" } else { "Could not copy" });
    }

    // ---- kommandon ----

    /// Filen som kommandon gäller: bilden, eller den markerade miniatyren.
    pub fn vald(&self) -> Option<PathBuf> {
        let f = self.flik();
        match f.lage {
            Lage::Bild => f.vag.clone(),
            Lage::Galleri => f.poster.get(f.idx).map(|p| p.path.clone()),
            Lage::Senaste => None,
        }
    }

    fn bildmatt(&self) -> Option<Vec2> {
        let ppp = self.yta_ppp;
        self.flik().px().map(|p| vec2(p.width() as f32, p.height() as f32) / ppp)
    }

    /// Listas mappen i den aktiva fliken fortfarande?
    pub fn listas(&self) -> bool {
        let f = self.flik();
        let djupt = self.inst.undermappar;
        f.mapp.as_ref().is_some_and(|m| self.listar.contains(&(f.id, djupt, m.clone())))
    }

    /// Ger fönstret bildens form, så att inga mörka kanter syns. Gör det vid start,
    /// när en fil öppnas och när en panel tas fram eller göms; aldrig vid bläddring.
    fn passa_fonstret(&mut self, ctx: &Context) {
        let Some(px) = self.flik().px().filter(|_| self.flik().lage == Lage::Bild) else { return };
        // Vänta tills den önskade bilden är den som visas.
        if self.flik().visad.as_ref().map(|v| &v.0) != self.flik().vag.as_ref() {
            return;
        }
        let Some(mal) = self.passa.take().or_else(|| (!self.passad).then(|| self.yta.size())) else { return };
        self.passad = true;
        let fast = self.helskarm || ctx.input(|i| i.viewport().maximized == Some(true));
        let Some(f) = self.fonster.as_ref().filter(|_| !fast) else { return };
        let form = px.width() as f32 / px.height().max(1) as f32;
        let ppp = ctx.pixels_per_point();
        // Allt som inte är bildyta: filträd, flikar och statusrad.
        let runt = ctx.content_rect().size() - self.yta.size();
        // Behåll ungefär samma yta, så att fönstret inte krymper av att formen byts.
        let bredd = (mal.x * mal.y * form).sqrt();
        f.ge_form([bredd * ppp, bredd / form * ppp], [runt.x * ppp, runt.y * ppp]);
        ctx.request_repaint();
    }

    /// Ger fönstret plats för hela bilden: Ctrl+1 i verklig storlek, Ctrl+0 så stort
    /// skärmen tillåter. Helskärm och maximerat fönster rörs inte.
    fn vax_till_bilden(&mut self, ctx: &Context, k: Kmd) {
        let fast = self.helskarm || ctx.input(|i| i.viewport().maximized == Some(true));
        let Some(px) = self.flik().px().filter(|_| !fast && self.flik().lage == Lage::Bild) else { return };
        let mut mal = vec2(px.width() as f32, px.height() as f32) / ctx.pixels_per_point();
        if k == Kmd::Aterstall {
            mal *= 100.0;
            // Även en liten bild fyller då det större fönstret.
            self.flikar[self.aktiv].vy.fyll = true;
        } else {
            // Mindre än så får knapparna inte plats.
            mal *= (480.0 / mal.x).max(1.0);
        }
        self.passa = Some(mal);
        self.zoom_efter = Some((k, Instant::now()));
        ctx.request_repaint_after(Duration::from_millis(350));
    }

    fn betygsatt(&mut self, n: u8) {
        let Some((v, b)) = self.flik().visad.clone() else { return };
        // Samma betyg igen: rör inte filen.
        if n == b.meta.betyg {
            return;
        }
        if let Err(e) = edit::satt_betyg(&v, n) {
            self.saga(e);
            return;
        }
        let mut meta = b.meta.clone();
        meta.betyg = n;
        let ny = Bild { px: b.px.clone(), rutor: b.rutor.clone(), meta, histogram: b.histogram.clone() };
        self.flik_mut().visad = Some((v.clone(), Arc::new(ny)));
        self.ladd.glom(&v);
        self.saga(if n == 0 { "Rating removed".to_string() } else { format!("Rating: {n} of 5") });
    }

    pub fn zooma(&mut self, f: f32, vid: Option<Pos2>) {
        let (Some(b), y) = (self.bildmatt(), self.yta) else { return };
        self.flik_mut().vy.zooma(f, vid, b, y, 1.0);
        self.visa_zoom();
    }

    pub fn zoom_procent(&self) -> f32 {
        self.bildmatt().map_or(100.0, |b| self.flik().vy.skala(b, self.yta) * 100.0)
    }

    pub fn satt_filter(&mut self, t: &str) {
        let f = self.flik_mut();
        f.filter = t.to_string();
        f.filtrera();
    }

    /// Efter filtrering: hoppa till första träffen om den visade bilden sorterats bort.
    pub fn visa_filtrerade(&mut self) {
        let f = self.flik();
        let kvar = f.poster.iter().any(|p| f.vag.as_ref().is_some_and(|v| samma(&p.path, v)));
        if f.lage == Lage::Bild && !kvar && !f.poster.is_empty() {
            self.ga_till(0);
        }
    }

    pub fn visa_zoom(&mut self) {
        if self.bildmatt().is_some() {
            let s = self.zoom_procent();
            self.saga(if s < 10.0 { format!("{s:.1}%") } else { format!("{s:.0}%") });
        }
    }

    pub fn kor(&mut self, ctx: &Context, k: Kmd) {
        use Kmd::*;
        let hel = self.helskarm;
        macro_rules! vaxla {
            ($f:ident) => {{
                if hel {
                    self.hel.$f ^= true;
                } else {
                    // Att slå på en panel visar den även om allt var dolt.
                    self.inst.$f = !self.inst.$f || self.inst.dolj_allt;
                    self.inst.dolj_allt = false;
                }
            }};
        }
        let i_bild = self.flik().lage == Lage::Bild;
        match k {
            Oppna => {
                let alla: Vec<&str> = [crate::decode::VANLIGA, crate::decode::RAW].concat();
                let mut d = self.fildialog().add_filter("Images", &alla).add_filter("All files", &["*"]);
                if let Some(m) = &self.flik().mapp {
                    d = d.set_directory(m);
                }
                if let Some(p) = d.pick_file() {
                    self.oppna(ctx, &p);
                }
            }
            OppnaMapp => {
                let mut d = self.fildialog();
                if let Some(m) = &self.flik().mapp {
                    d = d.set_directory(m);
                }
                if let Some(p) = d.pick_folder() {
                    self.oppna_mapp(ctx, &p);
                }
            }
            VisaIUtforskaren => {
                if let Some(p) = self.vald().or(self.flik().mapp.clone()) {
                    visa_i_utforskaren(&p);
                }
            }
            Spara if i_bild && self.flik().andrad() => {
                if self.flik().vag.as_ref().is_some_and(|v| edit::kan_sparas(v)) {
                    self.fraga(Dialog::SkrivOver);
                } else {
                    self.spara_som(ctx);
                }
            }
            Spara => {}
            SparaSom => {
                if i_bild {
                    self.spara_som(ctx);
                }
            }
            BytNamn => {
                if let Some(vag) = self.vald() {
                    let text = filnamn(&vag);
                    self.fraga(Dialog::BytNamn { vag, text });
                }
            }
            Senaste => {
                self.ny_flik(ctx, Lage::Senaste);
            }
            Sortera(s) => {
                self.inst.sortering = s;
                if s == Sortering::Slump {
                    self.flik_mut().klockslag = None;
                }
                self.lista(ctx);
            }
            Stigande | Fallande => {
                self.inst.fallande = k == Fallande;
                self.lista(ctx);
            }
            GaTill => {
                if !self.flik().poster.is_empty() {
                    let i = self.flik().idx + 1;
                    self.fraga(Dialog::GaTill(i));
                }
            }
            Filtrera => {
                let t = self.flik().filter.clone();
                self.fraga(Dialog::Filter(t));
            }
            LasOm => {
                if self.flik().andrad() {
                    self.fraga(Dialog::Osparat(Atgard::LasOm));
                    return;
                }
                if let Some(v) = self.flik().vag.clone() {
                    self.ladd.glom(&v);
                    let f = self.flik_mut();
                    f.fel = None;
                    if let Some(x) = &mut f.visad {
                        x.0 = PathBuf::new();
                    }
                }
                self.uppdatera_trad(ctx, None);
                self.lista(ctx);
                self.onska();
            }
            Foregaende => self.stega(-1),
            Nasta => self.stega(1),
            Hopp(n) => self.stega(n),
            NastaDag => self.hoppa_dag(1),
            ForraDag => self.hoppa_dag(-1),
            SammaKlockslag => self.vaxla_klockslag(),
            Forsta => self.ga_till(0),
            Sista => self.ga_till(self.flik().poster.len().saturating_sub(1)),
            NyttFonster => {
                if let Ok(e) = std::env::current_exe() {
                    let _ = std::process::Command::new(e).spawn();
                }
            }
            Avsluta => self.avsluta(ctx),
            KopieraFil => {
                if let Some(p) = self.vald() {
                    let r = arboard::Clipboard::new().and_then(|mut c| c.set().file_list(&[&p]));
                    self.saga(if r.is_ok() { "File copied" } else { "Could not copy" });
                }
            }
            KopieraBild => self.kopiera_bild(),
            KlistraIn => self.klistra_in(ctx),
            TaBort => {
                if let Some(vag) = self.vald() {
                    let for_alltid = saknar_papperskorg(&vag);
                    self.fraga(Dialog::TaBort { vag, for_alltid });
                }
            }
            Andra(a) if i_bild => {
                let f = self.flik_mut();
                let Some((_, b)) = &f.visad else { return };
                let px = b.px.clone();
                f.hist.get_or_insert_with(|| Historik::ny(px)).andra(a);
                f.vy = Vy::default();
            }
            Andra(_) => {}
            Angra | GorOm => {
                let f = self.flik_mut();
                if let Some(h) = &mut f.hist {
                    if k == Angra { h.angra() } else { h.gor_om() }
                    f.vy = Vy::default();
                }
            }
            Beskar => {
                if i_bild && self.flik().visad.is_some() {
                    self.beskar = if self.beskar.is_some() { None } else { Some(None) };
                    if self.beskar.is_some() {
                        self.saga("Drag a rectangle, then press Enter to crop or Esc to cancel");
                    }
                }
            }
            AndraStorlek => {
                if let Some(px) = self.flik().px().filter(|_| i_bild) {
                    let orig = px.resolution();
                    self.fraga(Dialog::Storlek { w: orig[0], h: orig[1], las: true, orig });
                }
            }
            Kortkommandon => self.fraga(Dialog::Kortkommandon),
            Installningar => self.fraga(Dialog::Installningar),
            Om => {
                self.koll = None;
                self.fraga(Dialog::Om);
            }
            Helskarm => {
                self.helskarm = !hel;
                ctx.send_viewport_cmd(ViewportCommand::Fullscreen(!hel));
            }
            NyFlik => self.ny_flik(ctx, Lage::Senaste),
            StangFlik => {
                if self.flikar.len() == 1 && self.flik().lage == Lage::Senaste {
                    self.avsluta(ctx);
                } else {
                    self.stang_flik(ctx, self.aktiv);
                }
            }
            NastaFlik => self.byt_flik((self.aktiv + 1) % self.flikar.len()),
            ForraFliken => self.byt_flik((self.aktiv + self.flikar.len() - 1) % self.flikar.len()),
            Aterstall => {
                self.flik_mut().vy = Vy::default();
                self.visa_zoom();
                self.vax_till_bilden(ctx, Aterstall);
            }
            Zoom100 => {
                if let Some(b) = self.bildmatt() {
                    let y = self.yta;
                    self.flik_mut().vy.till(1.0, b, y, 1.0);
                    self.visa_zoom();
                    self.vax_till_bilden(ctx, Zoom100);
                }
            }
            Betyg(n) => {
                if i_bild {
                    self.betygsatt(n);
                }
            }
            ZoomaIn | ZoomaUt if self.flik().lage != Lage::Bild => {
                let f = if k == ZoomaIn { 1.15 } else { 1.0 / 1.15 };
                self.inst.galleri_storlek = (self.inst.galleri_storlek * f).clamp(48.0, 400.0);
            }
            ZoomaIn => self.zooma(1.1, None),
            ZoomaUt => self.zooma(0.9, None),
            Panorera(x, y) => {
                if let Some(b) = self.bildmatt() {
                    let yta = self.yta;
                    let d = vec2(x as f32 * yta.width(), y as f32 * yta.height()) * 0.1;
                    self.flik_mut().vy.flytta(d, b, yta);
                }
            }
            Rutmonster => self.inst.rutmonster ^= true,
            Kantutjamning => self.inst.kantutjamning ^= true,
            Bildspel => {
                if self.bildspel.is_none() && self.flik().lage == Lage::Galleri {
                    self.ga_till(self.flik().idx);
                }
                // Play på sista bilden utan loop börjar om från början.
                let f = self.flik();
                if self.bildspel.is_none() && !self.inst.runt && f.poster.len() > 1 && f.idx + 1 == f.poster.len() {
                    self.ga_till(0);
                }
                self.bildspel = if self.bildspel.is_some() { None } else { Some(Instant::now()) };
                self.onska();
                // Visa knapparna en stund, så att man ser vad som hände.
                self.ror = Instant::now();
            }
            Karta => {
                if let Some((a, b)) = self.flik().visad.as_ref().and_then(|v| v.1.meta.gps) {
                    oppna_url(&format!("https://www.openstreetmap.org/?mlat={a:.6}&mlon={b:.6}#map=15/{a:.6}/{b:.6}"));
                } else {
                    self.saga("Sorry, I could not find the GPS coordinates");
                }
            }
            FastaKnappar => self.inst.fasta_knappar ^= true,
            Undermappar => self.vaxla_undermappar(ctx),
            // Panelerna tar plats av fönstret; ge det ny storlek så att bilden fyller igen.
            VisaStatus | VisaUtforskare | VisaMetadataDock => {
                if self.flik().lage == Lage::Bild {
                    self.passa = Some(self.yta.size());
                }
                match k {
                    VisaStatus => self.inst.statusrad ^= true,
                    VisaUtforskare if self.inst.gom_tradet => {
                        self.trad_oppen = !self.trad_oppen;
                        self.trad_hall = self.trad_oppen;
                        self.trad_sist = Instant::now();
                    }
                    VisaUtforskare => self.inst.utforskare ^= true,
                    _ => self.inst.metadata_dock ^= true,
                }
            }
            VisaMetadata => vaxla!(metadata),
            VisaRemsa => vaxla!(remsa),
            VisaOversikt => vaxla!(oversikt),
            VisaSpelare => vaxla!(spelare),
            VisaInfo => vaxla!(info),
            VisaHistogram => vaxla!(histogram),
            DoljAllt => {
                if hel {
                    self.hel = Paneler::default();
                } else {
                    self.inst.dolj_allt ^= true;
                }
            }
            VisaGalleri => {
                let f = self.flik_mut();
                match f.lage {
                    Lage::Bild if f.mapp.is_some() => {
                        f.lage = Lage::Galleri;
                        f.rulla = true;
                    }
                    Lage::Galleri => self.ga_till(self.flik().idx),
                    _ => {}
                }
            }
            Esc => {
                if self.beskar.take().is_some() {
                } else if self.bildspel.take().is_some() && !hel {
                } else if hel {
                    self.kor(ctx, Helskarm);
                } else if self.inst.esc_stanger {
                    self.avsluta(ctx);
                }
            }
        }
    }

    pub fn beskar_klar(&mut self) {
        let Some(Some((a, b))) = self.beskar.take() else { return };
        let Some(px) = self.flik().px() else { return };
        let [x, y, w, h] = vy::i_ruta(a, b, vec2(px.width() as f32, px.height() as f32));
        self.ersatt(edit::beskar(&px, x, y, w, h));
    }

    pub fn ersatt(&mut self, b: ColorImage) {
        let f = self.flik_mut();
        let Some((_, o)) = &f.visad else { return };
        let px = o.px.clone();
        f.hist.get_or_insert_with(|| Historik::ny(px)).ersatt(b);
        f.vy = Vy::default();
    }

    // ---- texturer ----

    /// Bilden som textur. Laddas bara upp till grafikkortet när något ändrats.
    pub fn textur(&mut self, ctx: &Context, px: &Arc<ColorImage>, opt: TextureOptions, skala: f32) -> &Textur {
        // Halvera så länge texturen ändå har minst en punkt per skärmpunkt.
        let mut delning = 1;
        while opt.magnification == egui::TextureFilter::Linear && skala * (delning * 2) as f32 <= 1.0
            && px.width().min(px.height()) >= delning * 2
        {
            delning *= 2;
        }
        let ny = self.tex.as_ref().is_none_or(|t| !Arc::ptr_eq(&t.kalla, px) || t.opt != opt || t.delning != delning);
        if ny {
            let [fw, fh] = px.resolution();
            let liten = if delning > 1 { Arc::new(halvera(px, delning)) } else { px.clone() };
            let [w, h] = liten.resolution();
            let (sx, sy) = (fw as f32 / w as f32, fh as f32 / h as f32);
            let m = self.max_tex;
            let mut delar = vec![];
            for y in (0..h).step_by(m) {
                for x in (0..w).step_by(m) {
                    let (dw, dh) = (m.min(w - x), m.min(h - y));
                    let b = if (dw, dh) == (w, h) { liten.clone() } else { Arc::new(liten.region_by_pixels([x, y], [dw, dh])) };
                    let t = ctx.load_texture("bild", egui::ImageData::Color(b), opt);
                    delar.push((Rect::from_min_size(Pos2::new(x as f32 * sx, y as f32 * sy), vec2(dw as f32 * sx, dh as f32 * sy)), t));
                }
            }
            self.tex = Some(Textur { kalla: px.clone(), opt, delning, delar });
        }
        self.tex.as_ref().expect("nyss satt")
    }

    /// Miniatyr om den är klar, annars beställs den.
    pub fn mini(&mut self, ctx: &Context, p: &Post) -> Option<(TextureId, Vec2)> {
        if let Some(m) = self.minier.get_mut(&p.path) {
            m.2 = self.varv;
            return Some((m.0.id(), m.1));
        }
        let b = self.ladd.mini(p)?.ok()?;
        let s = vec2(b.width() as f32, b.height() as f32);
        let t = ctx.load_texture("mini", egui::ImageData::Color(b), TextureOptions::LINEAR);
        let id = t.id();
        self.minier.insert(p.path.clone(), (t, s, self.varv));
        Some((id, s))
    }

    // ---- varje ruta ----

    fn hall_igang(&mut self, ctx: &Context) {
        self.varv += 1;
        if self.minier.len() > 700 {
            let g = self.varv.saturating_sub(5);
            self.minier.retain(|_, m| m.2 >= g);
        }
        self.yta_ppp = ctx.pixels_per_point();
        self.max_tex = ctx.input(|i| i.max_texture_side).min(16384);
        self.ta_emot(ctx);

        // Animering
        let f = &mut self.flikar[self.aktiv];
        if let Some((_, b)) = f.visad.as_ref().filter(|v| v.1.rutor.len() > 1 && f.hist.is_none()) {
            let tid = b.rutor[f.ruta.0 % b.rutor.len()].1;
            let gatt = f.ruta.1.elapsed();
            if gatt >= tid {
                f.ruta = ((f.ruta.0 + 1) % b.rutor.len(), Instant::now());
            }
            ctx.request_repaint_after(tid.saturating_sub(gatt));
        }

        // Bildspel
        if let Some(t) = self.bildspel {
            let tid = Duration::from_secs_f32(self.inst.bildspel_sek.clamp(0.02, 3600.0));
            let f = self.flik();
            let klar = f.visad.as_ref().map(|v| &v.0) == f.vag.as_ref() || f.fel.is_some();
            if f.lage != Lage::Bild || self.dialog.is_some() {
                self.bildspel = None;
            } else if t.elapsed() >= tid && klar {
                let n = f.poster.len().max(1);
                // Räkna från förra taktslaget, så att små förseningar inte samlas på hög.
                let nasta = t + tid;
                self.bildspel = Some(if nasta.elapsed() < tid { nasta } else { Instant::now() });
                if !self.inst.runt && self.flik().idx + 1 >= n {
                    // Slut på listan utan loop: stanna på sista bilden och visa knapparna.
                    self.bildspel = None;
                    self.ror = Instant::now();
                } else {
                    self.ga_till((self.flik().idx + 1) % n);
                }
                ctx.request_repaint();
            } else {
                ctx.request_repaint_after(tid.saturating_sub(t.elapsed()).max(Duration::from_millis(2)));
            }
        }

        // Reserv för nätverksmappar: läs om när man kommer tillbaka till fönstret.
        let fokus = ctx.input(|i| i.focused);
        if fokus && !self.fokus && self.flik().mapp.is_some() && !self.listas() {
            self.uppdatera_trad(ctx, None);
            self.lista(ctx);
        }
        self.fokus = fokus;
        self.bevaka(ctx);

        if ctx.input(|i| i.viewport().close_requested()) && !self.far_stanga {
            if self.flikar.iter().any(|f| f.andrad()) {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.avsluta(ctx);
            }
        }
    }

    fn inmatning(&mut self, ctx: &Context) {
        let slappta: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        for (n, p) in slappta.iter().take(20).enumerate() {
            if n > 0 {
                self.ny_flik(ctx, Lage::Bild);
            }
            self.oppna(ctx, p);
        }
        // Är en meny öppen gäller tangenterna den, så att Esc inte stänger programmet.
        if self.dialog.is_some() || ctx.text_edit_focused() || egui::Popup::is_any_open(ctx) {
            return;
        }
        let mut ev = ctx.input(|i| i.events.clone());
        if self.trad.fokus && self.trad_syns() && !self.helskarm && self.beskar.is_none() {
            ev.retain(|e| match e {
                egui::Event::Key { key, pressed: true, modifiers, .. } if modifiers.is_none() => {
                    use egui::Key::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Enter};
                    !(matches!(key, ArrowUp | ArrowDown | ArrowLeft | ArrowRight | Enter) && self.tradtangent(ctx, *key))
                }
                _ => true,
            });
        }
        let enter = ev.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::Enter, pressed: true, .. }));
        if enter {
            match self.flik().lage {
                Lage::Bild => self.beskar_klar(),
                Lage::Galleri => self.ga_till(self.flik().idx),
                Lage::Senaste => {}
            }
        }
        for k in fran_tangenter(&ev) {
            // I galleriet flyttar pilarna markeringen i stället för att byta bild.
            if self.flik().lage == Lage::Galleri {
                let per_rad = self.galleri_kolumner.max(1) as i64;
                let d = match k {
                    Kmd::Nasta => 1,
                    Kmd::Foregaende => -1,
                    Kmd::ZoomaIn if ev.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::ArrowUp, pressed: true, .. })) => -per_rad,
                    Kmd::ZoomaUt if ev.iter().any(|e| matches!(e, egui::Event::Key { key: egui::Key::ArrowDown, pressed: true, .. })) => per_rad,
                    Kmd::Hopp(n) => n.signum() as i64 * per_rad * 4,
                    Kmd::Forsta => i64::MIN / 2,
                    Kmd::Sista => i64::MAX / 2,
                    _ => {
                        self.kor(ctx, k);
                        continue;
                    }
                };
                let f = self.flik_mut();
                f.idx = (f.idx as i64).saturating_add(d).clamp(0, f.poster.len().max(1) as i64 - 1) as usize;
                f.rulla = true;
                continue;
            }
            self.kor(ctx, k);
        }
    }

    fn satt_titel(&mut self, ctx: &Context) {
        let f = self.flik();
        let t = match (f.lage, &f.visad) {
            (Lage::Bild, Some((v, b))) => {
                let [w, h] = f.px().map_or(b.px.resolution(), |p| p.resolution());
                let stj = if f.andrad() { "*" } else { "" };
                format!("{}{stj}  - {w} x {h}", v.display())
            }
            (Lage::Galleri, _) => f.mapp.as_ref().map(|m| m.display().to_string()).unwrap_or_default(),
            (Lage::Bild, None) if f.vag.is_some() => f.namn(),
            _ => String::new(),
        };
        // Programmets namn och version först, sedan hela sökvägen.
        let namn = concat!("Rust-Vyer ", env!("CARGO_PKG_VERSION"));
        let t = if t.is_empty() { namn.to_string() } else { format!("{namn}  -  {t}") };
        if t != self.titel {
            ctx.send_viewport_cmd(ViewportCommand::Title(t.clone()));
            self.titel = t;
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _f: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.hall_igang(&ctx);
        self.inmatning(&ctx);
        self.hamta_bild();
        let mut k = vec![];
        self.rita(ui, &mut k);
        self.passa_fonstret(&ctx);
        // Valet ändrar hur mycket plats bilden har; ge fönstret ny form nästa varv.
        if self.gom_forra != self.inst.gom_tradet {
            self.gom_forra = self.inst.gom_tradet;
            self.passa = Some(self.yta.size());
            ctx.request_repaint();
        }
        for k in k {
            self.kor(&ctx, k);
        }
        self.visa_dialog(&ctx);
        self.satt_titel(&ctx);
        if let Some((v, _)) = &self.flik().visad {
            if !v.as_os_str().is_empty() && self.inst.sist.as_ref() != Some(v) {
                self.inst.sist = Some(v.clone());
                self.inst.sist_mapp = self.flik().mapp.clone();
            }
        }
        let maximerat = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        if self.inst.maximerat && !maximerat && !self.helskarm {
            // Det vanliga läget kan höra till en skärm som inte finns längre.
            if let Some(f) = &self.fonster {
                f.hall_pa_skarmen();
            }
        }
        self.inst.maximerat = maximerat;
        ctx.input(|i| {
            let v = i.viewport();
            if let (Some(i), Some(o), false, false) = (v.inner_rect, v.outer_rect, self.inst.maximerat, self.helskarm) {
                if v.minimized != Some(true) && i.width() > 100.0 {
                    self.inst.fonster = Some([o.min.x, o.min.y, i.width(), i.height()]);
                }
            }
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.inst.spara();
    }

    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        tema::BG.to_normalized_gamma_f32()
    }
}

// ---- systemet ----

fn rotnamn(p: &Path) -> String {
    let s = p.display().to_string();
    let s = s.trim_end_matches(['\\', '/']);
    match s.trim_start_matches(['\\', '/']).split_once(['\\', '/']) {
        Some((dator, del)) if s.starts_with(['\\', '/']) => format!("{del} (\\\\{dator})"),
        _ if s.is_empty() => "/".into(),
        _ => s.to_string(),
    }
}

#[cfg(windows)]
fn rotter() -> Vec<(PathBuf, String)> {
    use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW};
    use windows::core::HSTRING;
    // SAFETY: läsande anrop med buffertar som lever hela anropet.
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask >> i & 1 == 1)
        .map(|i| {
            let b = (b'A' + i) as char;
            let rot = format!("{b}:\\");
            let h = HSTRING::from(&rot);
            let mut buf = [0u16; 128];
            let typ = unsafe { GetDriveTypeW(&h) };
            let namn = unsafe { GetVolumeInformationW(&h, Some(&mut buf), None, None, None, None) }
                .map(|()| String::from_utf16_lossy(&buf).trim_end_matches('\0').to_string())
                .unwrap_or_default();
            let namn = match typ {
                _ if !namn.is_empty() => namn,
                4 => "Network Drive".into(),
                5 => "CD Drive".into(),
                _ => "Local Disk".into(),
            };
            (PathBuf::from(rot), format!("{namn} ({b}:)"))
        })
        .collect()
}

#[cfg(not(windows))]
fn rotter() -> Vec<(PathBuf, String)> {
    let mut v = vec![(PathBuf::from("/"), "/".into())];
    if let Some(h) = std::env::var_os("HOME") {
        v.insert(0, (PathBuf::from(&h), "Home".into()));
    }
    v
}

/// Nätverksmappar har ingen papperskorg; Windows skulle radera direkt.
#[cfg(windows)]
fn saknar_papperskorg(p: &Path) -> bool {
    use windows::Win32::Storage::FileSystem::GetDriveTypeW;
    use windows::core::HSTRING;
    let Some(rot) = p.ancestors().last() else { return true };
    let mut s = rot.display().to_string().replace('/', "\\");
    if !s.ends_with('\\') {
        s.push('\\');
    }
    // 3 = fast disk. Allt annat (nät, usb, okänt) behandlas som utan papperskorg.
    unsafe { GetDriveTypeW(&HSTRING::from(s)) != 3 }
}

#[cfg(not(windows))]
fn saknar_papperskorg(_p: &Path) -> bool {
    false
}

#[cfg(windows)]
fn visa_i_utforskaren(p: &Path) {
    use std::os::windows::process::CommandExt;
    let s = p.display().to_string().replace('/', "\\");
    let arg = if p.is_dir() { format!("\"{s}\"") } else { format!("/select,\"{s}\"") };
    let _ = std::process::Command::new("explorer.exe").raw_arg(arg).spawn();
}

#[cfg(not(windows))]
fn visa_i_utforskaren(p: &Path) {
    oppna_url(&p.parent().unwrap_or(p).display().to_string());
}

fn oppna_url(u: &str) {
    let prog = if cfg!(windows) {
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(prog).arg(u).spawn();
}

/// Säkerhetsnät för sorteringsmenyn.
pub const SORTERINGAR: [Sortering; 5] =
    [Sortering::Namn, Sortering::Storlek, Sortering::Skapad, Sortering::Andrad, Sortering::Slump];

/// Snabb förminskning: halvera tills delningen är nådd (medel av 2x2), utan mellankopia av originalet.
fn halvera(b: &ColorImage, delning: usize) -> ColorImage {
    let mut ut = halv(b.pixels(), b.resolution());
    let mut kvar = delning / 2;
    while kvar > 1 {
        ut = halv(&ut.0, ut.1);
        kvar /= 2;
    }
    ColorImage::new(ut.1, ut.0)
}

/// En halvering, uppdelad på fyra trådar.
fn halv(px: &[egui::Color32], [w, h]: [usize; 2]) -> (Vec<egui::Color32>, [usize; 2]) {
    let tal = |p: egui::Color32| u32::from_ne_bytes(p.to_array());
    let medel = |a: u32, b: u32| (a | b) - (((a ^ b) & 0xfefe_fefe) >> 1);
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let mut ut = vec![egui::Color32::TRANSPARENT; nw * nh];
    let band = nh.div_ceil(4).max(1);
    std::thread::scope(|s| {
        for (n, bit) in ut.chunks_mut(band * nw).enumerate() {
            s.spawn(move || {
                for (i, rad) in bit.chunks_mut(nw).enumerate() {
                    let y = n * band + i;
                    let (o, u) = (&px[(2 * y).min(h - 1) * w..][..w], &px[(2 * y + 1).min(h - 1) * w..][..w]);
                    for ((d, a), b) in rad.iter_mut().zip(o.chunks_exact(2)).zip(u.chunks_exact(2)) {
                        let [r, g, b, a] = medel(medel(tal(a[0]), tal(b[0])), medel(tal(a[1]), tal(b[1]))).to_ne_bytes();
                        *d = egui::Color32::from_rgba_premultiplied(r, g, b, a);
                    }
                }
            });
        }
    });
    (ut, [nw, nh])
}

#[cfg(test)]
mod halvtest {
    use super::halvera;
    use egui::{Color32, ColorImage};

    #[test]
    fn halvera_medelvardesbildar() {
        // 4x4 med kolumnerna 0, 100, 200, 100: varje 2x2-ruta blir medelvärdet.
        let px = (0..16).map(|i| Color32::from_gray([0, 100, 200, 100][i % 4])).collect();
        let b = ColorImage::new([4, 4], px);
        let en = halvera(&b, 2);
        assert_eq!(en.resolution(), [2, 2]);
        assert_eq!(en.pixels(), [50, 150, 50, 150].map(Color32::from_gray));
        let tva = halvera(&b, 4);
        assert_eq!(tva.resolution(), [1, 1]);
        assert_eq!(tva.pixels(), [Color32::from_gray(100)]);
    }
}
#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn rotnamn_for_natverk_och_disk() {
        assert_eq!(rotnamn(Path::new(r"\\nas\media\")), r"media (\\nas)");
        assert_eq!(rotnamn(Path::new(r"D:\")), "D:");
    }

    #[cfg(windows)]
    #[test]
    fn natverk_har_ingen_papperskorg() {
        assert!(saknar_papperskorg(Path::new(r"\\finns-inte-nomacs-test\del\a.jpg")));
        assert!(!saknar_papperskorg(Path::new(r"C:\Windows\a.jpg")));
    }

    #[test]
    fn filter_behaller_vald_bild() {
        let post = |n: &str| Post {
            path: PathBuf::from(n),
            namn: n.into(),
            storlek: 1,
            andrad: std::time::UNIX_EPOCH,
            skapad: std::time::UNIX_EPOCH,
        };
        let mut f = Flik::ny(1, Lage::Bild);
        f.alla = ["a1.jpg", "b1.jpg", "a2.jpg", "a3.jpg"].map(post).to_vec();
        f.vag = Some("a2.jpg".into());
        f.filter = "A".into();
        f.filtrera();
        assert_eq!((f.poster.len(), f.idx), (3, 1));
        f.filter = "finns inte".into();
        f.filtrera();
        assert_eq!((f.poster.len(), f.idx), (0, 0));
    }
}

#[cfg(test)]
mod tradtest {
    use super::*;

    #[test]
    fn omlasning_tar_oppna_grenar_och_glommer_stangda() {
        let mut t = Trad::default();
        for p in ["a", "a/oppen", "a/stangd", "b"] {
            t.barn.insert(PathBuf::from(p), Some(vec![]));
        }
        t.barn.insert(PathBuf::from("a/laddas"), None);
        t.oppna = ["a", "a/oppen", "a/laddas", "b"].into_iter().map(PathBuf::from).collect();
        let mut v = t.att_lasa_om(Some(Path::new("a")));
        v.sort();
        assert_eq!(v, [PathBuf::from("a"), PathBuf::from("a/oppen")]);
        assert!(!t.barn.contains_key(Path::new("a/stangd")), "stängd gren läses nytt nästa gång den öppnas");
        assert!(t.barn.contains_key(Path::new("a/laddas")), "pågående läsning får vara ifred");
        assert_eq!(t.att_lasa_om(None).len(), 3);
    }
}

#[cfg(test)]
mod klocktest {
    use super::*;

    fn post(v: &str) -> Post {
        let namn = Path::new(v).file_name().unwrap().to_string_lossy().into_owned();
        Post { path: v.into(), namn, storlek: 0, andrad: std::time::SystemTime::UNIX_EPOCH, skapad: std::time::SystemTime::UNIX_EPOCH }
    }

    #[test]
    fn en_bild_per_dag() {
        assert_eq!(klockslag("09-15-00.jpg"), Some(33300));
        assert_eq!(klockslag("bild.jpg"), None);
        assert_eq!(klockslag("25-00-00.jpg"), None);
        let v = ["a/11-45-00.jpg", "a/12-15-00.jpg", "b/12-00-00.jpg", "b/13-30-00.jpg", "c/20-00-00.jpg"].map(post);
        let ut: Vec<_> = en_per_dag(&v, 12 * 3600).into_iter().map(|p| p.path).collect();
        // Dagen utan bild inom en timme hoppas över.
        assert_eq!(ut, [PathBuf::from("a/11-45-00.jpg"), PathBuf::from("b/12-00-00.jpg")]);
    }
}
