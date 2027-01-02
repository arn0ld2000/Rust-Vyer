//! Ramen runt bilden: svävande knappar, menyer, filträd, flikar, statusrad och dialogrutor.

use crate::app::{rotetikett, App, Dialog, Lage, SORTERINGAR, filnamn, samma};
use crate::edit::{self, Andring};
use crate::kommando::{Kmd, TANGENTER, tangentnamn};
use crate::tema::{self, ACCENT, BG, HOVER, HUD_LATT, HUVUD, LINJE, MORK, SVAG, TEXT, VALD};
use egui::containers::menu::MenuButton;
use egui::{Align2, Button, Color32, Context, CursorIcon, Frame, Key, Layout, Margin, Panel, Popup, Pos2, Rect, RichText, ScrollArea, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Höjd på en rad i filträdet.
const RAD: f32 = 26.0;
/// Så länge visas de svävande knapparna efter att musen stannat.
const VILA: Duration = Duration::from_millis(2500);
/// Sidan på en svävande knapp.
const KNAPP: f32 = 32.0;

fn fast(farg: Color32) -> Frame {
    Frame::new().fill(farg).inner_margin(Margin::ZERO)
}

/// En menyrad med kortkommando, och bock om `pa` är satt.
fn rad(ui: &mut Ui, k: &mut Vec<Kmd>, kmd: Kmd, aktiv: bool, pa: Option<bool>) {
    let b = Button::new(format!("     {}", kmd.namn())).shortcut_text(kmd.tangent());
    let svar = ui.add_enabled(aktiv, b);
    if pa == Some(true) {
        let c = pos2(svar.rect.min.x + 14.0, svar.rect.center().y);
        ui.painter().add(Shape::line(vec![c + vec2(-4.5, 0.0), c + vec2(-1.5, 3.5), c + vec2(4.5, -3.5)], Stroke::new(1.8, ACCENT)));
    }
    if svar.clicked() {
        k.push(kmd);
        ui.close();
    }
}
/// Valen i hastighetsmenyn, i sekunder per bild.
const HASTIGHETER: [f32; 12] = [5.0, 3.0, 2.0, 1.0, 0.5, 0.2, 0.1, 1.0 / 15.0, 0.04, 1.0 / 30.0, 0.025, 0.02];

fn hastighetsnamn(sek: f32) -> String {
    let tal = hastighetstal(sek);
    format!("{tal} image{}/s", if tal == "1" { "" } else { "s" })
}

/// Bilder per sekund med högst två decimaler.
fn hastighetstal(sek: f32) -> String {
    let t = format!("{:.2}", 1.0 / sek);
    t.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Indraget per nivå när bredden följer innehållet.
const INDRAG: f32 = 12.0;

/// Smalaste trädet som visar de utfällda raderna (djup, namnets bredd).
fn auto_tradbredd(rader: impl Iterator<Item = (usize, f32)>) -> f32 {
    // Marginal, indrag, pil och ikon, namnet och rullisten.
    rader.map(|(djup, namn)| 17.0 + djup as f32 * INDRAG + 35.0 + namn + 14.0).fold(170.0, f32::max).min(400.0)
}

/// Raden ligger på vägen till den öppna mappen eller i den. Resten får inte styra bredden.
fn hor_till(rad: &Path, mapp: &Path) -> bool {
    mapp.starts_with(rad) || rad.parent() == Some(mapp)
}

fn undermeny(ui: &mut Ui, namn: &str, f: impl FnOnce(&mut Ui)) {
    ui.menu_button(format!("     {namn}"), |ui| {
        ui.set_min_width(250.0);
        f(ui);
    });
}

fn tips(kmd: Kmd) -> String {
    let t = kmd.tangent();
    if t.is_empty() { kmd.namn().into() } else { format!("{} ({t})", kmd.namn()) }
}

impl App {
    pub fn rita(&mut self, ui: &mut Ui, k: &mut Vec<Kmd>) {
        if !self.helskarm {
            if self.inst.statusrad {
                Panel::bottom("status").exact_size(26.0).show_separator_line(false).frame(fast(MORK)).show(ui, |ui| self.statusrad(ui));
            }
            if self.inst.utforskare && !self.inst.gom_tradet {
                let bredd = self.tradbredd(ui);
                Panel::left("utforskare")
                    .exact_size(bredd)
                    .resizable(false)
                    .frame(fast(MORK))
                    .show(ui, |ui| {
                        let o = ui.max_rect();
                        self.utforskare(ui, k);
                        self.tradkant(ui, o);
                    });
            }
            if self.inst.metadata_dock {
                Panel::right("metadata").default_size(280.0).size_range(160.0..=700.0).resizable(true).frame(fast(MORK)).show(ui, |ui| {
                    self.metadata_dock(ui, k);
                });
            }
            if self.flikar.len() > 1 {
                Panel::top("flikar").exact_size(36.0).show_separator_line(false).frame(fast(MORK)).show(ui, |ui| self.flikrad(ui));
            }
        }
        if !self.helskarm && self.uppdatering.is_some() {
            Panel::top("uppdatering").exact_size(34.0).show_separator_line(false).frame(fast(MORK)).show(ui, |ui| self.uppdateringsrad(ui));
        }
        let helt = ui.available_rect_before_wrap();
        if self.flik().lage != Lage::Bild {
            // Över miniatyrerna skulle knapparna skymma; där får de en egen rad.
            Panel::top("topp").exact_size(56.0).show_separator_line(false).frame(fast(BG)).show(ui, |ui| {
                let o = ui.max_rect();
                self.toppknappar(ui, o, o.min.y, k);
            });
        }
        egui::CentralPanel::no_frame().show(ui, |ui| {
            self.mitten(ui, k);
            self.gomt_trad(ui, helt, k);
        });
    }

    fn uppdateringsrad(&mut self, ui: &mut Ui) {
        let Some((ny, hamtar)) = self.uppdatering.as_ref().map(|(n, h)| (n.clone(), *h)) else { return };
        ui.horizontal_centered(|ui| {
            ui.add_space(10.0);
            ui.label(format!("Version {} is available", ny.version));
            if hamtar {
                ui.spinner();
                ui.label("Downloading…");
            } else if ui.button("Update").clicked() {
                self.uppdatera(ui.ctx(), ny);
            } else if ui.button("Not now").clicked() {
                self.uppdatering = None;
            }
        });
    }

    /// Syns filträdet just nu?
    pub fn trad_syns(&self) -> bool {
        if self.helskarm {
            false
        } else if self.inst.gom_tradet {
            self.trad_oppen
        } else {
            self.inst.utforskare
        }
    }

    /// Det gömda filträdet: läggs ovanpå bilden när musen når vänsterkanten.
    fn gomt_trad(&mut self, ui: &mut Ui, o: Rect, k: &mut Vec<Kmd>) {
        /// Så nära kanten måste musen vara för att trädet ska komma fram.
        const KANT: f32 = 24.0;
        const DROJ: Duration = Duration::from_millis(400);
        if !self.inst.gom_tradet || self.helskarm {
            self.trad_oppen = false;
            if !self.inst.utforskare || self.helskarm {
                self.trad_yta = None;
            }
            return;
        }
        let bredd = self.tradbredd(ui).min(o.width() - 60.0).max(140.0);
        let yta = Rect::from_min_size(o.min, vec2(bredd, o.height()));
        let ctx = ui.ctx().clone();
        // Även rörelsen precis innan musen lämnar fönstret räknas.
        let (mus, nere) = ctx.input(|i| {
            let rord = i.events.iter().rev().find_map(|e| match e {
                egui::Event::PointerMoved(p) => Some(*p),
                _ => None,
            });
            (i.pointer.latest_pos().or(rord), i.pointer.any_down())
        });
        if mus.is_some() {
            self.trad_mus = mus.map(|m| (m, std::time::Instant::now()));
        }
        // Har musen glidit ut till vänster om fönstret räknas det som kanten.
        // Bara en kort stund: annars står trädet kvar när musen gått till en annan skärm.
        let mus = mus.or(self.trad_mus.filter(|(m, t)| m.x <= o.min.x + 60.0 && t.elapsed() < Duration::from_millis(1200)).map(|x| x.0));
        let vid_kanten = !nere && mus.is_some_and(|m| m.x <= o.min.x + KANT && m.y >= o.min.y && m.y <= o.max.y);
        let kvar_dar = self.trad_oppen && (nere || Popup::is_any_open(&ctx) || mus.is_some_and(|m| yta.expand(24.0).contains(m)));
        // Över miniatyrerna ligger det kvar; annars flyttas de under musen när det göms.
        let vid_miniatyrer = self.trad_oppen && self.flik().lage == Lage::Galleri;
        if vid_kanten || kvar_dar || vid_miniatyrer || self.trad_hall {
            self.trad_oppen = true;
            self.trad_sist = std::time::Instant::now();
        } else if self.trad_oppen {
            let kvar = DROJ.saturating_sub(self.trad_sist.elapsed());
            if kvar.is_zero() {
                self.trad_oppen = false;
            } else {
                ctx.request_repaint_after(kvar);
            }
        }
        if !self.trad_oppen {
            self.trad_yta = None;
            return;
        }
        ctx.request_repaint_after(Duration::from_millis(300));
        // Får även ligga över raden ovanför miniatyrerna.
        ui.set_clip_rect(ui.clip_rect().union(yta));
        // Tar emot klick och hjul, så att de inte går till bilden under.
        ui.interact(yta, ui.scope_id().with("tradyta"), Sense::click_and_drag());
        ui.painter().rect_filled(yta, 0.0, MORK);
        let mut barn = ui.new_child(UiBuilder::new().id_salt("gomt_trad").max_rect(yta));
        barn.set_clip_rect(yta);
        self.utforskare(&mut barn, k);
        // Bredden ändras bara när trädet hålls framme med E, inte när det kikar fram.
        if self.trad_hall {
            self.tradkant(ui, yta);
        }
    }

    fn tradbredd(&self, ui: &Ui) -> f32 {
        if self.inst.tradbredd_vald {
            return self.inst.utforskare_bredd;
        }
        let namn = self.inst.trad_rot.as_deref().map(rotetikett).unwrap_or_default();
        let rader = self.trad.rader(self.inst.trad_rot.as_deref().map(|p| (p, namn.as_str())));
        let mapp = self.flik().mapp.as_deref();
        let egna = rader.iter().filter(|r| mapp.is_none_or(|m| hor_till(r.1, m)));
        auto_tradbredd(egna.map(|r| (r.0, korta(ui, r.2, 14.0, f32::INFINITY).size().x)))
    }

    /// Högerkanten går att dra; dubbelklick lämnar tillbaka bredden till innehållet.
    fn tradkant(&mut self, ui: &mut Ui, yta: Rect) {
        let kant = Rect::from_x_y_ranges(yta.max.x - 6.0..=yta.max.x, yta.y_range());
        let r = ui.interact(kant, ui.scope_id().with("tradkant"), Sense::click_and_drag());
        if r.hovered() || r.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            ui.painter().vline(yta.max.x - 1.0, yta.y_range(), egui::Stroke::new(2.0, SVAG));
        }
        if let Some(p) = r.interact_pointer_pos().filter(|_| r.dragged()) {
            self.inst.utforskare_bredd = (p.x - yta.min.x).clamp(140.0, 700.0);
            self.inst.tradbredd_vald = true;
        }
        if r.double_clicked() {
            self.inst.tradbredd_vald = false;
        }
        if r.drag_stopped() || r.double_clicked() {
            self.inst.spara();
        }
    }

    // ---- svävande knappar ----

    /// Knapparna ovanpå bilden. De tonas bort när musen är stilla.
    pub fn kontroller(&mut self, ui: &mut Ui, o: Rect, topp: f32, upp: f32, k: &mut Vec<Kmd>) {
        let ctx = ui.ctx().clone();
        let mus = ctx.input(|i| i.pointer.latest_pos());
        // Läs rörelserna själva: lämnar musen fönstret direkt efteråt är läget redan tomt.
        let rord = ctx.input(|i| {
            i.events.iter().rev().find_map(|e| match e {
                egui::Event::PointerMoved(p) => Some(*p),
                egui::Event::PointerButton { pos, .. } => Some(*pos),
                _ => None,
            })
        });
        if rord.is_some() && rord != self.mus_sist {
            self.mus_sist = rord;
            self.ror = std::time::Instant::now();
        }
        let f = self.flik();
        let kvar = VILA.saturating_sub(self.ror.elapsed());
        let las = self.inst.fasta_knappar
            || f.vag.is_none()
            || f.fel.is_some()
            || Popup::is_any_open(&ctx)
            || mus.is_some_and(|m| self.kontrollytor.iter().any(|r| r.contains(m)));
        if !las && !kvar.is_zero() {
            ctx.request_repaint_after(kvar);
        }
        // Vid beskärning ska man kunna dra rutan över hela bilden.
        let syns = self.beskar.is_none() && (las || !kvar.is_zero());
        let styrka = ctx.animate_bool(egui::Id::unique("kontroller"), syns);
        let spelare = self.spelaren_behovs(&ctx, o, upp);
        let ps = ctx.animate_bool(egui::Id::unique("spelarfalt"), spelare);
        let mut ytor = vec![];
        if styrka > 0.0 {
            let mut ui = ui.new_child(UiBuilder::new().id_salt("kontroller").max_rect(o));
            ui.set_opacity(styrka);
            ytor = self.toppknappar(&mut ui, o, topp, k);
        }
        if ps > 0.0 {
            let mut ui = ui.new_child(UiBuilder::new().id_salt("spelarkontroller").max_rect(o));
            ui.set_opacity(ps);
            ytor.extend(self.spelare(&mut ui, o, upp, k));
        }
        if styrka == 0.0 && ps == 0.0 && self.helskarm {
            ctx.set_cursor_icon(CursorIcon::None);
        }
        self.kontrollytor = ytor;
    }

    /// Spelaren visas när musen är nära den, och en kort stund därefter.
    fn spelaren_behovs(&mut self, ctx: &egui::Context, o: Rect, upp: f32) -> bool {
        const DROJ: Duration = Duration::from_millis(700);
        if !self.paneler().spelare || self.beskar.is_some() {
            self.spelare_framme = false;
            return false;
        }
        let (mus, nere) = ctx.input(|i| (i.pointer.latest_pos(), i.pointer.any_down()));
        let nara = mus.is_some_and(|m| spelarruta(o, upp).expand2(vec2(40.0, 60.0)).contains(m));
        // Att dra bilden förbi ska inte ta fram den; att dra i tidslinjen ska hålla den kvar.
        let hall = self.spelare_framme && (nere || Popup::is_any_open(ctx));
        if self.inst.fasta_knappar || hall || (nara && (!nere || self.spelare_framme)) {
            self.spelare_framme = true;
            self.spelare_sist = std::time::Instant::now();
        } else if self.spelare_framme {
            let kvar = DROJ.saturating_sub(self.spelare_sist.elapsed());
            if kvar.is_zero() {
                self.spelare_framme = false;
            } else {
                ctx.request_repaint_after(kvar);
            }
        }
        self.spelare_framme
    }

    /// Meny och de vanligaste knapparna i högra hörnet. Vänstra hörnet lämnas fritt,
    /// så att datumet i en timelapsebild syns.
    fn toppknappar(&mut self, ui: &mut Ui, o: Rect, topp: f32, k: &mut Vec<Kmd>) -> Vec<Rect> {
        use Kmd::*;
        /// Luft mellan menyn och bildknapparna.
        const MELLAN: f32 = 12.0;
        let y = topp + 12.0;
        let f = self.flik();
        let lage = f.lage;
        let bild = lage == Lage::Bild && f.visad.is_some();
        let (andrad, vald) = (f.andrad(), self.vald().is_some());
        let mut knappar: Vec<(&'static str, Kmd, bool)> = vec![];
        if andrad {
            knappar.extend([("angra", Angra, true), ("spara", Spara, true)]);
        }
        if lage == Lage::Bild {
            knappar.extend([("rotera", Andra(Andring::RoteraMedurs), bild), ("beskar", Beskar, bild)]);
        }
        if lage == Lage::Galleri {
            knappar.push(("undermappar", Undermappar, true));
        }
        if lage != Lage::Senaste {
            knappar.push(("radera", TaBort, vald));
        }
        knappar.push((if self.helskarm { "helskarm-av" } else { "helskarm" }, Helskarm, true));

        let n = if self.helskarm { 1.0 } else { 2.0 };
        let b = (n + knappar.len() as f32) * KNAPP + MELLAN + 8.0;
        let platt = Rect::from_min_size(pos2(o.max.x - 12.0 - b, y), vec2(b, KNAPP + 8.0));
        platta(ui, platt, "knappar");
        let ruta = |i: f32| Rect::from_min_size(platt.min + vec2(4.0 + i * KNAPP, 4.0), vec2(KNAPP, KNAPP));

        let mr = ruta(0.0);
        let mut plats = ui.new_child(UiBuilder::new().id_salt("meny").max_rect(mr).layout(Layout::centered_and_justified(egui::Direction::TopDown)));
        tom_knapp(&mut plats, Color32::TRANSPARENT);
        MenuButton::from_button(Button::new("")).ui(&mut plats, |ui| self.huvudmeny(ui, k)).0.on_hover_text("Menu");
        let t = self.ikoner.hamta(ui.ctx(), "meny", 18.0);
        bild_i(ui, t, Rect::from_center_size(mr.center(), vec2(18.0, 18.0)), TEXT);
        if !self.helskarm && self.ikonknapp(ui, ruta(1.0), "mapp", true, self.trad_syns(), &tips(VisaUtforskare)) {
            k.push(VisaUtforskare);
        }
        let x = ruta(n).min.x + MELLAN / 2.0;
        ui.painter().line_segment([pos2(x, y + 10.0), pos2(x, y + KNAPP - 2.0)], Stroke::new(1.0, HOVER));
        for (i, (ikon, kmd, aktiv)) in knappar.into_iter().enumerate() {
            let r = ruta(n + i as f32).translate(vec2(MELLAN, 0.0));
            if self.ikonknapp(ui, r, ikon, aktiv, (kmd == Beskar && self.beskar.is_some()) || (kmd == Undermappar && self.inst.undermappar), &tips(kmd)) {
                k.push(kmd);
            }
        }

        let mut ytor = vec![platt];
        // Över miniatyrerna säger en rubrik vilken mapp man ser; över bilden står det i titelraden.
        if lage != Lage::Bild {
            let max = platt.min.x - o.min.x - 48.0;
            let g = korta(ui, &self.rubrik(), 14.0, max);
            let fri = self.trad_yta.map_or(o.min.x, |r| r.max.x.max(o.min.x));
            let vanster = Rect::from_min_size(pos2(fri + 12.0, y), vec2(g.size().x + 28.0, KNAPP + 8.0));
            platta(ui, vanster, "rubrik");
            ui.painter().galley(pos2(vanster.min.x + 14.0, vanster.center().y - g.size().y / 2.0), g, TEXT);
            ytor.push(vanster);
        }
        ytor
    }

    /// Filens namn, med dagmappen framför när undermappar är med.
    fn namn_med_dag(&self) -> String {
        let f = self.flik();
        let dag = f.vag.as_ref().filter(|_| self.inst.undermappar).and_then(|v| v.parent()).map(|m| format!("{} / ", filnamn(m)));
        format!("{}{}", dag.unwrap_or_default(), f.namn())
    }

    /// Rubriken över miniatyrerna och de senaste filerna.
    fn rubrik(&self) -> String {
        let f = self.flik();
        match f.lage {
            Lage::Galleri => {
                let mapp = f.mapp.as_ref().map(|m| filnamn(m)).unwrap_or_default();
                if self.listas() { mapp } else { format!("{mapp}   ({} images)", f.poster.len()) }
            }
            _ => "Rust-Vyer".into(),
        }
    }
    /// Bläddra, spela, tidslinje och hastighet på en platta längst ner.
    fn spelare(&mut self, ui: &mut Ui, o: Rect, upp: f32, k: &mut Vec<Kmd>) -> Option<Rect> {
        let (idx, n) = (self.flik().idx, self.flik().poster.len());
        let samma_tid = self.flik().klockslag.is_some();
        if n < 2 && !samma_tid {
            return None;
        }
        let r = spelarruta(o, upp);
        platta(ui, r, "spelare");
        let y = r.center().y;
        let ruta = |x: f32| Rect::from_center_size(pos2(x, y), vec2(KNAPP, KNAPP));
        // Namnet till vänster, om plattan är bred nog. Fast bredd, så att inget hoppar.
        let namnbredd = if r.width() < 640.0 { 0.0 } else { korta(ui, "8888-88-88 / 88-88-88.jpg", 13.0, 260.0).size().x + 14.0 };
        if namnbredd > 0.0 {
            let g = korta(ui, &self.namn_med_dag(), 13.0, namnbredd - 14.0);
            ui.painter().galley(pos2(r.min.x + 16.0, y - g.size().y / 2.0), g, TEXT);
        }
        let mitt = if self.bildspel.is_some() { "paus" } else { "spela" };
        // Över flera dagmappar finns också knappar för att byta dag.
        let dagar = self.flera_dagar() && r.width() >= 640.0;
        let skjut = if dagar { 34.0 } else { 0.0 };
        if dagar {
            for (ikon, x, kmd) in [("dagbak", 26.0, Kmd::ForraDag), ("dagfram", 162.0, Kmd::NastaDag)] {
                if self.ikonknapp(ui, ruta(r.min.x + namnbredd + x), ikon, true, false, &tips(kmd)) {
                    k.push(kmd);
                }
            }
            if self.ikonknapp(ui, ruta(r.max.x - 94.0), "klocka", true, samma_tid, &tips(Kmd::SammaKlockslag)) {
                k.push(Kmd::SammaKlockslag);
            }
        }
        for (ikon, x, kmd) in [("bakat", 26.0, Kmd::Foregaende), (mitt, 60.0, Kmd::Bildspel), ("framat", 94.0, Kmd::Nasta)] {
            if self.ikonknapp(ui, ruta(r.min.x + namnbredd + skjut + x), ikon, true, false, &tips(kmd)) {
                k.push(kmd);
            }
        }
        let under = self.inst.undermappar;
        if self.ikonknapp(ui, ruta(r.max.x - 26.0), "undermappar", true, under, "All subfolders") {
            let ctx = ui.ctx().clone();
            self.vaxla_undermappar(&ctx);
        }

        let runt = self.inst.runt;
        if self.ikonknapp(ui, ruta(r.max.x - 60.0), "slinga", true, runt, "Loop") {
            self.inst.runt = !runt;
            self.inst.spara();
        }

        let sek = self.inst.bildspel_sek;
        let text = format!("{}/s", hastighetstal(sek));
        let hr = Rect::from_center_size(pos2(r.max.x - 108.0 - skjut, y), vec2(52.0, 28.0));
        let mut plats = ui.new_child(UiBuilder::new().id_salt("hastighet").max_rect(hr).layout(Layout::centered_and_justified(egui::Direction::TopDown)));
        tom_knapp(&mut plats, HUVUD);
        MenuButton::from_button(Button::new(RichText::new(text).size(13.0)))
            .ui(&mut plats, |ui| {
                ui.set_min_width(130.0);
                for val in HASTIGHETER {
                    ui.radio_value(&mut self.inst.bildspel_sek, val, hastighetsnamn(val));
                }
            })
            .0
            .on_hover_text("Slideshow speed");

        // Platsen räknas på det bredaste talet, så att reglaget inte ändrar längd.
        let bredd = korta(ui, &format!("{n} / {n}"), 13.0, 200.0).size().x;
        ui.painter().text(pos2(hr.min.x - 12.0, y), Align2::RIGHT_CENTER, format!("{} / {n}", idx + 1), tema::typ(13.0), SVAG);
        let linje = Rect::from_min_max(pos2(r.min.x + namnbredd + 126.0 + 2.0 * skjut, y - 2.0), pos2(hr.min.x - bredd - 28.0, y + 2.0));
        self.tidslinje(ui, linje, idx, n);
        Some(r)
    }

    /// Reglaget för att dra sig genom alla bilder i listan.
    fn tidslinje(&mut self, ui: &Ui, r: Rect, idx: usize, n: usize) {
        if r.width() < 20.0 {
            return;
        }
        if n < 2 {
            return;
        }
        let svar = ui.interact(r.expand2(vec2(8.0, 12.0)), ui.scope_id().with("tidslinje"), Sense::click_and_drag());
        let x = r.min.x + r.width() * idx as f32 / (n - 1) as f32;
        let p = ui.painter();
        p.rect_filled(r, 2.0, HOVER);
        p.rect_filled(Rect::from_min_max(r.min, pos2(x, r.max.y)), 2.0, ACCENT);
        let stor = if svar.hovered() || svar.dragged() { 8.0 } else { 6.5 };
        p.circle_filled(pos2(x, r.center().y), stor, TEXT);
        if let Some(m) = svar.interact_pointer_pos().filter(|_| svar.dragged() || svar.clicked() || svar.is_pointer_button_down_on()) {
            let ny = (((m.x - r.min.x) / r.width()).clamp(0.0, 1.0) * (n - 1) as f32).round() as usize;
            if ny != idx {
                self.ga_till(ny);
            }
        }
    }

    /// En svävande ikonknapp; `pa` visar att ett val är påslaget. Svarar om den klickades.
    fn ikonknapp(&mut self, ui: &Ui, r: Rect, ikon: &'static str, aktiv: bool, pa: bool, tips: &str) -> bool {
        let svar = ui.interact(r, ui.scope_id().with(("knapp", ikon)), Sense::click());
        if svar.hovered() && aktiv {
            ui.painter().rect_filled(r, 8.0, HOVER);
        }
        let farg = match (aktiv, pa) {
            (false, _) => Color32::from_gray(0x5E),
            (_, true) => ACCENT,
            _ => TEXT,
        };
        let t = self.ikoner.hamta(ui.ctx(), ikon, 18.0);
        bild_i(ui, t, Rect::from_center_size(r.center(), vec2(18.0, 18.0)), farg);
        svar.on_hover_text(tips).clicked() && aktiv
    }

    // ---- menyer ----

    fn huvudmeny(&self, ui: &mut Ui, k: &mut Vec<Kmd>) {
        use Kmd::*;
        let f = self.flik();
        let bild = f.lage == Lage::Bild && f.visad.is_some();
        let lista = !f.poster.is_empty();
        let vald = self.vald().is_some();
        ui.set_min_width(250.0);
        rad(ui, k, Oppna, true, None);
        rad(ui, k, OppnaMapp, true, None);
        rad(ui, k, Senaste, true, None);
        rad(ui, k, Undermappar, true, Some(self.inst.undermappar));
        ui.separator();
        undermeny(ui, "File", |ui| {
            rad(ui, k, Spara, bild && f.andrad(), None);
            rad(ui, k, SparaSom, bild, None);
            rad(ui, k, BytNamn, vald, None);
            rad(ui, k, VisaIUtforskaren, vald || f.mapp.is_some(), None);
            ui.separator();
            rad(ui, k, GaTill, lista, None);
            self.sorteringsmeny(ui, k);
            rad(ui, k, Filtrera, f.mapp.is_some(), None);
            rad(ui, k, LasOm, f.mapp.is_some(), None);
            ui.separator();
            for c in [Foregaende, Nasta, Hopp(-10), Hopp(10), Forsta, Sista] {
                rad(ui, k, c, lista, None);
            }
            ui.separator();
            rad(ui, k, NyttFonster, true, None);
        });
        undermeny(ui, "Edit", |ui| {
            rad(ui, k, KopieraFil, vald, None);
            rad(ui, k, KopieraBild, bild, None);
            rad(ui, k, KlistraIn, true, None);
            rad(ui, k, TaBort, vald, None);
            ui.separator();
            rad(ui, k, Angra, f.andrad(), None);
            rad(ui, k, GorOm, f.hist.as_ref().is_some_and(|h| h.kan_gora_om()), None);
            ui.separator();
            for a in [Andring::RoteraMedurs, Andring::RoteraMoturs, Andring::Rotera180] {
                rad(ui, k, Andra(a), bild, None);
            }
            ui.separator();
            rad(ui, k, Beskar, bild, None);
            rad(ui, k, AndraStorlek, bild, None);
            rad(ui, k, Andra(Andring::SpeglaH), bild, None);
            rad(ui, k, Andra(Andring::SpeglaV), bild, None);
        });
        undermeny(ui, "Adjustments", |ui| {
            for a in [Andring::Gra, Andring::AutoJustera, Andring::Normalisera, Andring::Invertera] {
                rad(ui, k, Andra(a), bild, None);
            }
        });
        undermeny(ui, "View", |ui| {
            rad(ui, k, Helskarm, true, None);
            ui.separator();
            for c in [NyFlik, StangFlik, ForraFliken, NastaFlik] {
                rad(ui, k, c, true, None);
            }
            ui.separator();
            for c in [Aterstall, Zoom100, ZoomaIn, ZoomaUt] {
                rad(ui, k, c, bild, None);
            }
            ui.separator();
            rad(ui, k, Kantutjamning, true, Some(self.inst.kantutjamning));
            rad(ui, k, Rutmonster, true, Some(self.inst.rutmonster));
            ui.separator();
            rad(ui, k, Bildspel, bild, Some(self.bildspel.is_some()));
            rad(ui, k, ForraDag, self.flera_dagar(), None);
            rad(ui, k, NastaDag, self.flera_dagar(), None);
            rad(ui, k, SammaKlockslag, self.flera_dagar(), Some(f.klockslag.is_some()));
            ui.separator();
            rad(ui, k, Karta, f.visad.as_ref().is_some_and(|v| v.1.meta.gps.is_some()), None);
        });
        undermeny(ui, "Panels", |ui| self.panelmeny(ui, k));
        ui.separator();
        for c in [Installningar, Kortkommandon, Om, Avsluta] {
            rad(ui, k, c, true, None);
        }
    }

    fn sorteringsmeny(&self, ui: &mut Ui, k: &mut Vec<Kmd>) {
        ui.menu_button("     Sort", |ui| {
            ui.set_min_width(200.0);
            for s in SORTERINGAR {
                rad(ui, k, Kmd::Sortera(s), true, Some(self.inst.sortering == s));
            }
            ui.separator();
            rad(ui, k, Kmd::Stigande, true, Some(!self.inst.fallande));
            rad(ui, k, Kmd::Fallande, true, Some(self.inst.fallande));
        });
    }

    fn panelmeny(&self, ui: &mut Ui, k: &mut Vec<Kmd>) {
        use Kmd::*;
        let (i, p) = (&self.inst, self.paneler());
        for (c, pa) in [
            (VisaUtforskare, self.trad_syns()),
            (VisaMetadataDock, i.metadata_dock),
            (VisaStatus, i.statusrad),
            (FastaKnappar, i.fasta_knappar),
        ] {
            rad(ui, k, c, true, Some(pa));
        }
        ui.separator();
        for (c, pa) in [
            (VisaSpelare, p.spelare),
            (VisaOversikt, p.oversikt),
            (VisaRemsa, p.remsa),
            (VisaGalleri, self.flik().lage == Lage::Galleri),
            (VisaMetadata, p.metadata),
            (VisaInfo, p.info),
            (VisaHistogram, p.histogram),
        ] {
            rad(ui, k, c, true, Some(pa));
        }
        ui.separator();
        rad(ui, k, DoljAllt, true, Some(!self.helskarm && i.dolj_allt));
    }

    /// Högerklicksmenyn på bilden.
    pub fn bildmeny(&self, ui: &mut Ui, k: &mut Vec<Kmd>) {
        use Kmd::*;
        ui.set_min_width(250.0);
        for c in [Oppna, VisaGalleri, VisaInfo] {
            rad(ui, k, c, true, None);
        }
        undermeny(ui, "Rating", |ui| {
            let nu = self.flik().visad.as_ref().map_or(0, |v| v.1.meta.betyg);
            for n in (0..=5).rev() {
                rad(ui, k, Betyg(n), true, Some(n == nu));
            }
        });
        ui.separator();
        undermeny(ui, "Panels", |ui| self.panelmeny(ui, k));
        self.sorteringsmeny(ui, k);
        ui.separator();
        for c in [KopieraFil, KopieraBild, KlistraIn, BytNamn, TaBort] {
            rad(ui, k, c, true, None);
        }
        ui.separator();
        for c in [Andra(Andring::RoteraMedurs), Andra(Andring::RoteraMoturs), Andra(Andring::SpeglaH), Beskar, AndraStorlek] {
            rad(ui, k, c, true, None);
        }
        ui.separator();
        for c in [VisaIUtforskaren, Aterstall, Zoom100, Bildspel, Helskarm, Installningar] {
            rad(ui, k, c, true, None);
        }
    }

    // ---- rader och paneler ----

    fn statusrad(&self, ui: &mut Ui) {
        let f = self.flik();
        let o = ui.max_rect();
        let mut hoger = vec![];
        if !f.poster.is_empty() {
            hoger.push(format!("{} of {}", f.idx + 1, f.poster.len()));
        }
        if let Some(px) = f.px().filter(|_| f.lage == Lage::Bild) {
            hoger.push(format!("{} x {}", px.width(), px.height()));
            hoger.push(format!("{:.0}%", self.zoom_procent()));
            if let Some(p) = f.poster.get(f.idx) {
                hoger.push(tema::storlek(p.storlek));
            }
        }
        let y = o.center().y;
        let vag = self.vald().or(f.mapp.clone()).map(|p| p.display().to_string()).unwrap_or_default();
        ui.painter().text(pos2(o.min.x + 12.0, y), Align2::LEFT_CENTER, vag, tema::typ(13.0), SVAG);
        ui.painter().text(pos2(o.max.x - 12.0, y), Align2::RIGHT_CENTER, hoger.join("     "), tema::typ(13.0), TEXT);
    }

    fn flikrad(&mut self, ui: &mut Ui) {
        let o = ui.max_rect().shrink2(vec2(6.0, 4.0));
        let b = (o.width() / self.flikar.len() as f32).min(240.0);
        let (mut byt, mut stang) = (None, None);
        for (i, f) in self.flikar.iter().enumerate() {
            let r = Rect::from_min_size(pos2(o.min.x + i as f32 * b, o.min.y), vec2(b - 4.0, o.height()));
            let vald = i == self.aktiv;
            let svar = ui.interact(r, ui.scope_id().with(("flik", f.id)), Sense::click());
            let p = ui.painter_at(r);
            if vald {
                p.rect_filled(r, 8.0, HUVUD);
            } else if svar.hovered() {
                p.rect_filled(r, 8.0, LINJE);
            }
            let namn = format!("{}{}", f.namn(), if f.andrad() { "*" } else { "" });
            let g = korta(ui, &namn, 14.0, b - 48.0);
            p.galley(pos2(r.min.x + 12.0, r.center().y - g.size().y / 2.0), g, TEXT);
            let x = Rect::from_center_size(pos2(r.max.x - 15.0, r.center().y), vec2(22.0, 22.0));
            let xs = ui.interact(x, ui.scope_id().with(("stang", f.id)), Sense::click());
            kryss(&p, x.center(), 4.0, if xs.hovered() { Color32::WHITE } else { SVAG });
            if xs.clicked() || svar.middle_clicked() {
                stang = Some(i);
            } else if svar.clicked() {
                byt = Some(i);
            }
        }
        if let Some(i) = byt {
            self.byt_flik(i);
        }
        if let Some(i) = stang {
            self.stang_flik(ui.ctx(), i);
        }
    }
    fn utforskare(&mut self, ui: &mut Ui, k: &mut Vec<Kmd>) {
        let o = ui.max_rect();
        // Allt ritas på fasta platser; utan detta krymper panelen till innehållet.
        ui.expand_to_include_rect(o);
        if dockhuvud(ui, "File Explorer") {
            k.push(Kmd::VisaUtforskare);
        }
        // Piltangenterna följer det senaste klicket: i panelen eller utanför.
        if let Some(p) = ui.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten()) {
            self.trad.fokus = o.contains(p);
        }
        let ctx = ui.ctx().clone();
        let hr = Rect::from_min_size(pos2(o.min.x + 8.0, o.min.y + 40.0), vec2(o.width() - 16.0, 30.0));

        // Vad trädet ska visa. `Some(None)` = hela datorn.
        let mut byt: Option<Option<PathBuf>> = None;
        let hela = ui.max_rect();
        self.trad_yta = Some(hela);
        // Rullar man själv släpper trädet sitt försök att hålla den valda raden i bild.
        if ui.input(|i| i.pointer.hover_pos().is_some_and(|p| hela.contains(p)) && i.events.iter().any(|e| matches!(e, egui::Event::MouseWheel { .. }))) {
            self.trad.rulla_till = None;
            self.trad.visa_rad = None;
        }
        let mut valj = false;
        let mut rensa = false;
        let har_historik = !self.inst.trad_rotter.is_empty();
        let rot = self.inst.trad_rot.clone();
        let rotnamn = rot.as_deref().map(rotetikett).unwrap_or_default();
        {
            let mut rubrik = ui.new_child(egui::UiBuilder::new().max_rect(hr.shrink2(vec2(0.0, 2.0))));
            rubrik.spacing_mut().interact_size.y = 26.0;
            let visat = if rot.is_some() { rotnamn.as_str() } else { "This PC" };
            rubrik.horizontal(|rubrik| {
            let kryss = if har_historik { 32.0 } else { 0.0 };
            let svar = egui::ComboBox::from_id_salt("trad_rot")
                .selected_text(visat)
                .width(hr.width() - kryss)
                .truncate()
                .show_ui(rubrik, |ui| {
                    if ui.selectable_label(rot.is_none(), "This PC").clicked() {
                        byt = Some(None);
                    }
                    for p in &self.inst.trad_rotter {
                        let vald = rot.as_deref().is_some_and(|r| samma(r, p));
                        if ui.selectable_label(vald, rotetikett(p)).on_hover_text(p.display().to_string()).clicked() {
                            byt = Some(Some(p.clone()));
                        }
                    }
                    ui.separator();
                    valj = ui.selectable_label(false, "Choose folder…").clicked();
                });
            if let Some(r) = &rot {
                svar.response.on_hover_text(r.display().to_string());
            }
            if har_historik {
                let knapp = egui::Button::new("×").min_size(vec2(26.0, 26.0));
                rensa = rubrik.add(knapp).on_hover_text("Clear folder list").clicked();
            }
            });
        }

        let aktiv = self.trad.markor.clone().or_else(|| self.vald()).or_else(|| self.flik().mapp.clone());
        let mut klick: Option<(PathBuf, bool, bool, bool, bool)> = None;
        let mut mal_y = None;
        let mut framme = false;
        let rullat;
        {
            // Trädet plattas ut till synliga rader; bara de som får plats ritas.
            let rader = self.trad.rader(rot.as_deref().map(|p| (p, rotnamn.as_str())));
            let yta = Rect::from_min_max(pos2(o.min.x, hr.max.y + 6.0), o.max);
            let djupast = rader.iter().map(|r| r.0).max().unwrap_or(0).max(1);
            let indrag = if self.inst.tradbredd_vald { ((o.width() - 190.0) / djupast as f32).clamp(5.0, 20.0) } else { INDRAG };
            let max_y = (rader.len() as f32 * RAD - yta.height()).max(0.0);
            let rad_av = |m: &Path| rader.iter().position(|r| samma(r.1, m));
            let mut sa = ScrollArea::vertical().auto_shrink(false).id_salt("trad");
            if let Some(i) = self.trad.rulla_till.as_deref().and_then(&rad_av) {
                let y = (i as f32 * RAD - yta.height() / 3.0).clamp(0.0, max_y);
                sa = sa.vertical_scroll_offset(y);
                mal_y = Some(y);
            } else if let Some(i) = self.trad.visa_rad.as_deref().and_then(&rad_av) {
                // Vid tangentbläddring rullas bara så mycket att raden syns.
                let y = i as f32 * RAD;
                if y < self.trad.rullat {
                    sa = sa.vertical_scroll_offset(y);
                } else if y + RAD > self.trad.rullat + yta.height() {
                    sa = sa.vertical_scroll_offset((y + RAD - yta.height()).clamp(0.0, max_y));
                }
            }
            let mut inre = ui.new_child(egui::UiBuilder::new().max_rect(yta));
            inre.set_clip_rect(yta);
            inre.spacing_mut().item_spacing.y = 0.0;
            let ut = sa.show_rows(&mut inre, RAD, rader.len(), |ui, synliga| {
                for i in synliga {
                    let (djup, vag, namn, mapp) = rader[i];
                    let (r, svar) = ui.allocate_exact_size(vec2(ui.available_width(), RAD), Sense::click());
                    let p = ui.painter_at(r);
                    if aktiv.as_deref().is_some_and(|a| samma(a, vag)) {
                        p.rect_filled(r.shrink2(vec2(6.0, 1.0)), 7.0, VALD);
                    } else if svar.hovered() {
                        p.rect_filled(r.shrink2(vec2(6.0, 1.0)), 7.0, HUVUD);
                    }
                    let x = r.min.x + 17.0 + djup as f32 * indrag;
                    let y = r.center().y;
                    let oppen = self.trad.oppna.contains(vag);
                    if mapp {
                        pil(&p, pos2(x, y), oppen);
                        mappikon(&p, pos2(x + 21.0, y));
                    } else {
                        bildikon(&p, pos2(x + 21.0, y));
                    }
                    let g = korta(ui, namn, 14.0, r.max.x - x - 46.0);
                    p.galley(pos2(x + 35.0, y - g.size().y / 2.0), g, TEXT);
                    let pa_pilen = svar.interact_pointer_pos().is_some_and(|q| q.x < x + 11.0);
                    if svar.clicked() || svar.middle_clicked() {
                        klick = Some((vag.to_path_buf(), mapp, mapp && pa_pilen, svar.middle_clicked(), svar.double_clicked()));
                    }
                    if mapp {
                        svar.context_menu(|ui| {
                            if ui.button("Show only this folder").clicked() {
                                byt = Some(Some(vag.to_path_buf()));
                                ui.close();
                            }
                            if rot.is_some() && ui.button("Show This PC").clicked() {
                                byt = Some(None);
                                ui.close();
                            }
                        });
                    }
                }
            });
            rullat = ut.state.clamped_offset().y;
            // Mapparna laddas efter hand och listan växer: fortsätt tills den verkligen är framme.
            if let Some(y) = mal_y {
                framme = (rullat - y).abs() < 1.0 && self.trad.barn.values().all(|b| b.is_some());
                if !framme {
                    ui.ctx().request_repaint_after(std::time::Duration::from_millis(30));
                }
            }
        }
        self.trad.rullat = rullat;
        self.trad.visa_rad = None;
        if framme {
            self.trad.rulla_till = None;
        }
        if let Some((vag, mapp, bara_pil, ny_flik, dubbel)) = klick {
            // Ett klick på en mapp visar miniatyrerna, pilen fäller ut och in,
            // dubbelklick gör båda.
            if mapp && !ny_flik {
                let var_oppen = self.trad.oppna.contains(&vag);
                if bara_pil || dubbel {
                    if var_oppen {
                        self.trad.oppna.remove(&vag);
                    } else {
                        self.oppna_gren(&ctx, &vag);
                    }
                } else {
                    self.oppna_mapp(&ctx, &vag);
                    // Att visa mappen ska inte fälla ut den.
                    if !var_oppen {
                        self.trad.oppna.remove(&vag);
                    }
                }
                self.trad.rulla_till = None;
            } else {
                if ny_flik {
                    self.ny_flik(&ctx, Lage::Bild);
                }
                if mapp { self.oppna_mapp(&ctx, &vag) } else { self.oppna(&ctx, &vag) }
                self.trad.rulla_till = None;
            }
        }
        if rensa {
            self.inst.trad_rotter.clear();
            byt = Some(None);
        }
        if let Some(p) = byt {
            self.satt_tradrot(&ctx, p);
        }
        if valj {
            self.valj_tradrot(&ctx);
        }
    }

    fn metadata_dock(&self, ui: &mut Ui, k: &mut Vec<Kmd>) {
        if dockhuvud(ui, "Metadata Info") {
            k.push(Kmd::VisaMetadataDock);
        }
        let o = ui.max_rect();
        ui.expand_to_include_rect(o);
        let yta = Rect::from_min_max(o.min + vec2(14.0, 42.0), o.max);
        let mut inre = ui.new_child(egui::UiBuilder::new().max_rect(yta));
        inre.set_clip_rect(yta);
        ScrollArea::vertical().auto_shrink(false).id_salt("metadata").show(&mut inre, |ui| {
            uppgiftsrader(ui, &self.uppgifter());
        });
    }

    /// Allt om filen, grupperat. En rad utan värde är en rubrik.
    pub fn uppgifter(&self) -> Vec<(String, String)> {
        let f = self.flik();
        let mut v: Vec<(String, String)> = vec![];
        let Some((vag, b)) = &f.visad else { return v };
        let mut rad = |n: &str, t: String| v.push((n.to_string(), t));
        rad("File", String::new());
        rad("Name", filnamn(vag));
        rad("Folder", vag.parent().map(|m| m.display().to_string()).unwrap_or_default());
        if let Some(p) = f.poster.get(f.idx).filter(|p| samma(&p.path, vag)) {
            rad("Size", format!("{} ({} bytes)", tema::storlek(p.storlek), p.storlek));
            rad("Created", tema::datum(p.skapad));
            rad("Modified", tema::datum(p.andrad));
        }
        rad("Image", String::new());
        let (w, h) = (b.px.width(), b.px.height());
        rad("Resolution", format!("{w} x {h}"));
        rad("Megapixels", format!("{:.1}", (w * h) as f64 / 1e6));
        let (mut a, mut c) = (w, h);
        while c > 0 {
            (a, c) = (c, a % c);
        }
        let a = a.max(1);
        rad("Aspect ratio", if w / a <= 64 { format!("{}:{}", w / a, h / a) } else { format!("{:.2}:1", w as f64 / h.max(1) as f64) });
        if b.rutor.len() > 1 {
            rad("Frames", b.rutor.len().to_string());
        }
        v.extend(b.meta.fil.iter().cloned());
        v.extend(b.meta.falt.iter().cloned());
        v
    }

    // ---- dialogrutor ----

    pub fn visa_dialog(&mut self, ctx: &Context) {
        let Some(mut d) = self.dialog.take() else { return };
        let ny = std::mem::take(&mut self.dialog_ny);
        let enter = ctx.input(|i| i.key_pressed(Key::Enter));
        let mut stang = false;
        // Det som ska hända när rutan stängts.
        let mut gor: Option<Box<dyn FnOnce(&mut App, &Context)>> = None;

        let svar = egui::Modal::new(egui::Id::unique("dialog"))
            .frame(Frame::popup(&ctx.global_style()).inner_margin(Margin::same(18)).corner_radius(14))
            .show(ctx, |ui| {
            ui.set_max_width(560.0);
            match &mut d {
                Dialog::Osparat(a) => {
                    ui.heading("Save Image?");
                    ui.label(format!("{} has unsaved changes.", self.flik().namn()));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let a = a.clone();
                        if knapp(ui, "Save", ny) {
                            stang = true;
                            gor = Some(Box::new(move |s, c| {
                                let Some(v) = s.flik().vag.clone() else { return };
                                let ok = if edit::kan_sparas(&v) { s.spara_till(c, &v) } else { s.spara_som(c) };
                                if ok {
                                    s.utfor(c, a);
                                }
                            }));
                        } else if ui.button("Discard").clicked() {
                            stang = true;
                            gor = Some(Box::new(move |s, c| s.utfor(c, a)));
                        } else if ui.button("Cancel").clicked() {
                            stang = true;
                        }
                    });
                }
                Dialog::SkrivOver => {
                    ui.heading("Overwrite File?");
                    ui.label(format!("Replace {} with the edited image?", self.flik().namn()));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Overwrite").clicked() {
                            stang = true;
                            gor = Some(Box::new(|s, c| {
                                if let Some(v) = s.flik().vag.clone() {
                                    s.spara_till(c, &v);
                                }
                            }));
                        } else if ui.button("Save As…").clicked() {
                            stang = true;
                            gor = Some(Box::new(|s, c| {
                                s.spara_som(c);
                            }));
                        } else if knapp(ui, "Cancel", ny) {
                            stang = true;
                        }
                    });
                }
                Dialog::TaBort { vag, for_alltid } => {
                    ui.heading(if *for_alltid { "Permanently Delete?" } else { "Delete File" });
                    if *for_alltid {
                        ui.label(format!(
                            "{} is on a drive without a recycle bin. It will be deleted for good and cannot be restored.",
                            vag.display()
                        ));
                    } else {
                        ui.label(format!("Move {} to the recycle bin?", filnamn(vag)));
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        // Vid riktig radering är No förvalt.
                        let ja = if *for_alltid { ui.button("Delete Permanently").clicked() } else { knapp(ui, "Yes", ny) };
                        let nej = if *for_alltid { knapp(ui, "No", ny) } else { ui.button("No").clicked() };
                        if ja {
                            stang = true;
                            let (v, f) = (vag.clone(), *for_alltid);
                            gor = Some(Box::new(move |s, c| s.ta_bort(c, &v, f)));
                        } else if nej {
                            stang = true;
                        }
                    });
                }
                Dialog::BytNamn { vag, text } => {
                    ui.heading("Rename File");
                    let r = ui.add(egui::TextEdit::singleline(text).desired_width(380.0));
                    if ny {
                        r.request_focus();
                    }
                    if ok_avbryt(ui, enter, &mut stang) {
                        let (v, t) = (vag.clone(), text.clone());
                        gor = Some(Box::new(move |s, c| s.byt_namn(c, &v, &t)));
                    }
                }
                Dialog::GaTill(n) => {
                    let max = self.flik().poster.len().max(1);
                    ui.heading("Go To Image");
                    ui.horizontal(|ui| {
                        let r = ui.add(egui::DragValue::new(n).range(1..=max));
                        if ny {
                            r.request_focus();
                        }
                        ui.label(format!("of {max}"));
                    });
                    if ok_avbryt(ui, enter, &mut stang) {
                        let i = n.saturating_sub(1);
                        gor = Some(Box::new(move |s, _| s.ga_till(i)));
                    }
                }
                Dialog::Filter(t) => {
                    ui.heading("Find & Filter");
                    let r = ui.add(egui::TextEdit::singleline(t).hint_text("part of the file name").desired_width(380.0));
                    if ny {
                        r.request_focus();
                    }
                    if r.changed() || ny {
                        self.satt_filter(t);
                    }
                    ui.colored_label(SVAG, format!("{} of {} files", self.flik().poster.len(), self.flik().alla.len()));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("OK").clicked() || enter {
                            stang = true;
                            if !t.is_empty() {
                                gor = Some(Box::new(|s, _| s.visa_filtrerade()));
                            }
                        }
                        if ui.button("Clear Filter").clicked() {
                            stang = true;
                            gor = Some(Box::new(|s, _| s.satt_filter("")));
                        }
                    });
                }
                Dialog::Storlek { w, h, las, orig } => {
                    ui.heading("Resize Image");
                    let [ow, oh] = *orig;
                    let max = 30_000usize;
                    let fw = ui.horizontal(|ui| {
                        ui.label("Width");
                        ui.add(egui::DragValue::new(w).range(1..=max).suffix(" px")).changed()
                    });
                    if fw.inner && *las {
                        *h = ((*w * oh) as f64 / ow as f64).round().max(1.0) as usize;
                    }
                    let fh = ui.horizontal(|ui| {
                        ui.label("Height");
                        ui.add(egui::DragValue::new(h).range(1..=max).suffix(" px")).changed()
                    });
                    if fh.inner && *las {
                        *w = ((*h * ow) as f64 / oh as f64).round().max(1.0) as usize;
                    }
                    ui.checkbox(las, "Keep proportions");
                    ui.colored_label(SVAG, format!("Original: {ow} x {oh}"));
                    if *w * *h > 200_000_000 {
                        ui.colored_label(Color32::from_rgb(255, 150, 90), "Too large (max 200 megapixels)");
                    } else if ok_avbryt(ui, enter, &mut stang) {
                        let (w, h) = (*w, *h);
                        gor = Some(Box::new(move |s, _| {
                            if let Some(px) = s.flik().px().filter(|p| p.resolution() != [w, h]) {
                                s.ersatt(edit::skala(&px, w, h));
                            }
                        }));
                    }
                }
                Dialog::Installningar => {
                    let i = &mut self.inst;
                    ui.heading("Settings");
                    egui::Grid::new("inst").num_columns(2).spacing([24.0, 6.0]).show(ui, |ui| {
                        ui.label("Slideshow delay");
                        ui.add(egui::DragValue::new(&mut i.bildspel_sek).range(0.02..=3600.0).speed(0.1).suffix(" s"));
                        ui.end_row();
                        ui.label("JPEG quality");
                        ui.add(egui::DragValue::new(&mut i.jpg_kvalitet).range(1..=100));
                        ui.end_row();
                        ui.label("Image cache (after restart)");
                        ui.add(egui::DragValue::new(&mut i.cache_mb).range(64..=8192).suffix(" MB"));
                        ui.end_row();
                        ui.label("Thumbnail strip height");
                        ui.add(egui::DragValue::new(&mut i.mini_hojd).range(32.0..=200.0).suffix(" px"));
                        ui.end_row();
                        ui.label("Thumbnail preview size");
                        ui.add(egui::DragValue::new(&mut i.galleri_storlek).range(48.0..=400.0).suffix(" px"));
                        ui.end_row();
                    });
                    ui.checkbox(&mut i.runt, "Loop images");
                    ui.checkbox(&mut i.esc_stanger, "Close on Esc");
                    ui.checkbox(&mut i.oppna_senaste, "Open last image on startup");
                    ui.checkbox(&mut i.sok_uppdateringar, "Check for updates on startup (contacts GitHub)");
                    ui.checkbox(&mut i.kantutjamning, "Anti aliasing");
                ui.checkbox(&mut i.gom_tradet, "Auto-hide File Explorer (shows at left edge)");
                    ui.add_space(8.0);
                    if ui.button("Close").clicked() || enter {
                        stang = true;
                        gor = Some(Box::new(|s, _| s.inst.spara()));
                    }
                }
                Dialog::Kortkommandon => {
                    ui.heading("Keyboard Shortcuts");
                    ScrollArea::vertical().max_height(480.0).show(ui, |ui| {
                        egui::Grid::new("tangenter").num_columns(2).striped(true).spacing([40.0, 4.0]).show(ui, |ui| {
                            for (c, m, t) in TANGENTER {
                                ui.label(c.namn());
                                ui.label(tangentnamn(*m, *t));
                                ui.end_row();
                            }
                            for (a, b) in [
                                ("Zoom", "Mouse wheel"),
                                ("Previous/Next File", "Ctrl+Mouse wheel, mouse back/forward"),
                                ("Fullscreen", "Double click"),
                            ] {
                                ui.label(a);
                                ui.label(b);
                                ui.end_row();
                            }
                        });
                    });
                    ui.add_space(8.0);
                    stang |= ui.button("Close").clicked() || enter;
                }
                Dialog::Om => {
                    ui.heading(format!("Rust-Vyer {}", env!("CARGO_PKG_VERSION")));
                    ui.label("A small and fast image viewer written in Rust.");
                    ui.label("Keyboard shortcuts follow nomacs (nomacs.org). License: GPL-3.0-or-later.");
                    ui.add_space(8.0);
                    match &self.uppdatering {
                        Some((ny, hamtar)) => {
                            ui.label(format!("Version {} is available", ny.version));
                            if *hamtar {
                                ui.label("Downloading…");
                            } else if ui.button("Update").clicked() {
                                let ny = ny.clone();
                                stang = true;
                                gor = Some(Box::new(move |s, c| s.uppdatera(c, ny)));
                            }
                        }
                        None => {
                            if ui.button("Check for updates").clicked() {
                                gor = Some(Box::new(|s, c| s.sok_uppdatering(c)));
                            }
                            if let Some(t) = &self.koll {
                                ui.label(t);
                            }
                        }
                    }
                    ui.add_space(8.0);
                    stang |= ui.button("Close").clicked() || enter;
                }
            }
        });
        if svar.should_close() {
            stang = true;
        }
        if !stang {
            // En åtgärd kan ha öppnat en ny ruta; den går före.
            self.dialog.get_or_insert(d);
        }
        if let Some(g) = gor {
            g(self, ctx);
        }
    }
}

