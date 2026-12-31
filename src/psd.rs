//! Läser den sammanslagna bilden i PSD/PSB (samma bild som Photoshop sparar för andra program).

pub struct PsdBild {
    pub w: usize,
    pub h: usize,
    /// RGBA, ej förmultiplicerad alfa.
    pub rgba: Vec<u8>,
}

struct Las<'a> {
    d: &'a [u8],
    p: usize,
}

impl<'a> Las<'a> {
    fn ta(&mut self, n: usize) -> Result<&'a [u8], String> {
        let slut = self.p.checked_add(n).ok_or("PSD: för stor längd")?;
        let s = self.d.get(self.p..slut).ok_or("PSD: filen är avklippt")?;
        self.p = slut;
        Ok(s)
    }
    fn u16(&mut self) -> Result<u16, String> {
        let b = self.ta(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Result<u32, String> {
        let b = self.ta(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn langd(&mut self, stor: bool) -> Result<usize, String> {
        if stor {
            let hi = self.u32()? as u64;
            let lo = self.u32()? as u64;
            usize::try_from((hi << 32) | lo).map_err(|_| "PSD: för stor längd".into())
        } else {
            Ok(self.u32()? as usize)
        }
    }
}

fn packbits(src: &[u8], ut: &mut [u8]) {
    let (mut i, mut o) = (0, 0);
    while i < src.len() && o < ut.len() {
        let n = src[i] as i8;
        i += 1;
        if n >= 0 {
            let antal = (n as usize + 1).min(ut.len() - o).min(src.len() - i);
            ut[o..o + antal].copy_from_slice(&src[i..i + antal]);
            i += n as usize + 1;
            o += antal;
        } else if n != -128 {
            let antal = ((-(n as i32)) as usize + 1).min(ut.len() - o);
            if let Some(&v) = src.get(i) {
                ut[o..o + antal].fill(v);
            }
            i += 1;
            o += antal;
        }
    }
}

pub fn avkoda(d: &[u8]) -> Result<PsdBild, String> {
    let mut l = Las { d, p: 0 };
    if l.ta(4)? != b"8BPS" {
        return Err("Inte en PSD-fil".into());
    }
    let stor = match l.u16()? {
        1 => false,
        2 => true,
        v => return Err(format!("PSD: okänd version {v}")),
    };
    l.ta(6)?;
    let kanaler = l.u16()? as usize;
    let h = l.u32()? as usize;
    let w = l.u32()? as usize;
    let djup = l.u16()? as usize;
    let lage = l.u16()?;
    if w == 0 || h == 0 || w > 300_000 || h > 300_000 || kanaler == 0 || kanaler > 56 {
        return Err("PSD: orimliga mått".into());
    }
    let n = l.u32()? as usize;
    let palett = l.ta(n)?;
    let n = l.u32()? as usize;
    l.ta(n)?; // bildresurser
    let n = l.langd(stor)?;
    let lager = l.ta(n)?;
    // Negativt lagerantal betyder att första extra kanalen är genomskinlighet.
    let start = if stor { 8 } else { 4 };
    let har_alfa = lager
        .get(start..start + 2)
        .is_some_and(|b| i16::from_be_bytes([b[0], b[1]]) < 0);

    let rad = match djup {
        1 => w.div_ceil(8),
        8 => w,
        16 => w * 2,
        32 => w * 4,
        _ => return Err(format!("PSD: {djup} bitar per kanal stöds inte")),
    };
    let farg = match lage {
        0 | 1 | 2 | 8 => 1,
        3 | 9 => 3,
        4 => 4,
        _ => return Err(format!("PSD: färgläge {lage} stöds inte")),
    };
    if kanaler < farg {
        return Err("PSD: för få kanaler".into());
    }
    let las_kanaler = (farg + usize::from(har_alfa)).min(kanaler);
    let storlek = rad
        .checked_mul(h)
        .and_then(|x| x.checked_mul(las_kanaler))
        .filter(|&x| x < 8 << 30)
        .ok_or("PSD: bilden är för stor")?;

    let komp = l.u16()?;
    // Kontrollera att datan rimligen räcker innan minnet reserveras.
    let kvar = d.len() - l.p;
    if komp == 0 && kvar < storlek || komp == 1 && kvar.saturating_mul(130) < storlek {
        return Err("PSD: filen är avklippt".into());
    }
    let mut plan = vec![0u8; storlek];
    match komp {
        0 => plan.copy_from_slice(l.ta(storlek)?),
        1 => {
            let mut langder = Vec::with_capacity(kanaler * h);
            for _ in 0..kanaler * h {
                langder.push(if stor { l.u32()? as usize } else { l.u16()? as usize });
            }
            for (i, ut) in plan.chunks_exact_mut(rad).enumerate() {
                packbits(l.ta(langder[i])?, ut);
            }
        }
        k => return Err(format!("PSD: komprimering {k} stöds inte")),
    }

    // Ett prov som 0..=255.
    let prov = |kanal: usize, x: usize, y: usize| -> u8 {
        let r = kanal * h * rad + y * rad;
        match djup {
            1 => {
                if plan[r + x / 8] >> (7 - x % 8) & 1 == 1 { 0 } else { 255 }
            }
            8 => plan[r + x],
            16 => plan[r + x * 2],
            _ => {
                let i = r + x * 4;
                let f = f32::from_be_bytes([plan[i], plan[i + 1], plan[i + 2], plan[i + 3]]).clamp(0.0, 1.0);
                // 32-bitars PSD är linjär; gör om till sRGB.
                let s = if f <= 0.003_130_8 { f * 12.92 } else { 1.055 * f.powf(1.0 / 2.4) - 0.055 };
                (s * 255.0 + 0.5) as u8
            }
        }
    };

    let mut rgba = vec![255u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let o = (y * w + x) * 4;
            let (r, g, b) = match lage {
                2 => {
                    let i = prov(0, x, y) as usize;
                    let p = |k: usize| palett.get(k * 256 + i).copied().unwrap_or(0);
                    (p(0), p(1), p(2))
                }
                3 => (prov(0, x, y), prov(1, x, y), prov(2, x, y)),
                4 => {
                    // PSD lagrar CMYK inverterat: 255 = ingen färg.
                    let k = prov(3, x, y) as u32;
                    let m = |c: usize| (prov(c, x, y) as u32 * k / 255) as u8;
                    (m(0), m(1), m(2))
                }
                9 => lab(prov(0, x, y), prov(1, x, y), prov(2, x, y)),
                _ => {
                    let v = prov(0, x, y);
                    (v, v, v)
                }
            };
            rgba[o] = r;
            rgba[o + 1] = g;
            rgba[o + 2] = b;
            if las_kanaler > farg {
                rgba[o + 3] = prov(farg, x, y);
            }
        }
    }
    Ok(PsdBild { w, h, rgba })
}

fn lab(l: u8, a: u8, b: u8) -> (u8, u8, u8) {
    let l = l as f32 * 100.0 / 255.0;
    let (a, b) = (a as f32 - 128.0, b as f32 - 128.0);
    let fy = (l + 16.0) / 116.0;
    let f = |t: f32| if t > 0.206_9 { t * t * t } else { (t - 16.0 / 116.0) / 7.787 };
    // D50 -> linjär sRGB (Bradford)
    let (x, y, z) = (0.9642 * f(fy + a / 500.0), f(fy), 0.8249 * f(fy - b / 200.0));
    let g = |v: f32| {
        let v = v.clamp(0.0, 1.0);
        let s = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        (s * 255.0 + 0.5) as u8
    };
    (
        g(3.1339 * x - 1.6169 * y - 0.4906 * z),
        g(-0.9788 * x + 1.9161 * y + 0.0335 * z),
        g(0.0719 * x - 0.2290 * y + 1.4052 * z),
    )
}

#[cfg(test)]
mod test {
    use super::*;

    pub fn bygg(kanaler: u16, djup: u16, lage: u16, komp: u16, lager: &[u8], data: &[u8], w: u32, h: u32) -> Vec<u8> {
        let mut f = b"8BPS\0\x01\0\0\0\0\0\0".to_vec();
        f.extend(kanaler.to_be_bytes());
        f.extend(h.to_be_bytes());
        f.extend(w.to_be_bytes());
        f.extend(djup.to_be_bytes());
        f.extend(lage.to_be_bytes());
        f.extend([0; 8]);
        f.extend((lager.len() as u32).to_be_bytes());
        f.extend(lager);
        f.extend(komp.to_be_bytes());
        f.extend(data);
        f
    }

    #[test]
    fn ra_rgb() {
        let f = bygg(3, 8, 3, 0, &[], &[10, 20, 30, 40, 50, 60], 2, 1);
        let b = avkoda(&f).unwrap();
        assert_eq!((b.w, b.h), (2, 1));
        assert_eq!(b.rgba, [10, 30, 50, 255, 20, 40, 60, 255]);
    }

    #[test]
    fn rle_gra() {
        // rad 1: fyra lika, rad 2: fyra olika
        let data = [0, 2, 0, 5, 0xFD, 7, 3, 1, 2, 3, 4];
        let b = avkoda(&bygg(1, 8, 1, 1, &[], &data, 4, 2)).unwrap();
        assert_eq!(b.rgba[0], 7);
        assert_eq!(b.rgba[12], 7);
        assert_eq!(b.rgba[16], 1);
        assert_eq!(b.rgba[28], 4);
    }

    #[test]
    fn alfa_bara_vid_negativt_lagerantal() {
        let data = [1, 2, 3, 100];
        let utan = avkoda(&bygg(4, 8, 3, 0, &[], &data, 1, 1)).unwrap();
        assert_eq!(utan.rgba, [1, 2, 3, 255]);
        let med = avkoda(&bygg(4, 8, 3, 0, &[0, 0, 0, 2, 0xFF, 0xFF], &data, 1, 1)).unwrap();
        assert_eq!(med.rgba, [1, 2, 3, 100]);
    }

    #[test]
    fn trasiga_filer_ger_fel_inte_krasch() {
        let f = bygg(3, 8, 3, 0, &[], &[10, 20, 30, 40, 50, 60], 2, 1);
        for n in 0..f.len() {
            assert!(avkoda(&f[..n]).is_err());
        }
        assert!(avkoda(&bygg(3, 8, 3, 1, &[], &[0; 4], 200_000, 200_000)).is_err());
    }
}
