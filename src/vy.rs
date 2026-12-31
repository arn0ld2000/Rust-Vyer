//! Matematiken för zoom och panorering, samma regler som i nomacs.

use egui::{Pos2, Rect, Vec2, pos2, vec2};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Vy {
    /// Zoom i förhållande till "ryms i fönstret". 1 = återställd.
    pub varld: f32,
    /// Bildens mittpunkt i förhållande till fönstrets mitt.
    pub pan: Vec2,
    /// Återställd fyller fönstret även med en liten bild (efter Ctrl+0).
    pub fyll: bool,
}

impl Default for Vy {
    fn default() -> Self {
        Self { varld: 1.0, pan: Vec2::ZERO, fyll: false }
    }
}

impl Vy {
    /// Skala som gör att hela bilden syns. Små bilder förstoras inte.
    pub fn bas(bild: Vec2, yta: Rect) -> f32 {
        (yta.width() / bild.x).min(yta.height() / bild.y).min(1.0)
    }

    /// Skalan när vyn är återställd.
    fn grund(&self, bild: Vec2, yta: Rect) -> f32 {
        if self.fyll { (yta.width() / bild.x).min(yta.height() / bild.y) } else { Self::bas(bild, yta) }
    }

    pub fn skala(&self, bild: Vec2, yta: Rect) -> f32 {
        self.grund(bild, yta) * self.varld
    }

    pub fn rekt(&self, bild: Vec2, yta: Rect) -> Rect {
        Rect::from_center_size(yta.center() + self.pan, bild * self.skala(bild, yta))
    }

    /// `ppp` = skärmpunkter per logisk punkt.
    pub fn zooma(&mut self, f: f32, vid: Option<Pos2>, bild: Vec2, yta: Rect, ppp: f32) {
        let nu = self.skala(bild, yta) * ppp;
        if f < 1.0 && (nu * f < 0.01 || nu * f * bild.max_elem() < 1.0) || f > 1.0 && nu * f > 100.0 {
            return;
        }
        // Passeras "ryms i fönstret" stannar zoomen där.
        let ny = self.varld * f;
        if self.varld > 1.0 && ny < 1.0 || self.varld < 1.0 && ny > 1.0 || (ny - 1.0).abs() < 1e-4 {
            *self = Self { fyll: self.fyll, ..Self::default() };
            return;
        }
        let c = vid.map_or(Vec2::ZERO, |p| p - yta.center());
        self.pan = c - (c - self.pan) * f;
        self.varld = ny;
        self.begransa(bild, yta);
    }

    /// Zooma till en bestämd skala, 1 = en bildpunkt per skärmpunkt.
    pub fn till(&mut self, s: f32, bild: Vec2, yta: Rect, ppp: f32) {
        let ny = (s / ppp / self.grund(bild, yta)).max(1e-4);
        self.pan *= ny / self.varld;
        self.varld = ny;
        self.begransa(bild, yta);
    }

    pub fn flytta(&mut self, d: Vec2, bild: Vec2, yta: Rect) {
        self.pan += d;
        self.begransa(bild, yta);
    }

    /// Bilden kan inte dras så att det blir tomt vid kanten i onödan.
    pub fn begransa(&mut self, bild: Vec2, yta: Rect) {
        let m = ((bild * self.skala(bild, yta) - yta.size()) / 2.0).max(Vec2::ZERO);
        self.pan = self.pan.clamp(-m, m);
    }

    pub fn till_bild(&self, p: Pos2, bild: Vec2, yta: Rect) -> Pos2 {
        let r = self.rekt(bild, yta);
        ((p - r.min) / self.skala(bild, yta)).to_pos2()
    }
}

/// Ordning för förladdning: bilden själv, sedan grannar i bläddringsriktningen.
pub fn grannar(i: usize, n: usize, framat: bool, runt: bool) -> Vec<usize> {
    let r = if framat { 1 } else { -1 };
    let mut v = vec![i];
    for d in [r, 2 * r, -r, 3 * r, -2 * r] {
        let j = i as i64 + d;
        let j = if runt { j.rem_euclid(n.max(1) as i64) } else { j };
        if (0..n as i64).contains(&j) && !v.contains(&(j as usize)) {
            v.push(j as usize);
        }
    }
    v
}