// ---- små byggstenar ----

fn ok_avbryt(ui: &mut Ui, enter: bool, stang: &mut bool) -> bool {
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        let ok = ui.button("OK").clicked() || enter;
        *stang |= ok || ui.button("Cancel").clicked();
        ok
    })
    .inner
}

/// Förvald knapp: får fokus så att Enter eller mellanslag trycker på den.
fn knapp(ui: &mut Ui, t: &str, fokus: bool) -> bool {
    let r = ui.button(t);
    if fokus {
        r.request_focus();
    }
    if r.has_focus() {
        ui.painter().rect_stroke(r.rect.expand(1.0), 7.0, Stroke::new(1.5, ACCENT), StrokeKind::Outside);
    }
    r.clicked()
}

/// Rubrikrad i en dockad panel. Sant om krysset trycktes.
fn dockhuvud(ui: &Ui, namn: &str) -> bool {
    let o = ui.max_rect();
    let y = o.min.y + 20.0;
    ui.painter().text(pos2(o.min.x + 14.0, y), Align2::LEFT_CENTER, namn, tema::typ(14.0), SVAG);
    let x = Rect::from_center_size(pos2(o.max.x - 18.0, y), vec2(24.0, 24.0));
    let svar = ui.interact(x, ui.scope_id().with((namn, "stang")), Sense::click());
    kryss(ui.painter(), x.center(), 3.5, if svar.hovered() { Color32::WHITE } else { SVAG });
    svar.clicked()
}

