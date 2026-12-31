//! Programfönstret i operativsystemet: läge på skärmen och ägare till fildialoger.

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle, WindowHandle,
};

/// Handtag till huvudfönstret. Lever lika länge som programmet och används bara på huvudtråden.
pub struct Fonster {
    fonster: RawWindowHandle,
    skarm: RawDisplayHandle,
}

impl Fonster {
    pub fn ny(k: &(impl HasWindowHandle + HasDisplayHandle)) -> Option<Self> {
        Some(Self { fonster: k.window_handle().ok()?.as_raw(), skarm: k.display_handle().ok()?.as_raw() })
    }

    /// Flyttar in fönstret om någon del hamnat utanför skärmarna, t.ex. när en extern skärm kopplats ur.
    #[cfg(windows)]
    pub fn hall_pa_skarmen(&self) {
        use windows::Win32::Foundation::{HWND, POINT, RECT};
        use windows::Win32::Graphics::Gdi::{
            GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromPoint,
            MonitorFromWindow,
        };
        use windows::Win32::UI::WindowsAndMessaging::{
            GetWindowRect, IsZoomed, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos,
        };
        let RawWindowHandle::Win32(h) = self.fonster else { return };
        let h = HWND(h.hwnd.get() as *mut _);
        // SAFETY: h är programmets eget fönster och strukturerna ligger på stacken.
        unsafe {
            let mut r = RECT::default();
            if IsZoomed(h).as_bool() || GetWindowRect(h, &mut r).is_err() {
                return;
            }
            // Windows har en osynlig kant runt fönstret som får sticka ut.
            const KANT: i32 = 16;
            let hornen = [
                (r.left + KANT, r.top + KANT),
                (r.right - KANT, r.top + KANT),
                (r.left + KANT, r.bottom - KANT),
                (r.right - KANT, r.bottom - KANT),
            ];
            if hornen.iter().all(|&(x, y)| !MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONULL).is_invalid()) {
                return;
            }
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            if !GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() {
                return;
            }
            let w = m.rcWork;
            let [x, y, b, ho] = passa([r.left, r.top, r.right, r.bottom], [w.left, w.top, w.right, w.bottom]);
            let _ = SetWindowPos(h, None, x, y, b, ho, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    #[cfg(not(windows))]
    pub fn hall_pa_skarmen(&self) {}

    /// Ändrar fönstret så att bildytan får formen `yta`, plus `runt` för panelerna,
    /// allt i skärmpunkter. Ryms det inte på skärmen minskas det, och flyttas in.
    #[cfg(windows)]
    pub fn ge_form(&self, yta: [f32; 2], runt: [f32; 2]) {
        use windows::Win32::Foundation::{HWND, RECT};
        use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
        use windows::Win32::UI::WindowsAndMessaging::{
            GetClientRect, GetWindowRect, IsZoomed, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos,
        };
        let RawWindowHandle::Win32(h) = self.fonster else { return };
        let h = HWND(h.hwnd.get() as *mut _);
        // SAFETY: h är programmets eget fönster och strukturerna ligger på stacken.
        unsafe {
            let (mut r, mut c) = (RECT::default(), RECT::default());
            if IsZoomed(h).as_bool() || GetWindowRect(h, &mut r).is_err() || GetClientRect(h, &mut c).is_err() {
                return;
            }
            let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            if !GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() {
                return;
            }
            let w = m.rcWork;
            // Titelrad och kanter. En del av kanten är osynlig och får sticka ut.
            let ram = [(r.right - r.left) - c.right, (r.bottom - r.top) - c.bottom];
            let kant = ram[0] / 2;
            let max = [(w.right - w.left) as f32 - runt[0], (w.bottom - w.top - (ram[1] - kant)) as f32 - runt[1]];
            let k = (max[0] / yta[0]).min(max[1] / yta[1]).min(1.0);
            let b = (yta[0] * k + runt[0]).round() as i32 + ram[0];
            let ho = (yta[1] * k + runt[1]).round() as i32 + ram[1];
            let x = r.left.min(w.right + kant - b).max(w.left - kant);
            let y = r.top.min(w.bottom + kant - ho).max(w.top);
            let _ = SetWindowPos(h, None, x, y, b, ho, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }

    #[cfg(not(windows))]
    pub fn ge_form(&self, _yta: [f32; 2], _runt: [f32; 2]) {}
}

impl HasWindowHandle for Fonster {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // SAFETY: fönstret finns så länge programmet kör.
        Ok(unsafe { WindowHandle::borrow_raw(self.fonster) })
    }
}

impl HasDisplayHandle for Fonster {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        // SAFETY: som ovan.
        Ok(unsafe { DisplayHandle::borrow_raw(self.skarm) })
    }
}

/// Minsta flytt (och krympning vid behov) så att `r` ryms i `yta`.
/// In: [vänster, topp, höger, botten]. Ut: [x, y, bredd, höjd].
#[cfg_attr(not(windows), allow(dead_code))]
fn passa(r: [i32; 4], yta: [i32; 4]) -> [i32; 4] {
    let axel = |a: i32, b: i32, min: i32, max: i32| {
        let l = (b - a).clamp(0, max - min);
        (a.clamp(min, max - l), l)
    };
    let (x, b) = axel(r[0], r[2], yta[0], yta[2]);
    let (y, h) = axel(r[1], r[3], yta[1], yta[3]);
    [x, y, b, h]
}

#[cfg(test)]
mod test {
    use super::passa;

    const LAPTOP: [i32; 4] = [0, 0, 1920, 1152];

    #[test]
    fn fonster_utanfor_skarmen_flyttas_in() {
        // Låg långt ut på en ultrawide som inte längre är ansluten.
        assert_eq!(passa([2600, 300, 3900, 1100], LAPTOP), [620, 300, 1300, 800]);
        // Skärm till vänster/ovanför som försvunnit.
        assert_eq!(passa([-1500, -900, -500, -200], LAPTOP), [0, 0, 1000, 700]);
        // Större än skärmen: krymps.
        assert_eq!(passa([100, 100, 3500, 1500], LAPTOP), [0, 0, 1920, 1152]);
        // Ryms redan: orört.
        assert_eq!(passa([10, 20, 810, 620], LAPTOP), [10, 20, 800, 600]);
    }
}
