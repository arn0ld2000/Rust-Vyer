# Rust-Vyer

**En extremt liten, snabb och bra bildvisare, suverän för timelapse-arkiv.**

### [⬇ Ladda ner rust-vyer.exe](../../releases/latest/download/rust-vyer.exe)

- **Extremt liten.** En enda exe-fil på cirka 13 MB. Ingen installation: ladda ner och dubbelklicka.
- **Snabb.** Skriven i Rust. Bläddra och spela upp i upp till 50 bilder per sekund.
- **Suverän för timelapse.** Hoppa mellan dagar, jämför samma klockslag och loopa hela arkivet.
- **Bra bildvisare även i övrigt.** Miniatyrer, filträd, all bildinfo, betyg och beskärning.
- **Open source.** Fri programvara under GPL-3.0.

Kräver Windows 10 eller 11 (64-bit) och vanlig grafikdrivrutin med OpenGL. Filen är inte signerad, så Windows
SmartScreen kan varna första gången: klicka **More info** och **Run anyway**.

Kortkommandon och funktioner följer [nomacs](https://nomacs.org).

![Bildvisning med spelaren](docs/1-visning.jpg)

| Info och betyg | Högerklicksmeny |
| --- | --- |
| ![Info](docs/2-info.jpg) | ![Meny](docs/3-meny.jpg) |

![Filträd och miniatyrer](docs/4-miniatyrer.jpg)

Fotona i skärmbilderna kommer från [Unsplash](https://unsplash.com) via [Lorem Picsum](https://picsum.photos).

## Användning

Starta `rust-vyer.exe`, dra en bild till fönstret, eller kör `rust-vyer.exe bild.jpg`.

- Inställningarna sparas i `rust-vyer.json` bredvid exe-filen. Går mappen inte att skriva till används
  `%APPDATA%\rust-vyer`.
- Miniatyrer mellanlagras i `%TEMP%\rust-vyer-miniatyrer` (högst 200 MB). Mappen kan raderas när som helst.
- Alla kortkommandon: `Ctrl+K`.
- Bildspel/timelapse: Play eller mellanslag. Hastigheten (5 s/bild till 50 bilder/s) väljs i spelaren längst ner.
- Knappen längst till höger i spelaren tar med alla undermappar (t.ex. en mapp per dygn).
- Knapparna uppe till höger göms när musen är stilla, spelaren visas när musen närmar sig den.
  `Ctrl+B` håller båda framme. Menyerna finns under ☰ och på högerklick.
- Dra i bilden för att flytta fönstret. Är bilden inzoomad flyttas i stället bilden.
- `Ctrl+1` ger fönstret bildens verkliga storlek och `Ctrl+0` gör det så stort skärmen tillåter.
- `I` visar allt om filen (EXIF, GPS, textfält i JPEG och PNG).
- Stjärnbetyg: tangent `1`–`5` (`0` tar bort) eller klick i informationspanelen. Sparas i filen
  (bara JPEG) utan att bilden kodas om.
- Ligger bilderna i en mapp per dag: `Alt+←/→` byter dag och `Alt+T` visar samma klockslag varje dag.
- Utan fil öppnas senast visade bild (kan stängas av i inställningarna).
- File Explorer visar hela datorn eller en vald mapp (rullgardinen, eller högerklick på en mapp).
  Ett klick på en mapp visar miniatyrerna, pilen fäller ut den. Efter ett klick i panelen styr
  piltangenterna trädet. Panelen kan gömmas automatiskt och visas vid vänsterkanten.

## Format

| Format | Läses med |
|---|---|
| JPEG, PNG, GIF, WebP, TIFF, BMP, ICO, TGA, QOI, HDR, EXR, PNM, DDS, Farbfeld | inbyggt |
| JPEG XL, SVG, PSD/PSB (sammanslagen bild) | inbyggt |
| RAW (NEF, CR2, ARW, DNG, ORF, RW2 …) | kamerans inbäddade JPEG, inte framkallad rådata |
| HEIC, AVIF, JPEG XR | Windows egna kodekar, kräver tilläggen från Microsoft Store. Bara på Windows |

Sparar till JPEG, PNG, WebP, TIFF, BMP, TGA, QOI, GIF, ICO och PPM. Rotation och spegling av JPEG sparas utan
kvalitetsförlust (bara EXIF-orienteringen ändras).

## Bygga på Windows

Kräver bara [rustup](https://rustup.rs) med GNU-varianten (`stable-x86_64-pc-windows-gnu`). Inga
Microsoft-byggverktyg.

    powershell -ExecutionPolicy Bypass -File bygg.ps1          # bygger target\release\rust-vyer.exe
    powershell -ExecutionPolicy Bypass -File bygg.ps1 -Test    # kör testerna

Skriptet hämtar komponenten `llvm-tools` om den saknas.

## Bygga på Linux och macOS

    cargo test --release
    cargo build --release

Koden är skriven för att fungera där, men är inte provad.

## Finns inte (jämfört med nomacs)

Sync mellan fönster, insticksprogram, batchbearbetning, utskrift, ramlöst läge, färgprofiler (ICC), övertoning
mellan bilder.

## Uppbyggnad

| Fil | Innehåll |
|---|---|
| `app.rs` | tillstånd, flikar och kommandon |
| `ram.rs` | svävande knappar, menyer, filträd, dialogrutor |
| `bildyta.rs` | bilden, panelerna ovanpå och miniatyrvyerna |
| `vy.rs` | matematiken för zoom och panorering |
| `fonster.rs` | fönstrets läge på skärmen och ägare till filrutorna |
| `loader.rs` | bakgrundstrådar, förladdning och cache |
| `decode.rs`, `psd.rs`, `raw.rs`, `wic.rs` | avkodning |
| `edit.rs` | redigering och sparande |

## Licens

GPL-3.0-or-later. Funktioner och kortkommandon bygger på nomacs, som har samma licens. Ikonerna är egna. Se `LICENSE`.