/// Text på en rad, avkortad med … om den inte ryms.
pub fn korta(ui: &Ui, t: &str, s: f32, max: f32) -> std::sync::Arc<egui::Galley> {
    let mut j = egui::text::LayoutJob::simple_singleline(t.to_string(), tema::typ(s), TEXT);
    j.wrap = egui::text::TextWrapping::truncate_at_width(max.max(8.0));
    ui.painter().layout_job(j)
}

pub fn bild_i(ui: &Ui, t: egui::TextureId, r: Rect, farg: Color32) {
    ui.painter().image(t, r, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), farg);
}

fn kryss(p: &egui::Painter, c: Pos2, r: f32, farg: Color32) {
    let s = Stroke::new(1.0, farg);
    p.line_segment([c + vec2(-r, -r), c + vec2(r, r)], s);
    p.line_segment([c + vec2(-r, r), c + vec2(r, -r)], s);
}

fn pil(p: &egui::Painter, c: Pos2, oppen: bool) {
    let v = if oppen {
        vec![c + vec2(-4.0, -2.0), c + vec2(4.0, -2.0), c + vec2(0.0, 2.5)]
    } else {
        vec![c + vec2(-2.0, -4.0), c + vec2(2.5, 0.0), c + vec2(-2.0, 4.0)]
    };
    p.add(Shape::convex_polygon(v, SVAG, Stroke::NONE));
}

