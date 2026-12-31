//! Mittytan: bilden med paneler ovanpå, samt miniatyrvyerna.

use crate::app::{App, Lage, filnamn, gruppslut};
use crate::folder::Post;
use crate::kommando::Kmd;
use crate::ram::{bild_i, korta};
use crate::tema::{self, ACCENT, BG, HUD, HUVUD, SVAG, TEXT, VALD};
use crate::vy::Vy;
use egui::{Align2, Color32, CursorIcon, Event, Mesh, PointerButton, Pos2, Rect, ScrollArea, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use egui::{TextureFilter, TextureOptions};
use std::time::Duration;

/// Hjulsteg uppåt sedan förra rutan. En hel hack = 1.
fn hjul(ui: &Ui) -> (f32, bool, f32) {
    ui.input(|i| {
        let (mut n, mut ctrl, mut nyp) = (0.0, false, 1.0);
        for e in &i.events {
            match e {
                Event::MouseWheel { unit, delta, modifiers, .. } => {
                    let d = if delta.y == 0.0 { delta.x } else { delta.y };
                    n += match unit {
                        egui::MouseWheelUnit::Point => d / 50.0,
                        _ => d,
                    };
                    ctrl |= modifiers.command;
                }
                Event::Zoom(f) => nyp *= f,
                _ => {}
            }
        }
        (n, ctrl, nyp)
    })
}

impl App {
    pub fn mitten(&mut self, ui: &mut Ui, k: &mut Vec<Kmd>) {
        let o = ui.max_rect();
        self.yta = o;
        ui.painter().rect_filled(o, 0.0, BG);
        match self.flik().lage {
            Lage::Bild => self.bildvy(ui, o, k),
            Lage::Galleri => self.galleri(ui, o, k),
            Lage::Senaste => self.senaste_filer(ui, o, k),
        }
        self.visa_besked(ui, o);
    }

    fn visa_besked(&self, ui: &Ui, o: Rect) {
        // Tipset står kvar så länge man beskär; då är knapparna gömda.
        let t = if self.beskar.is_some() {
            "Drag a rectangle, then press Enter to crop or Esc to cancel"
        } else {
            let Some((t, nar)) = &self.besked else { return };
            let kvar = Duration::from_millis(2500).saturating_sub(nar.elapsed());
            if kvar.is_zero() {
                return;
            }
            ui.ctx().request_repaint_after(kvar);
            t
        };
        let g = korta(ui, t, 14.0, o.width() - 60.0);
        let upp = if self.flik().lage == Lage::Bild && self.paneler().metadata { 69.0 } else { 0.0 } + 76.0;
        let r = Rect::from_min_size(pos2(o.center().x - g.size().x / 2.0 - 14.0, o.max.y - g.size().y - 16.0 - upp), g.size() + vec2(28.0, 16.0));
        ui.painter().rect_filled(r, 10.0, HUD);
        ui.painter().galley(r.min + vec2(14.0, 8.0), g, TEXT);
    }

    // ---- bilden ----

    fn bildvy(&mut self, ui: &mut Ui, o: Rect, k: &mut Vec<Kmd>) {
        let svar = ui.interact(o, ui.scope_id().with("bild"), Sense::click_and_drag());
        let pan = self.paneler();
        let mini = self.inst.mini_hojd;
        let remsa = Rect::from_min_size(o.min, vec2(o.width(), if pan.remsa { mini + 6.0 } else { 0.0 }));
        let ppp = self.yta_ppp;

        if let Some(px) = self.flik().px() {
            let matt = vec2(px.width() as f32, px.height() as f32) / ppp;
            self.mus(ui, &svar, o, remsa, matt, k);
            if let Some((kmd, t)) = self.zoom_efter {
                if t.elapsed() < Duration::from_millis(300) {
                    self.besked = None;
                    if kmd == Kmd::Zoom100 {
                        self.flikar[self.aktiv].vy.till(1.0, matt, o, 1.0);
                    }
                    ui.ctx().request_repaint();
                } else {
                    // Visa procenten för fönstrets nya storlek.
                    self.zoom_efter = None;
                    self.visa_zoom();
                }
            }
            let f = self.flik_mut();
            // Fönstret kan ha ändrat storlek sedan sist.
            f.vy.begransa(matt, o);
            let vy = f.vy;
            let r = vy.rekt(matt, o);
            let skala = vy.skala(matt, o);
            let mut opt = TextureOptions::LINEAR;
            if !self.inst.kantutjamning {
                opt = TextureOptions::NEAREST;
            } else if skala > 2.0 {
                opt.magnification = TextureFilter::Nearest;
            } else if skala < 0.5 && self.flik().visad.as_ref().is_some_and(|v| v.1.rutor.is_empty()) {
                opt.mipmap_mode = Some(TextureFilter::Linear);
            }
            let p = ui.painter_at(o);
            if self.inst.rutmonster {
                rutor(&p, r.intersect(o));
            }
            // Hela skärmpunkter ger skarpast bild i 100 %.
            let r0 = pos2((r.min.x * ppp).round() / ppp, (r.min.y * ppp).round() / ppp);
            for (d, t) in &self.textur(ui.ctx(), &px, opt).delar {
                let d = Rect::from_min_max(r0 + d.min.to_vec2() * skala / ppp, r0 + d.max.to_vec2() * skala / ppp);
                p.image(t.id(), d, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
            }
            if pan.oversikt && vy.varld > 1.0 {
                self.oversikt(ui, o, remsa.max.y + 52.0, matt, r);
            }
            self.rita_beskarning(ui, o, &vy, matt);
        } else if let Some(e) = &self.flik().fel {
            let namn = self.flik().namn();
            let t = format!("Sorry, I could not load: {namn}\n{e}");
            ui.painter().text(o.center(), Align2::CENTER_CENTER, t, tema::typ(17.0), TEXT);
        } else if self.flik().vag.is_some() {
            ui.painter().text(o.center(), Align2::CENTER_CENTER, "Loading…", tema::typ(17.0), SVAG);
        }

        if self.beskar.is_none() {
            svar.context_menu(|ui| self.bildmeny(ui, k));
            self.pilar(ui, o, remsa.max.y, k);
        }
        let upp = if pan.metadata { 69.0 } else { 0.0 };
        if pan.metadata {
            self.metadataremsa(ui, o);
        }
        self.info_yta = None;
        if pan.info {
            let topp = remsa.max.y - o.min.y + 62.0 + if pan.histogram { 150.0 } else { 0.0 };
            self.filinfo(ui, o, topp, upp + 76.0, k);
        }
        if pan.histogram {
            self.histogram(ui, o, remsa.max.y + 52.0);
        }
        if pan.remsa {
            self.miniatyrremsa(ui, remsa);
        }
        // Sist, så att knapparna ligger överst.
        self.kontroller(ui, o, remsa.max.y, upp, k);
    }

    fn mus(&mut self, ui: &Ui, svar: &egui::Response, o: Rect, remsa: Rect, matt: Vec2, k: &mut Vec<Kmd>) {
        let mus = ui.input(|i| i.pointer.hover_pos()).filter(|p| o.contains(*p) && svar.contains_pointer() && !self.trad_yta.is_some_and(|r| r.contains(*p)) && !self.info_yta.is_some_and(|r| r.contains(*p)));
        if self.dialog.is_some() {
            return;
        }
        let (n, ctrl, nyp) = hjul(ui);
        if let Some(m) = mus {
            if n != 0.0 && (ctrl || remsa.contains(m)) {
                self.hjulrest += n;
                while self.hjulrest.abs() >= 1.0 {
                    k.push(if self.hjulrest > 0.0 { Kmd::Foregaende } else { Kmd::Nasta });
                    self.hjulrest -= self.hjulrest.signum();
                }
            } else if n != 0.0 {
                let f = if n > 0.0 { 1.1f32.powf(n) } else { 0.9f32.powf(-n) };
                self.zooma(f, Some(m));
            } else if nyp != 1.0 {
                self.zooma(nyp, Some(m));
            }
            let (bak, fram) = ui.input(|i| {
                (i.pointer.button_pressed(PointerButton::Extra1), i.pointer.button_pressed(PointerButton::Extra2))
            });
            if bak {
                k.push(Kmd::Foregaende);
            }
            if fram {
                k.push(Kmd::Nasta);
            }
        }
        let ppp = self.yta_ppp;
        if self.beskar.is_some() {
            ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
            if svar.dragged_by(PointerButton::Primary) {
                if let (Some(a), Some(b)) = (ui.input(|i| i.pointer.press_origin()), svar.interact_pointer_pos()) {
                    let v = self.flik().vy;
                    let bild = |p| (v.till_bild(p, matt, o).to_vec2() * ppp).to_pos2();
                    self.beskar = Some(Some((bild(a), bild(b))));
                }
            }
            if svar.double_clicked() {
                self.beskar_klar();
            }
            return;
        }
        // Syns hela bilden flyttar man fönstret, annars bilden.
        let r = self.flik().vy.rekt(matt, o);
        let inzoomad = r.width() > o.width() + 1.0 || r.height() > o.height() + 1.0;
        if svar.drag_started_by(PointerButton::Primary) && !inzoomad && !self.helskarm {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if svar.dragged_by(PointerButton::Primary) || svar.dragged_by(PointerButton::Middle) {
            let d = svar.drag_delta();
            self.flik_mut().vy.flytta(d, matt, o);
            if self.flik().vy.varld > 1.0 {
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            }
        }
        if svar.double_clicked_by(PointerButton::Primary) {
            k.push(Kmd::Helskarm);
        }
    }

    fn rita_beskarning(&self, ui: &Ui, o: Rect, vy: &Vy, matt: Vec2) {
        let Some(Some((a, b))) = self.beskar else { return };
        let bild = vy.rekt(matt, o);
        let till = |p: Pos2| bild.min + p.to_vec2() / self.yta_ppp * vy.skala(matt, o);
        let r = Rect::from_two_pos(till(a), till(b)).intersect(bild);
        let p = ui.painter_at(o);
        let m = Color32::from_black_alpha(140);
        for d in [
            Rect::from_min_max(o.min, pos2(o.max.x, r.min.y)),
            Rect::from_min_max(pos2(o.min.x, r.max.y), o.max),
            Rect::from_min_max(pos2(o.min.x, r.min.y), pos2(r.min.x, r.max.y)),
            Rect::from_min_max(pos2(r.max.x, r.min.y), pos2(o.max.x, r.max.y)),
        ] {
            p.rect_filled(d, 0.0, m);
        }
        let tunn = Stroke::new(1.0, Color32::from_white_alpha(90));
        for i in 1..3 {
            let t = i as f32 / 3.0;
            let (x, y) = (r.min.x + r.width() * t, r.min.y + r.height() * t);
            p.line_segment([pos2(x, r.min.y), pos2(x, r.max.y)], tunn);
            p.line_segment([pos2(r.min.x, y), pos2(r.max.x, y)], tunn);
        }
        p.rect_stroke(r, 0.0, Stroke::new(1.0, Color32::WHITE), StrokeKind::Middle);
        let px = matt * self.yta_ppp;
        let [_, _, w, h] = crate::vy::i_ruta(a, b, px);
        p.text(r.min + vec2(6.0, 4.0), Align2::LEFT_TOP, format!("{w} x {h}"), tema::typ(13.0), Color32::WHITE);
    }

    /// Stora pilar som syns när musen är vid sidorna.
    fn pilar(&mut self, ui: &Ui, o: Rect, topp: f32, k: &mut Vec<Kmd>) {
        if self.flik().poster.len() < 2 {
            return;
        }
        let b = (o.width() * 0.1).min(100.0);
        for (ikon, x, kmd) in [("bakat", o.min.x + if self.inst.gom_tradet { 18.0 } else { 0.0 }, Kmd::Foregaende), ("framat", o.max.x - b, Kmd::Nasta)] {
            let r = Rect::from_min_max(pos2(x, topp + o.height() * 0.2), pos2(x + b, o.max.y - o.height() * 0.2));
            if !r.is_positive() {
                continue;
            }
            let s = ui.interact(r, ui.scope_id().with(("sida", ikon)), Sense::click());
            if s.hovered() {
                let c = Rect::from_center_size(r.center(), vec2(26.0, 26.0));
                ui.painter().circle_filled(r.center(), 25.0, HUD);
                let t = self.ikoner.hamta(ui.ctx(), ikon, 26.0);
                bild_i(ui, t, c, TEXT);
            }
            if s.clicked() {
                k.push(kmd);
            }
        }
    }

    // ---- paneler ovanpå bilden ----

    fn miniatyrremsa(&mut self, ui: &Ui, r: Rect) {
        let svar = ui.interact(r, ui.scope_id().with("remsa"), Sense::click_and_drag());
        let p = ui.painter_at(r);
        p.rect_filled(r, 0.0, HUD);
        self.remsa_x += svar.drag_delta().x;
        let ctx = ui.ctx().clone();
        let h = self.inst.mini_hojd;
        let (n, nu) = (self.flik().poster.len(), self.flik().idx);
        if n == 0 {
            return;
        }
        let klick = svar.clicked().then(|| svar.interact_pointer_pos()).flatten();
        let mus = svar.hover_pos();
        let mut till = None;
        let mut tips = None;
        // Den aktuella mitt i, sedan utåt åt båda hållen tills remsan är full.
        let mut rita = |s: &mut Self, i: usize, kant: f32, hoger: bool| -> f32 {
            let post = s.flikar[s.aktiv].poster[i].clone();
            let m = s.mini(&ctx, &post);
            let b = m.map_or(h, |m| (h * m.1.x / m.1.y).clamp(h * 0.3, h * 4.0));
            let x = if i == nu { r.center().x + s.remsa_x - b / 2.0 } else if hoger { kant } else { kant - b };
            let q = Rect::from_min_size(pos2(x, r.min.y + 3.0), vec2(b, h));
            if q.intersects(r) {
                match m {
                    Some(m) => bild_i_p(&p, m.0, q),
                    None => {
                        p.rect_filled(q, 0.0, Color32::from_gray(0x28));
                    }
                }
                if i == nu {
                    p.rect_stroke(q, 0.0, Stroke::new(2.5, ACCENT), StrokeKind::Inside);
                } else if mus.is_some_and(|m| q.contains(m)) {
                    p.rect_stroke(q, 0.0, Stroke::new(1.0, TEXT), StrokeKind::Inside);
                    tips = Some(post.namn.clone());
                }
                if klick.is_some_and(|k| q.contains(k)) {
                    till = Some(i);
                }
            }
            if hoger { q.max.x + 3.0 } else { q.min.x - 3.0 }
        };
        let mut hk = rita(self, nu, 0.0, true);
        let b = rita_bredd(self, &ctx, nu, h);
        let mut vk = hk - b - 6.0;
        let mut i = nu + 1;
        while i < n && hk < r.max.x {
            hk = rita(self, i, hk, true);
            i += 1;
        }
        let mut i = nu;
        while i > 0 && vk > r.min.x {
            i -= 1;
            vk = rita(self, i, vk, false);
        }
        // Drar man förbi slutet stannar remsan där.
        if hk < r.center().x {
            self.remsa_x += r.center().x - hk;
        } else if vk > r.center().x {
            self.remsa_x -= vk - r.center().x;
        }
        tona(&p, Rect::from_min_size(r.min, vec2(90.0, r.height())), true);
        tona(&p, Rect::from_min_max(pos2(r.max.x - 90.0, r.min.y), r.max), false);
        if let Some(t) = tips {
            svar.on_hover_text_at_pointer(t);
        }
        if let Some(i) = till {
            self.ga_till(i);
        }
    }

    fn metadataremsa(&self, ui: &Ui, o: Rect) {
        let r = Rect::from_min_max(pos2(o.min.x, o.max.y - 69.0), o.max);
        // Tar emot klick så att de inte går till bilden under.
        ui.interact(r, ui.scope_id().with("metadataremsa"), Sense::click());
        let p = ui.painter_at(r);
        p.rect_filled(r, 0.0, HUD);
        let alla = self.uppgifter();
        let tag = |n: &str| alla.iter().find(|a| a.0 == n).map(|a| a.1.clone());
        // Som nomacs: namn, sökväg och storlek, sedan kamerans uppgifter i mån av plats.
        let mut falt: Vec<(&str, String)> = vec![];
        for (visa, n) in [
            ("Filename", "Filename"),
            ("Path", "Path"),
            ("Size", "Size"),
            ("Date", "DateTimeOriginal"),
            ("Model", "Model"),
            ("Exposure", "ExposureTime"),
            ("Aperture", "FNumber"),
            ("ISO", "PhotographicSensitivity"),
            ("Focal Length", "FocalLength"),
            ("Lens", "LensModel"),
        ] {
            if let Some(v) = tag(n) {
                falt.push((visa, v));
            }
        }
        let kol = falt.len().div_ceil(2).max(1);
        let mut x = r.min.x + 10.0;
        let max = ((r.width() - 20.0) / kol as f32 * 1.6).max(160.0);
        let bredder: Vec<_> = falt
            .chunks(2)
            .map(|c| {
                let par: Vec<_> = c.iter().map(|(n, v)| (korta(ui, n, 15.0, 120.0), korta(ui, v, 15.0, max))).collect();
                let nb = par.iter().map(|g| g.0.size().x).fold(0.0, f32::max);
                let vb = par.iter().map(|g| g.1.size().x).fold(0.0, f32::max);
                (par, nb, nb + 6.0 + vb)
            })
            .collect();
        let summa: f32 = bredder.iter().map(|b| b.2).sum();
        let luft = ((r.width() - 20.0 - summa) / (kol + 1) as f32).max(18.0);
        x += luft.min(r.width() / 3.0);
        for (par, nb, b) in bredder {
            for (i, (n, v)) in par.into_iter().enumerate() {
                let y = r.min.y + 13.0 + i as f32 * 26.0;
                p.galley(pos2(x + nb - n.size().x, y), n, TEXT);
                p.galley(pos2(x + nb + 6.0, y), v, TEXT);
            }
            x += b + luft;
        }
    }

    /// Allt programmet vet om filen, med stjärnor att klicka på.
    fn filinfo(&mut self, ui: &mut Ui, o: Rect, topp: f32, botten: f32, k: &mut Vec<Kmd>) {
        let Some((_, b)) = &self.flik().visad else { return };
        let betyg = b.meta.betyg;
        let bredd = 340.0f32.min(o.width() - 24.0);
        let r = Rect::from_min_max(pos2(o.max.x - 12.0 - bredd, o.min.y + topp), pos2(o.max.x - 12.0, o.max.y - botten));
        if r.height() < 90.0 {
            return;
        }
        self.info_yta = Some(r);
        // Klick och drag i panelen ska inte nå bilden under.
        ui.interact(r, ui.scope_id().with("infoyta"), Sense::click_and_drag());
        ui.painter().rect_filled(r, 12.0, HUD);
        for i in 0..5u8 {
            let s = Rect::from_center_size(pos2(r.min.x + 24.0 + i as f32 * 26.0, r.min.y + 22.0), vec2(24.0, 24.0));
            let svar = ui.interact(s, ui.scope_id().with(("stjarna", i)), Sense::click()).on_hover_text("Rate this image (keys 1-5, 0 removes)");
            let t = self.ikoner.hamta(ui.ctx(), if i < betyg { "stjarna" } else { "stjarna-tom" }, 18.0);
            bild_i(ui, t, Rect::from_center_size(s.center(), vec2(18.0, 18.0)), if svar.hovered() { ACCENT } else { TEXT });
            if svar.clicked() {
                // Ett klick på den redan valda stjärnan tar bort betyget.
                k.push(Kmd::Betyg(if betyg == i + 1 { 0 } else { i + 1 }));
            }
        }
        let inre = Rect::from_min_max(r.min + vec2(14.0, 42.0), r.max - vec2(6.0, 8.0));
        let uppgifter = self.uppgifter();
        let mut barn = ui.new_child(egui::UiBuilder::new().id_salt("filinfo").max_rect(inre));
        barn.set_clip_rect(inre);
        ScrollArea::vertical().auto_shrink(false).id_salt("filinfo").show(&mut barn, |ui| {
            crate::ram::uppgiftsrader(ui, &uppgifter);
        });
    }

    fn histogram(&self, ui: &Ui, o: Rect, topp: f32) {
        let Some((_, b)) = &self.flik().visad else { return };
        let r = Rect::from_min_size(pos2(o.max.x - 274.0, topp.max(o.min.y) + 11.0), vec2(264.0, 141.0));
        let p = ui.painter();
        p.rect_filled(r, 12.0, HUD);
        let h = &b.histogram;
        let max = h.iter().flatten().copied().max().unwrap_or(1).max(1) as f32;
        let bas = r.max.y - 9.0;
        for i in 0..256 {
            // Överlappande färger blandas: rött + grönt = gult, alla tre = vitt.
            let mut v = [(h[0][i], 0usize), (h[1][i], 1), (h[2][i], 2)];
            v.sort_unstable();
            let x = r.min.x + 4.5 + i as f32;
            let mut med = [true; 3];
            let mut under = 0.0;
            for (n, kanal) in v {
                let y = n as f32 / max * 123.0;
                if y > under {
                    let c = Color32::from_rgb(med[0] as u8 * 255, med[1] as u8 * 255, med[2] as u8 * 255);
                    p.line_segment([pos2(x, bas - under), pos2(x, bas - y)], Stroke::new(1.0, c));
                    under = y;
                }
                med[kanal] = false;
            }
        }
    }

    fn oversikt(&mut self, ui: &Ui, o: Rect, topp: f32, matt: Vec2, bild: Rect) {
        let post = { let f = self.flik(); f.poster.get(f.idx).cloned() };
        let Some(post) = post else { return };
        let s = 180.0 / matt.max_elem();
        let r = Rect::from_min_size(pos2(o.min.x + 10.0, topp.max(o.min.y) + 10.0), matt * s);
        ui.painter().rect_filled(r.expand(6.0), 10.0, HUD);
        if let Some((t, _)) = self.mini(ui.ctx(), &post).filter(|_| self.flik().hist.is_none()) {
            bild_i(ui, t, r, Color32::WHITE);
        }
        let k = r.width() / bild.width();
        let syn = o.intersect(bild);
        let v = Rect::from_min_max(r.min + (syn.min - bild.min) * k, r.min + (syn.max - bild.min) * k);
        ui.painter().rect_stroke(v, 2.0, Stroke::new(1.5, ACCENT), StrokeKind::Inside);
        let svar = ui.interact(r, ui.scope_id().with("oversikt"), Sense::click_and_drag());
        if let Some(m) = svar.interact_pointer_pos().filter(|_| svar.dragged() || svar.clicked()) {
            let mal = bild.min + (m - r.min) / k;
            self.flik_mut().vy.flytta(o.center() - mal, matt, o);
        }
    }

    // ---- miniatyrvyer ----

    fn galleri(&mut self, ui: &mut Ui, o: Rect, k: &mut Vec<Kmd>) {
        let n = self.flik().poster.len();
        // Miniatyrerna ska inte hamna bakom filträdet.
        let mut yta = o;
        if let Some(r) = self.trad_yta {
            yta.min.x = yta.min.x.max(r.max.x).min(yta.max.x - 100.0);
        }
        if n == 0 {
            let tom = if self.listas() { "Loading…" } else { "No images in this folder" };
            let t = self.flik().fel.clone().unwrap_or_else(|| tom.into());
            ui.painter().text(yta.center(), Align2::CENTER_CENTER, t, tema::typ(17.0), SVAG);
            return;
        }
        let rulla = std::mem::take(&mut self.flik_mut().rulla).then(|| self.flik().idx);
        let vald = self.flik().idx;
        let id = ("galleri", self.flik().id);
        let grupper = self.flera_dagar();
        let (enkel, dubbel) = self.rutnat(ui, yta, id, n, grupper, Some(vald), rulla, |s, i| Some(s.flik().poster[i].clone()), k);
        if let Some(i) = dubbel {
            self.ga_till(i);
        } else if let Some(i) = enkel {
            self.flik_mut().idx = i;
        }
    }

    fn senaste_filer(&mut self, ui: &mut Ui, o: Rect, k: &mut Vec<Kmd>) {
        let n = self.senaste.len();
        let hr = Rect::from_min_size(o.min + vec2(20.0, 14.0), vec2(o.width() - 40.0, 36.0));
        ui.painter().text(hr.left_center(), Align2::LEFT_CENTER, "Recent Files", tema::typ(22.0), TEXT);
        let mut inre = ui.new_child(egui::UiBuilder::new().max_rect(hr).layout(egui::Layout::right_to_left(egui::Align::Center)));
        if inre.button("Open Directory").clicked() {
            k.push(Kmd::OppnaMapp);
        }
        if inre.button("Open").clicked() {
            k.push(Kmd::Oppna);
        }
        let yta = Rect::from_min_max(pos2(o.min.x, hr.max.y + 8.0), o.max);
        if n == 0 {
            ui.painter().text(yta.center(), Align2::CENTER_CENTER, "Drop an image here, or press Ctrl+O", tema::typ(17.0), SVAG);
            return;
        }
        let (enkel, _) = self.rutnat(ui, yta, ("senaste", 0), n, false, None, None, |s, i| s.senaste.get(i).cloned(), k);
        if let Some(p) = enkel.and_then(|i| self.senaste.get(i)).map(|p| p.path.clone()) {
            self.oppna(ui.ctx(), &p);
        }
    }

    /// Rutnät med miniatyrer. Bara de rader som syns ritas och laddas.
    #[allow(clippy::too_many_arguments)]
    fn rutnat(
        &mut self,
        ui: &mut Ui,
        yta: Rect,
        id: (&str, u64),
        n: usize,
        grupper: bool,
        vald: Option<usize>,
        rulla: Option<usize>,
        post: impl Fn(&Self, usize) -> Option<Post>,
        k: &mut Vec<Kmd>,
    ) -> (Option<usize>, Option<usize>) {
        let ctrl = ui.input(|i| i.modifiers.command);
        if ctrl && ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| yta.contains(p)) {
            let (h, _, _) = hjul(ui);
            if h != 0.0 {
                k.push(if h > 0.0 { Kmd::ZoomaIn } else { Kmd::ZoomaUt });
            }
        }
        let s = self.inst.galleri_storlek;
        let (luft, text) = (8.0, 22.0);
        let radh = s + text + luft;
        let kol = (((yta.width() - 24.0) / (s + luft)) as usize).max(1);
        self.galleri_kolumner = kol;
        // Raderna som (höjdläge, från, till); en rubrik har från == till.
        const RUBRIK: f32 = 38.0;
        let mut rader: Vec<(f32, usize, usize)> = vec![];
        let mut hojd = 0.0;
        let mut start = 0;
        while start < n {
            let slut = if grupper {
                rader.push((hojd, start, start));
                hojd += RUBRIK;
                gruppslut(&self.flik().poster, start)
            } else {
                n
            };
            for a in (start..slut).step_by(kol) {
                rader.push((hojd, a, (a + kol).min(slut)));
                hojd += radh;
            }
            start = slut;
        }
        let mut sa = ScrollArea::vertical().auto_shrink(false).id_salt(id);
        // Över filträdet ska hjulet rulla trädet, inte miniatyrerna bakom.
        if self.trad_yta.is_some_and(|r| ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| r.contains(p))) {
            sa = sa.scroll_source(egui::scroll_area::ScrollSource::NONE);
        }
        if let Some(i) = rulla {
            // Rulla bara om den valda inte redan syns; annars hoppar listan i onödan.
            let y = rader.iter().find(|r| (r.1..r.2).contains(&i)).map_or(0.0, |r| r.0);
            let nu = self.galleri_rullat;
            if y < nu || y + radh > nu + yta.height() {
                let max = (hojd - yta.height()).max(0.0);
                sa = sa.vertical_scroll_offset((y - (yta.height() - radh) / 2.0).clamp(0.0, max));
            }
        }
        let (mut enkel, mut dubbel) = (None, None);
        let mut inre = ui.new_child(egui::UiBuilder::new().max_rect(yta));
        inre.set_clip_rect(yta);
        inre.spacing_mut().item_spacing.y = 0.0;
        let ut = sa.show_viewport(&mut inre, |ui, syns| {
            let ctx = ui.ctx().clone();
            let (allt, _) = ui.allocate_exact_size(vec2(ui.available_width(), hojd), Sense::hover());
            for &(ry, a, b) in rader.iter().filter(|r| r.0 + radh >= syns.min.y && r.0 <= syns.max.y) {
                let rr = Rect::from_min_size(allt.min + vec2(0.0, ry), vec2(allt.width(), radh));
                if a == b {
                    let dag = self.flik().poster[a].path.parent().map(|m| dagrubrik(&filnamn(m))).unwrap_or_default();
                    ui.painter().text(pos2(rr.min.x + 16.0, rr.min.y + RUBRIK - 14.0), Align2::LEFT_CENTER, dag, tema::typ(16.0), TEXT);
                }
                for i in a..b {
                    let Some(p) = post(self, i) else { continue };
                    let x = rr.min.x + 10.0 + (i - a) as f32 * (s + luft);
                    let ruta = Rect::from_min_size(pos2(x, rr.min.y + luft / 2.0), vec2(s, s + text));
                    let svar = ui.interact(ruta, ui.scope_id().with((id, i)), Sense::click());
                    let q = ui.painter();
                    if vald == Some(i) {
                        q.rect_filled(ruta, 9.0, VALD);
                    } else if svar.hovered() {
                        q.rect_filled(ruta, 9.0, HUVUD);
                    }
                    let plats = Rect::from_min_size(ruta.min, vec2(s, s)).shrink(4.0);
                    match self.mini(&ctx, &p) {
                        Some((t, m)) => {
                            let f = (plats.width() / m.x).min(plats.height() / m.y).min(1.0);
                            bild_i(ui, t, Rect::from_center_size(plats.center(), m * f), Color32::WHITE);
                        }
                        None => {
                            q.rect_filled(plats, 6.0, HUVUD);
                        }
                    }
                    let g = korta(ui, &p.namn, 13.0, s - 8.0);
                    ui.painter().galley(pos2(ruta.center().x - g.size().x / 2.0, ruta.max.y - text + 1.0), g, TEXT);
                    if svar.double_clicked() {
                        dubbel = Some(i);
                    } else if svar.clicked() {
                        enkel = Some(i);
                    }
                    svar.on_hover_text(format!("{}\n{}\n{}", p.namn, tema::storlek(p.storlek), tema::datum(p.andrad)));
                }
            }
        });
        self.galleri_rullat = ut.state.clamped_offset().y;
        (enkel, dubbel)
    }
}

fn bild_i_p(p: &egui::Painter, t: egui::TextureId, r: Rect) {
    p.image(t, r, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
}

fn rita_bredd(s: &mut App, ctx: &egui::Context, i: usize, h: f32) -> f32 {
    let post = s.flikar[s.aktiv].poster[i].clone();
    s.mini(ctx, &post).map_or(h, |m| (h * m.1.x / m.1.y).clamp(h * 0.3, h * 4.0))
}

/// Mörk toning vid remsans kanter.
fn tona(p: &egui::Painter, r: Rect, vanster: bool) {
    let (a, b) = (Color32::from_black_alpha(230), Color32::TRANSPARENT);
    let (l, h) = if vanster { (a, b) } else { (b, a) };
    let mut m = Mesh::default();
    m.colored_vertex(r.left_top(), l);
    m.colored_vertex(r.right_top(), h);
    m.colored_vertex(r.right_bottom(), h);
    m.colored_vertex(r.left_bottom(), l);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
}

/// Rutmönster bakom genomskinliga bilder.
fn rutor(p: &egui::Painter, r: Rect) {
    if !r.is_positive() {
        return;
    }
    p.rect_filled(r, 0.0, Color32::from_gray(0xFF));
    let p = p.with_clip_rect(r.intersect(p.clip_rect()));
    let s = 16.0;
    let mut m = Mesh::default();
    for y in 0..(r.height() / s).ceil() as usize {
        for x in (y % 2..(r.width() / s).ceil() as usize).step_by(2) {
            let q = Rect::from_min_size(r.min + vec2(x as f32 * s, y as f32 * s), vec2(s, s));
            m.add_colored_rect(q, Color32::from_gray(0xCC));
        }
    }
    p.add(Shape::mesh(m));
}

/// "2026-12-29" blir "Tuesday 2026-12-29"; andra mappnamn visas som de är.
fn dagrubrik(namn: &str) -> String {
    let d: Vec<i32> = namn.split('-').filter_map(|x| x.parse().ok()).collect();
    let [mut ar, man, dag] = d[..] else { return namn.into() };
    if namn.len() != 10 || !(1..=12).contains(&man) || !(1..=31).contains(&dag) {
        return namn.into();
    }
    // Sakamotos metod för veckodagen.
    if man < 3 {
        ar -= 1;
    }
    let t = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let v = (ar + ar / 4 - ar / 100 + ar / 400 + t[man as usize - 1] + dag).rem_euclid(7);
    let vecka = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    format!("{} {namn}", vecka[v as usize])
}