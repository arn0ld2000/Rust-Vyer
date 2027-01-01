//! Rust-Vyer: liten och snabb bildvisare. Kortkommandona följer nomacs (GPL-3.0-or-later).
#![cfg_attr(not(test), windows_subsystem = "windows")]

mod app;
mod bevaka;
mod bildyta;
mod decode;
mod edit;
mod folder;
mod fonster;
mod kommando;
mod loader;
mod psd;
mod ram;
mod raw;
mod settings;
mod tema;
mod uppdatera;
mod vy;
mod wic;

use std::path::PathBuf;

static STARTA_OM: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// Starta den nya versionen när fönstret är stängt och inställningarna sparade.
fn starta_om_efterat(exe: PathBuf) {
    *STARTA_OM.lock().unwrap_or_else(|e| e.into_inner()) = Some(exe);
}

fn main() -> eframe::Result {
    let vagar: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let inst = settings::Installningar::las();
    // Börja läsa bilden innan fönstret finns; då är den oftast klar när det visas.
    let ladd = loader::Laddare::starta(inst.cache_mb);
    let forst = vagar.first().cloned().or_else(|| inst.startbild());
    if let Some(v) = forst.filter(|v| decode::ar_bild(v)) {
        ladd.onska(vec![std::path::absolute(&v).unwrap_or(v)]);
    }
    let mut v = egui::ViewportBuilder::default()
        .with_title(concat!("Rust-Vyer ", env!("CARGO_PKG_VERSION")))
        .with_app_id("rust-vyer")
        .with_min_inner_size([420.0, 300.0])
        .with_inner_size([1280.0, 800.0])
        .with_maximized(inst.maximerat);
    if let Some([x, y, b, h]) = inst.fonster {
        v = v.with_position([x, y]).with_inner_size([b, h]);
    }
    if let Some(l) = tema::logga(64) {
        let rgba = l.pixels().iter().flat_map(|p| p.to_srgba_unmultiplied()).collect();
        v = v.with_icon(egui::IconData { rgba, width: 64, height: 64 });
    }
    let opt = eframe::NativeOptions { viewport: v, ..Default::default() };
    let r = eframe::run_native("Rust-Vyer", opt, Box::new(move |cc| {
        // Fönstret är ännu dolt, så en flytt syns inte.
        let f = fonster::Fonster::ny(cc);
        if let Some(f) = &f {
            f.hall_pa_skarmen();
        }
        Ok(Box::new(app::App::ny(&cc.egui_ctx, inst, ladd, vagar, f)))
    }));
    if let Some(exe) = STARTA_OM.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let _ = std::process::Command::new(exe).spawn();
    }
    r
}