fn mappikon(p: &egui::Painter, c: Pos2) {
    p.rect_filled(Rect::from_min_max(c + vec2(-7.5, -6.0), c + vec2(0.0, 0.0)), 2.0, ACCENT);
    p.rect_filled(Rect::from_min_max(c + vec2(-7.5, -3.5), c + vec2(7.5, 6.0)), 2.0, ACCENT);
}

fn bildikon(p: &egui::Painter, c: Pos2) {
    p.rect_stroke(Rect::from_center_size(c, vec2(14.0, 11.0)), 2.5, Stroke::new(1.3, SVAG), StrokeKind::Middle);
    p.add(Shape::line(vec![c + vec2(-5.0, 3.0), c + vec2(-1.5, -1.0), c + vec2(1.0, 1.5), c + vec2(3.0, 0.0), c + vec2(5.5, 3.0)], Stroke::new(1.3, SVAG)));
}

/// Mörk rundad platta bakom svävande knappar. Tar emot klick så att de inte går till bilden under.
fn platta(ui: &Ui, r: Rect, namn: &str) {
    ui.interact(r, ui.scope_id().with(("platta", namn)), Sense::click_and_drag());
    ui.painter().rect_filled(r, 12.0, HUD_LATT);
}

/// En menyknapp utan ram som fyller sin plats.
fn tom_knapp(ui: &mut Ui, farg: Color32) {
    ui.spacing_mut().button_padding = vec2(0.0, 0.0);
    let v = &mut ui.visuals_mut().widgets;
    v.inactive.weak_bg_fill = farg;
    v.inactive.bg_stroke = Stroke::NONE;
    for w in [&mut v.inactive, &mut v.hovered, &mut v.active, &mut v.open] {
        w.corner_radius = 8.into();
    }
}

