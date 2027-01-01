//! Säger till när innehållet i en mapp ändras (Windows egna ändringsmeddelanden, som nomacs).

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Bevakar en mapp tills den släpps.
pub struct Bevakare(Arc<AtomicBool>);

impl Drop for Bevakare {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl Bevakare {
    /// `andrad` anropas direkt vid en ändring och sedan högst en gång per sekund.
    pub fn ny(mapp: PathBuf, djupt: bool, andrad: impl Fn() + Send + 'static) -> Self {
        let stopp = Arc::new(AtomicBool::new(false));
        let s = stopp.clone();
        // Egen tråd: en NAS som sover får inte hålla upp fönstret.
        std::thread::spawn(move || vanta(mapp, djupt, &s, andrad));
        Self(stopp)
    }
}

#[cfg(windows)]
fn vanta(mapp: PathBuf, djupt: bool, stopp: &AtomicBool, andrad: impl Fn()) {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Foundation::WAIT_TIMEOUT;
    use windows::Win32::Storage::FileSystem::*;
    use windows::Win32::System::Threading::WaitForSingleObject;
    use windows::core::PCWSTR;

    let vag: Vec<u16> = mapp.as_os_str().encode_wide().chain([0]).collect();
    // Storlek och skrivtid: en bild som fortfarande skrivs läses om när den är klar.
    let filter = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE;
    // SAFETY: `vag` är nollavslutad och varje handtag stängs en gång i tråden som öppnade det.
    let oppna = || unsafe { FindFirstChangeNotificationW(PCWSTR(vag.as_ptr()), djupt, filter) }.ok();
    let stang = |h| unsafe {
        let _ = FindCloseChangeNotification(h);
    };
    let sekund = std::time::Duration::from_secs(1);
    let (mut h, mut varv) = (oppna(), 0u32);
    while !stopp.load(Ordering::Relaxed) {
        let Some(x) = h else {
            // Mappen är borta eller går inte att nå: försök igen tills den kommer tillbaka.
            std::thread::sleep(sekund);
            h = oppna();
            if h.is_some() && !stopp.load(Ordering::Relaxed) {
                andrad();
            }
            continue;
        };
        // SAFETY: `x` är öppet tills `stang` anropas nedan.
        let r = unsafe { WaitForSingleObject(x, 250) };
        if r == WAIT_TIMEOUT {
            // Byter mappen själv namn kommer inget besked: titta efter då och då.
            varv += 1;
            if varv % 8 == 0 && !mapp.is_dir() {
                stang(x);
                h = None;
                andrad();
            }
            continue;
        }
        if stopp.load(Ordering::Relaxed) {
            break;
        }
        // Nytt handtag innan det gamla stängs: då följer vi det som ligger på sökvägen nu,
        // och ändringar under pausen ger ett besked efteråt.
        h = oppna();
        stang(x);
        andrad();
        std::thread::sleep(sekund);
    }
    if let Some(x) = h {
        stang(x);
    }
}

#[cfg(not(windows))]
fn vanta(_: PathBuf, _: bool, _: &AtomicBool, _: impl Fn()) {}

#[cfg(all(test, windows))]
mod test {
    use super::*;
    use std::sync::mpsc::{Receiver, channel};
    use std::time::Duration;

    fn starta(namn: &str, djupt: bool) -> (PathBuf, Bevakare, Receiver<()>) {
        let d = std::env::temp_dir().join(format!("rust-vyer-test-bevaka-{namn}-{}", std::process::id()));
        std::fs::create_dir_all(d.join("dygn")).unwrap();
        let (tx, rx) = channel();
        let b = Bevakare::ny(d.clone(), djupt, move || {
            let _ = tx.send(());
        });
        // Tråden hinner registrera sig.
        std::thread::sleep(Duration::from_millis(300));
        (d, b, rx)
    }

    #[test]
    fn ny_bild_marks_och_aven_nasta() {
        let (d, b, rx) = starta("ny", false);
        std::fs::write(d.join("a.jpg"), b"x").unwrap();
        rx.recv_timeout(Duration::from_secs(3)).expect("första bilden");
        std::thread::sleep(Duration::from_millis(1500));
        while rx.try_recv().is_ok() {}
        std::fs::write(d.join("b.jpg"), b"x").unwrap();
        rx.recv_timeout(Duration::from_secs(3)).expect("andra bilden");
        drop(b);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn undermappar_bara_nar_de_visas() {
        for djupt in [true, false] {
            let (d, b, rx) = starta(if djupt { "djupt" } else { "grunt" }, djupt);
            std::fs::write(d.join("dygn/a.jpg"), b"x").unwrap();
            // Utan undermappar kan Windows ändå säga till att själva dygnsmappen fått ny tid.
            let fick = rx.recv_timeout(Duration::from_secs(2)).is_ok();
            if djupt {
                assert!(fick);
            }
            drop(b);
            std::fs::remove_dir_all(&d).unwrap();
        }
    }

    #[test]
    fn overlever_att_mappen_tas_bort_eller_byter_namn() {
        for byt_namn in [false, true] {
            let (d, b, rx) = starta(if byt_namn { "flytt" } else { "bort" }, false);
            let undan = d.with_extension("undan");
            if byt_namn {
                std::fs::rename(&d, &undan).unwrap();
            } else {
                std::fs::remove_dir_all(&d).unwrap();
            }
            std::thread::sleep(Duration::from_secs(4));
            std::fs::create_dir_all(&d).unwrap();
            std::thread::sleep(Duration::from_secs(4));
            while rx.try_recv().is_ok() {}
            std::fs::write(d.join("a.jpg"), b"x").unwrap();
            rx.recv_timeout(Duration::from_secs(3)).expect("bild i återskapad mapp");
            drop(b);
            std::fs::remove_dir_all(&d).unwrap();
            let _ = std::fs::remove_dir_all(&undan);
        }
    }

    #[test]
    fn tyst_efter_att_den_slappts() {
        let (d, b, rx) = starta("slapp", false);
        drop(b);
        std::thread::sleep(Duration::from_millis(1500));
        std::fs::write(d.join("a.jpg"), b"x").unwrap();
        assert!(rx.recv_timeout(Duration::from_secs(2)).is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