pub fn i_ruta(a: Pos2, b: Pos2, bild: Vec2) -> [usize; 4] {
    let r = Rect::from_two_pos(a, b).intersect(Rect::from_min_size(pos2(0.0, 0.0), bild));
    let r = if r.is_positive() { r } else { Rect::from_min_size(pos2(0.0, 0.0), vec2(1.0, 1.0)) };
    let (x, y) = (r.min.x.round() as usize, r.min.y.round() as usize);
    [x, y, (r.max.x.round() as usize - x).max(1), (r.max.y.round() as usize - y).max(1)]
}

#[cfg(test)]
mod test {
    use super::*;

    const YTA: Rect = Rect { min: Pos2 { x: 270.0, y: 112.0 }, max: Pos2 { x: 1560.0, y: 1000.0 } };
    const BILD: Vec2 = Vec2 { x: 1920.0, y: 1080.0 };

    #[test]
    fn placering_som_forlagan() {
        // Uppmätt i nomacs: bilden ligger 270..1560 x 194..920.
        let r = Vy::default().rekt(BILD, YTA);
        assert!((r.min - pos2(270.0, 193.2)).length() < 1.0 && (r.max - pos2(1560.0, 918.8)).length() < 1.0, "{r:?}");
        // Små bilder visas i verklig storlek.
        assert_eq!(Vy::default().skala(vec2(100.0, 50.0), YTA), 1.0);
    }

    #[test]
    fn punkten_under_musen_star_still() {
        let mut v = Vy::default();
        v.zooma(2.0, None, BILD, YTA, 1.0);
        let m = pos2(700.0, 500.0);
        let fore = v.till_bild(m, BILD, YTA);
        v.zooma(1.1, Some(m), BILD, YTA, 1.0);
        assert!((v.till_bild(m, BILD, YTA) - fore).length() < 0.1);
    }

    #[test]
    fn stannar_vid_ryms_i_fonstret() {
        let mut v = Vy { varld: 1.05, ..Default::default() };
        v.zooma(0.9, None, BILD, YTA, 1.0);
        assert_eq!(v, Vy::default());
        v.zooma(0.9, None, BILD, YTA, 1.0);
        assert!(v.varld < 1.0);
        v.zooma(1.5, None, BILD, YTA, 1.0);
        assert_eq!(v, Vy::default());
    }

    #[test]
    fn hundra_procent_och_granser() {
        let mut v = Vy::default();
        v.till(1.0, BILD, YTA, 1.5);
        assert!((v.skala(BILD, YTA) * 1.5 - 1.0).abs() < 1e-4);
        // Ryms bilden ligger den kvar i mitten.
        v.flytta(vec2(9999.0, 9999.0), BILD, YTA);
        assert_eq!(v.pan, Vec2::ZERO);
        // Är den större kan den dras till kanten men inte längre.
        v.till(3.0, BILD, YTA, 1.5);
        v.flytta(vec2(9999.0, 9999.0), BILD, YTA);
        assert!((v.rekt(BILD, YTA).min - YTA.min).length() < 0.1);
        for _ in 0..500 {
            v.zooma(1.1, None, BILD, YTA, 1.0);
        }
        assert!(v.skala(BILD, YTA) <= 100.0);
    }

    #[test]
    fn fyll_foljer_fonstret() {
        let liten = vec2(100.0, 50.0);
        let v = Vy { fyll: true, ..Default::default() };
        for yta in [YTA, Rect::from_min_size(YTA.min, vec2(400.0, 300.0))] {
            let r = v.rekt(liten, yta);
            assert!((r.width() - yta.width()).abs() < 0.1 && r.height() <= yta.height() + 0.1, "{r:?}");
        }
    }

    #[test]
    fn forladdning() {
        assert_eq!(grannar(5, 10, true, false), [5, 6, 7, 4, 8, 3]);
        assert_eq!(grannar(5, 10, false, false), [5, 4, 3, 6, 2, 7]);
        assert_eq!(grannar(0, 2, true, false), [0, 1]);
        assert_eq!(grannar(9, 10, true, true), [9, 0, 1, 8, 2, 7]);
        assert_eq!(grannar(0, 1, true, true), [0]);
    }

    #[test]
    fn beskarningsruta() {
        assert_eq!(i_ruta(pos2(50.0, 40.0), pos2(10.0, 20.0), BILD), [10, 20, 40, 20]);
        assert_eq!(i_ruta(pos2(-50.0, -40.0), pos2(9999.0, 9999.0), BILD), [0, 0, 1920, 1080]);
    }
}