fn spelarruta(o: Rect, upp: f32) -> Rect {
    Rect::from_center_size(pos2(o.center().x, o.max.y - upp - 42.0), vec2((o.width() - 24.0).min(1100.0), 52.0))
}

/// Etikett och värde per rad; rubrikerna står för sig. Värdena går att markera och kopiera.
pub fn uppgiftsrader(ui: &mut Ui, v: &[(String, String)]) {
    for (n, t) in v {
        if t.is_empty() {
            ui.add_space(8.0);
            ui.label(RichText::new(n).color(ACCENT).strong());
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(SVAG, n);
                ui.add(egui::Label::new(t).selectable(true).wrap());
            });
        }
    }
}

#[cfg(test)]
mod hastighetstest {
    use super::*;

    #[test]
    fn alla_val_star_i_bilder_per_sekund() {
        let namn: Vec<_> = HASTIGHETER.iter().take(5).map(|&s| hastighetsnamn(s)).collect();
        assert_eq!(namn, ["0.2 images/s", "0.33 images/s", "0.5 images/s", "1 image/s", "2 images/s"]);
    }
}

#[cfg(test)]
mod tradbreddtest {
    use super::*;

    #[test]
    fn bara_vagen_till_mappen_och_dess_innehall_raknas() {
        let m = Path::new("a/b");
        assert!(hor_till(Path::new("a"), m) && hor_till(m, m) && hor_till(Path::new("a/b/c.jpg"), m));
        assert!(!hor_till(Path::new("a/annan"), m) && !hor_till(Path::new("a/annan/langt-namn.jpg"), m));
    }

    #[test]
    fn smalt_men_plats_for_det_som_ar_utfallt() {
        // Lite innehåll: minsta bredden. Djupare och längre: bredare, men aldrig mer än taket.
        assert_eq!(auto_tradbredd([(0, 20.0)].into_iter()), 170.0);
        assert_eq!(auto_tradbredd([(0, 20.0), (5, 100.0)].into_iter()), 17.0 + 60.0 + 35.0 + 100.0 + 14.0);
        assert_eq!(auto_tradbredd([(9, 500.0)].into_iter()), 400.0);
    }
}
