//! Kollar om det finns en nyare version på GitHub och byter ut exe-filen när användaren säger till.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Ny {
    pub version: String,
    url: String,
    storlek: u64,
    sha256: String,
}

const API: &str = "https://api.github.com/repos/arn0ld2000/Rust-Vyer/releases/latest";
const HAMTAS_FRAN: &str = "https://github.com/arn0ld2000/Rust-Vyer/releases/download/";
const FIL: &str = "rust-vyer.exe";
/// Mer än så är inte vår exe-fil.
const TAK: u64 = 64 * 1024 * 1024;

fn siffror(v: &str) -> Option<[u32; 3]> {
    let mut d = v.strip_prefix('v').unwrap_or(v).split('.').map(|x| x.parse().ok());
    let ut = [d.next()??, d.next()??, d.next()??];
    d.next().is_none().then_some(ut)
}

fn nyare(tagg: &str, nu: &str) -> bool {
    matches!((siffror(tagg), siffror(nu)), (Some(t), Some(n)) if t > n)
}

fn tolka(json: &[u8], nu: &str) -> Option<Ny> {
    let j: serde_json::Value = serde_json::from_slice(json).ok()?;
    let tagg = j["tag_name"].as_str()?;
    if !nyare(tagg, nu) {
        return None;
    }
    let a = j["assets"].as_array()?.iter().find(|a| a["name"] == FIL)?;
    let url = a["browser_download_url"].as_str()?;
    let storlek = a["size"].as_u64()?;
    let sha256 = a["digest"].as_str()?.strip_prefix("sha256:")?;
    (url.starts_with(HAMTAS_FRAN) && storlek <= TAK).then(|| Ny {
        version: tagg.trim_start_matches('v').to_string(),
        url: url.to_string(),
        storlek,
        sha256: sha256.to_ascii_lowercase(),
    })
}

/// Frågar GitHub. `Ok(None)` = inget nyare; `Err` = gick inte att fråga.
pub fn sok() -> Result<Option<Ny>, String> {
    Ok(tolka(&get(API, 1 << 20)?, env!("CARGO_PKG_VERSION")))
}

/// Hämtar den nya exe-filen, kontrollerar den och lägger den på den körande filens plats.
pub fn installera(ny: &Ny, exe: &Path) -> Result<(), String> {
    let d = get(&ny.url, TAK)?;
    if d.len() as u64 != ny.storlek || !d.starts_with(b"MZ") || sha256(&d) != ny.sha256 {
        return Err("the downloaded file is damaged".into());
    }
    byt(exe, &d).map_err(|e| format!("could not replace the program file: {e}"))
}

fn med_andelse(exe: &Path, andelse: &str) -> PathBuf {
    let mut n = exe.as_os_str().to_owned();
    n.push(andelse);
    PathBuf::from(n)
}

/// Windows låter en körande exe-fil döpas om, men inte skrivas över.
fn byt(exe: &Path, data: &[u8]) -> std::io::Result<()> {
    let id = std::process::id();
    let ny = med_andelse(exe, ".new");
    // Ett annat öppet fönster kan hålla en tidigare gammal fil: ta då ett nytt namn.
    let gammal = (0..)
        .map(|n| med_andelse(exe, &format!(".{id}-{n}.old")))
        .find(|p| !p.exists())
        .expect("något nummer är ledigt");
    let r = std::fs::write(&ny, data).and_then(|()| std::fs::rename(exe, &gammal)).and_then(|()| {
        std::fs::rename(&ny, exe).inspect_err(|_| {
            let _ = std::fs::rename(&gammal, exe);
        })
    });
    if r.is_err() {
        let _ = std::fs::remove_file(&ny);
    }
    r
}

/// Tar bort det som blivit över från tidigare uppdateringar.
pub fn stada(exe: &Path) {
    let (Some(mapp), Some(namn)) = (exe.parent(), exe.file_name().and_then(|n| n.to_str())) else { return };
    let Ok(rd) = std::fs::read_dir(mapp) else { return };
    let borja = format!("{namn}.");
    for e in rd.flatten() {
        let f = e.file_name();
        let Some(mitt) = f.to_str().and_then(|f| f.strip_prefix(&borja)).and_then(|r| r.strip_suffix(".old")) else { continue };
        // Bara våra egna: "<exe>.<process>-<nummer>.old".
        if mitt.split('-').count() == 2 && mitt.chars().all(|c| c.is_ascii_digit() || c == '-') {
            // Ligger den kvar i ett öppet fönster går den inte att ta bort än.
            let _ = std::fs::remove_file(e.path());
        }
    }
}

#[cfg(windows)]
fn sha256(d: &[u8]) -> String {
    use windows::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
    let mut ut = [0u8; 32];
    // SAFETY: pseudohandtaget behöver inte stängas, och bufferten är 32 byte som SHA-256 kräver.
    if unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, d, &mut ut) }.is_err() {
        return String::new();
    }
    ut.iter().map(|b| format!("{b:02x}")).collect()
}

