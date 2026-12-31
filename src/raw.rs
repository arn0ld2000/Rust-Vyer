//! RAW: visar kamerans egen inbäddade JPEG, som nomacs gör med standardinställningen.

/// Mått och SOF-typ för en JPEG som börjar i `d[0]`.
fn jpeg_matt(d: &[u8]) -> Option<(u32, u32)> {
    let mut i = 2;
    // Rimligt tak: metadata före bilddatan består av några få segment.
    for _ in 0..64 {
        while *d.get(i)? == 0xFF && *d.get(i + 1)? == 0xFF {
            i += 1;
        }
        if *d.get(i)? != 0xFF {
            return None;
        }
        let m = *d.get(i + 1)?;
        let l = u16::from_be_bytes([*d.get(i + 2)?, *d.get(i + 3)?]) as usize;
        match m {
            // Vanlig, utökad och progressiv. SOF3 (förlustfri) är själva rådatan och hoppas över.
            0xC0..=0xC2 => {
                let h = u16::from_be_bytes([*d.get(i + 5)?, *d.get(i + 6)?]) as u32;
                let w = u16::from_be_bytes([*d.get(i + 7)?, *d.get(i + 8)?]) as u32;
                return (w > 0 && h > 0 && *d.get(i + 4)? == 8).then_some((w, h));
            }
            0xC4 | 0xDB | 0xDD | 0xFE | 0xE0..=0xEF if l >= 2 => i += 2 + l,
            _ => return None,
        }
    }
    None
}

/// Största inbäddade JPEG-bilden i filen.
pub fn storsta_jpeg(d: &[u8]) -> Option<&[u8]> {
    let mut bast: Option<(u64, usize)> = None;
    let mut i = 0;
    while i + 4 < d.len() {
        match d[i..d.len() - 2].iter().position(|&b| b == 0xFF) {
            Some(n) => i += n,
            None => break,
        }
        if d[i + 1] == 0xD8 && d[i + 2] == 0xFF {
            if let Some((w, h)) = jpeg_matt(&d[i..]) {
                let yta = w as u64 * h as u64;
                if bast.is_none_or(|b| yta > b.0) {
                    bast = Some((yta, i));
                }
            }
        }
        i += 1;
    }
    bast.map(|(_, i)| &d[i..])
}

#[cfg(test)]
mod test {
    use super::*;

    fn jpeg(w: u16, h: u16, sof: u8) -> Vec<u8> {
        let mut j = vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 0, 0, 0xFF, sof, 0, 11, 8];
        j.extend(h.to_be_bytes());
        j.extend(w.to_be_bytes());
        j.extend([1, 1, 0x11, 0, 0xFF, 0xD9]);
        j
    }

    #[test]
    fn valjer_storsta_och_hoppar_forlustfri() {
        let mut f = vec![0x49, 0x49, 0x2A, 0, 0xFF, 0xFF, 1];
        f.extend(jpeg(160, 120, 0xC0));
        let start = f.len();
        f.extend(jpeg(1620, 1080, 0xC0));
        f.extend(jpeg(6000, 4000, 0xC3));
        assert_eq!(storsta_jpeg(&f).unwrap().len(), f.len() - start);
    }

    #[test]
    fn ingen_jpeg() {
        assert!(storsta_jpeg(&[0xFF; 100]).is_none());
        assert!(storsta_jpeg(&[]).is_none());
        assert!(storsta_jpeg(&[0xFF, 0xD8, 0xFF, 0xE0]).is_none());
    }
}
