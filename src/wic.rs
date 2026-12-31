//! Format som Windows själv kan läsa (HEIC, AVIF, JPEG XR, vissa RAW) via Windows bildkodekar.

#[cfg(windows)]
pub fn avkoda(d: &[u8]) -> Result<(usize, usize, Vec<u8>), String> {
    use windows::Win32::Foundation::WINCODEC_ERR_COMPONENTNOTFOUND;
    use windows::Win32::Graphics::Imaging::*;
    use windows::Win32::System::Com::*;

    let fel = |e: windows::core::Error| {
        if e.code() == WINCODEC_ERR_COMPONENTNOTFOUND {
            "Windows saknar kodek för formatet (finns i Microsoft Store, t.ex. HEIF/AV1 Image Extensions)".to_string()
        } else {
            format!("Windows kunde inte läsa bilden: {}", e.message())
        }
    };
    // SAFETY: vanliga COM-anrop. `d` lever längre än strömmen, som släpps innan funktionen är klar.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let fabrik: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).map_err(fel)?;
        let strom = fabrik.CreateStream().map_err(fel)?;
        strom.InitializeFromMemory(d).map_err(fel)?;
        let avk = fabrik
            .CreateDecoderFromStream(&strom, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
            .map_err(fel)?;
        let ruta = avk.GetFrame(0).map_err(fel)?;
        let konv = fabrik.CreateFormatConverter().map_err(fel)?;
        konv.Initialize(
            &ruta,
            &GUID_WICPixelFormat32bppRGBA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )
        .map_err(fel)?;
        let (mut w, mut h) = (0, 0);
        konv.GetSize(&mut w, &mut h).map_err(fel)?;
        let n = (w as u64 * h as u64 * 4) as usize;
        if n == 0 || n > u32::MAX as usize {
            return Err("Bilden är för stor".into());
        }
        let mut ut = vec![0u8; n];
        konv.CopyPixels(std::ptr::null(), w * 4, &mut ut).map_err(fel)?;
        Ok((w as usize, h as usize, ut))
    }
}

#[cfg(not(windows))]
pub fn avkoda(_d: &[u8]) -> Result<(usize, usize, Vec<u8>), String> {
    Err("Formatet stöds inte på det här systemet".into())
}