/// HTTPS med Windows egen klient: inga extra bibliotek, och systemets proxy och certifikat gäller.
#[cfg(windows)]
fn get(url: &str, tak: u64) -> Result<Vec<u8>, String> {
    use std::ffi::c_void;
    use windows::Win32::Networking::WinHttp::*;
    use windows::core::{HSTRING, PCWSTR, w};

    struct Handtag(*mut c_void);
    impl Drop for Handtag {
        fn drop(&mut self) {
            // SAFETY: handtaget kommer från WinHTTP och stängs bara här.
            let _ = unsafe { WinHttpCloseHandle(self.0) };
        }
    }
    let ok = |h: *mut c_void| (!h.is_null()).then(|| Handtag(h)).ok_or_else(|| windows::core::Error::from_thread().message());
    let fel = |e: windows::core::Error| e.message();

    let (vard, sokvag) = url.strip_prefix("https://").and_then(|u| u.split_once('/')).ok_or("not an https address")?;
    // SAFETY: alla strängar lever över anropen, och handtagen stängs i omvänd ordning när funktionen är klar.
    unsafe {
        let agent = HSTRING::from(concat!("Rust-Vyer/", env!("CARGO_PKG_VERSION")));
        let s = ok(WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        WinHttpSetTimeouts(s.0, 10_000, 10_000, 10_000, 30_000).map_err(fel)?;
        let c = ok(WinHttpConnect(s.0, &HSTRING::from(vard), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
        let r = ok(WinHttpOpenRequest(
            c.0,
            w!("GET"),
            &HSTRING::from(format!("/{sokvag}")),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        WinHttpSendRequest(r.0, None, None, 0, 0, 0).map_err(fel)?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(fel)?;
        let (mut status, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(
            r.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut status).cast()),
            &mut n,
            std::ptr::null_mut(),
        )
        .map_err(fel)?;
        if status != 200 {
            return Err(format!("the server answered {status}"));
        }
        let (mut ut, mut bit) = (Vec::new(), vec![0u8; 64 * 1024]);
        loop {
            let mut last = 0;
            WinHttpReadData(r.0, bit.as_mut_ptr().cast(), bit.len() as u32, &mut last).map_err(fel)?;
            if last == 0 {
                return Ok(ut);
            }
            ut.extend_from_slice(&bit[..last as usize]);
            if ut.len() as u64 > tak {
                return Err("the file is too large".into());
            }
        }
    }
}

#[cfg(not(windows))]
fn sha256(_d: &[u8]) -> String {
    String::new()
}

#[cfg(not(windows))]
fn get(_url: &str, _tak: u64) -> Result<Vec<u8>, String> {
    Err("updates are only supported on Windows".into())
}
#[cfg(test)]
mod test {
    use super::*;

    fn tempmapp(namn: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("rv-upp-{namn}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn versioner_jamfors_som_tal() {
        assert!(nyare("v0.1.10", "0.1.9"));
        assert!(nyare("1.0.0", "0.9.9"));
        assert!(!nyare("v0.1.2", "0.1.2"));
        assert!(!nyare("v0.1.1", "0.1.2"));
        assert!(!nyare("skräp", "0.1.2"));
        assert!(!nyare("v9", "0.1.2"));
    }

    fn svar(tagg: &str, url: &str, digest: &str) -> Vec<u8> {
        format!(
            r#"{{"tag_name":"{tagg}","assets":[{{"name":"annat.zip","browser_download_url":"x","size":1}},
            {{"name":"rust-vyer.exe","browser_download_url":"{url}","size":5,"digest":{digest}}}]}}"#
        )
        .into_bytes()
    }

    #[test]
    fn bara_ratt_fil_fran_ratt_stalle_med_kontrollsumma() {
        let url = format!("{HAMTAS_FRAN}v0.2.0/rust-vyer.exe");
        let ny = tolka(&svar("v0.2.0", &url, r#""sha256:AB12""#), "0.1.3").unwrap();
        assert_eq!((ny.version.as_str(), ny.storlek, ny.sha256.as_str()), ("0.2.0", 5, "ab12"));
        assert!(tolka(&svar("v0.1.3", &url, r#""sha256:ab""#), "0.1.3").is_none(), "samma version");
        assert!(tolka(&svar("v0.2.0", "https://example.com/rust-vyer.exe", r#""sha256:ab""#), "0.1.3").is_none());
        assert!(tolka(&svar("v0.2.0", &url, "null"), "0.1.3").is_none(), "utan kontrollsumma");
        assert!(tolka(b"<html>", "0.1.3").is_none());
    }

    #[test]
    fn bytet_lagger_den_nya_pa_plats_och_stadning_tar_bort_den_gamla() {
        let d = tempmapp("byt");
        let exe = d.join("min vyer.exe");
        std::fs::write(&exe, b"gammal").unwrap();
        std::fs::write(d.join("behall.old"), b"x").unwrap();
        byt(&exe, b"ny").unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"ny");
        byt(&exe, b"nyare").unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"nyare");
        stada(&exe);
        let mut kvar: Vec<_> = std::fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name()).collect();
        kvar.sort();
        assert_eq!(kvar, ["behall.old", "min vyer.exe"]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn misslyckat_byte_ror_inte_programmet() {
        let d = tempmapp("fel");
        let exe = d.join("saknas.exe");
        assert!(byt(&exe, b"ny").is_err());
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 0, "inga rester");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    #[cfg(windows)]
    fn sha256_stammer() {
        assert_eq!(sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    /// Anropar GitHub: `cargo test -- --ignored riktigt`.
    #[test]
    #[ignore]
    #[cfg(windows)]
    fn riktigt_svar_fran_github_gar_att_tolka() {
        let ny = tolka(&get(API, 1 << 20).unwrap(), "0.0.1").expect("släppet har fil och kontrollsumma");
        assert_eq!(ny.sha256.len(), 64);
        assert!(ny.storlek < TAK);
    }
}
