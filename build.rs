// Windows med GNU-varianten av Rust: länka med Rusts egen LLD.
// Den gamla GNU-länkaren ger en exe som kraschar vid start med importfilerna från llvm-ar.
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let v = |n: &str| std::env::var(n).unwrap_or_default();
    if v("CARGO_CFG_TARGET_OS") != "windows" || v("CARGO_CFG_TARGET_ENV") != "gnu" {
        return;
    }
    let ut = Command::new(v("RUSTC")).args(["--print", "sysroot"]).output().expect("rustc svarar inte");
    let sysroot = PathBuf::from(String::from_utf8_lossy(&ut.stdout).trim());
    let lld = sysroot.join("lib/rustlib").join(v("HOST")).join("bin/rust-lld.exe");
    if !lld.exists() {
        return;
    }
    // gcc bryr sig inte om -fuse-ld här, men tar den ld.exe som ligger först i sökvägen.
    let mapp = PathBuf::from(v("OUT_DIR")).join("lld");
    std::fs::create_dir_all(&mapp).expect("kan inte skapa mappen för länkaren");
    let ld = mapp.join("ld.exe");
    if !ld.exists() && std::fs::hard_link(&lld, &ld).is_err() {
        std::fs::copy(&lld, &ld).expect("kan inte kopiera länkaren");
    }
    println!("cargo:rustc-link-arg=-B{}", mapp.display());
}
