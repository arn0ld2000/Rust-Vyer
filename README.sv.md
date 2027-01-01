# Rust-Vyer

**Byggd för stora timelapse-arkiv. Extremt snabb, open source och bara en enda exe-fil.**

[English](README.md)

### [⬇ Ladda ner rust-vyer.exe](../../releases/latest/download/rust-vyer.exe)

Rust-Vyer är en bildvisare för Windows, skriven i Rust. Den är gjord för att bläddra bland tusentals
timelapsebilder med en mapp per dygn, och fungerar lika bra till vanliga foton. Den ser ut och beter sig
ungefär som [nomacs](https://nomacs.org), men är ett eget, mycket mindre program utan koppling till
nomacs-projektet. Menyer och knappar är på engelska.

## Varför

- **Liten.** En portabel exe-fil på cirka 13 MB. Ingen installation: ladda ner och dubbelklicka.
- **Startar snabbt.** Fönstret syns efter cirka 30 ms på utvecklarens dator.
- **Jämn uppspelning.** Upp till 50 bilder per sekund. Uppmätt 48 bilder per sekund med testbilder i 4K.
- **Gjord för timelapse.** Hoppa mellan dagar, jämför samma klockslag, loopa hela arkivet.
- **Följer mappen.** Nya och borttagna bilder syns av sig själva, även i undermappar och på nätverksmappar, och filträdet hänger med.
- **Uppdaterar när du säger till.** Vid start frågar programmet GitHub om en nyare version och visar knappen **Update**. Inget hämtas förrän du klickar; kollen kan stängas av i Settings.
- **Fullvärdig bildvisare.** Miniatyrer, filträd, filinformation, stjärnbetyg, rotering, beskärning och
  storleksändring.

![Bildvisning med spelaren](docs/1-visning.jpg)

| Info och betyg | Högerklicksmeny |
| --- | --- |
| ![Info](docs/2-info.jpg) | ![Meny](docs/3-meny.jpg) |

![Filträd och miniatyrer](docs/4-miniatyrer.jpg)

Fotona i skärmbilderna kommer från [Unsplash](https://unsplash.com) via [Lorem Picsum](https://picsum.photos).

## Krav

Windows 10 eller 11 (64-bit) och vanlig grafikdrivrutin med OpenGL. Filen är inte signerad, så Windows
SmartScreen kan varna första gången: klicka **More info** och **Run anyway**.

## Användning

Starta `rust-vyer.exe`, dra en bild till fönstret, eller kör `rust-vyer.exe bild.jpg`.

| Vad | Hur |
|---|---|
| Spela upp eller pausa | `Mellanslag` eller Play. Hastighet från 5 s per bild till 50 bilder per sekund |
| Föregående / nästa bild | `←` `→` |
| Föregående / nästa dag | `Alt` + `←` `→` |
| Samma klockslag varje dag | `Alt` + `T` |
| Ta med alla undermappar | knappen längst till höger i spelaren |
| Zooma | mushjulet, `↑` `↓` |
| Helskärm | `F11` |
| Filinformation (EXIF, GPS, textfält) | `I` |
| Stjärnbetyg | `1`–`5`, `0` tar bort |
| Alla kortkommandon | `Ctrl` + `K` |
| Kolla efter ny version | About (`F1`), **Check for updates** |

- Dra i bilden för att flytta fönstret. Är bilden inzoomad flyttas i stället bilden.
- Knapparna göms när musen är stilla. `Ctrl+B` håller dem framme. Menyerna finns under ☰ och på högerklick.
- Stjärnbetyg skrivs in i själva JPEG-filen, utan att bilden kodas om.
- Inställningarna sparas i `rust-vyer.json` bredvid exe-filen, eller i `%APPDATA%\rust-vyer` om mappen är
  skrivskyddad.
- Miniatyrer mellanlagras i `%TEMP%\rust-vyer-miniatyrer` (högst 200 MB) och kan raderas när som helst.

## Uppdateringar och integritet

Vid start frågar Rust-Vyer GitHub om det finns ett nyare släpp. Det är programmets enda egna nätanrop, och det
skickar inget om dig eller dina bilder (GitHub ser din IP-adress, som vid all nedladdning). Stäng av det under
**Settings**. **Update** hämtar den nya exe-filen, kontrollerar den mot kontrollsumman som GitHub anger, byter
ut den gamla och startar om. Version 0.1.2 och äldre kan inte det här och måste hämtas för hand en gång.

## Minne

Uppmätt på utvecklarens dator (integrerad AMD-grafik): cirka 180 MB utan bild och cirka 220 MB med en bild i
4K. Det mesta är grafikdrivrutinen. Grannbilder förladdas, upp till 256 MB, så det växer när du bläddrar
eller spelar upp.

## Format

| Format | Läses med |
|---|---|
| JPEG, PNG, GIF, WebP, TIFF, BMP, ICO, TGA, QOI, HDR, EXR, PNM, DDS, Farbfeld | inbyggt |
| JPEG XL, SVG, PSD/PSB (sammanslagen bild) | inbyggt |
| RAW (NEF, CR2, ARW, DNG, ORF, RW2 …) | kamerans inbäddade JPEG, inte framkallad rådata |
| HEIC, AVIF, JPEG XR | Windows egna kodekar, kräver tilläggen från Microsoft Store |

Sparar till JPEG, PNG, WebP, TIFF, BMP, TGA, QOI, GIF, ICO och PPM. Rotation och spegling av JPEG sparas utan
kvalitetsförlust (bara EXIF-orienteringen ändras).

## Finns inte (jämfört med nomacs)

Synk mellan fönster, insticksprogram, batchbearbetning, utskrift, ramlöst läge, färgprofiler (ICC) och
övertoning mellan bilder.

## Bygga

På Windows krävs bara [rustup](https://rustup.rs) med GNU-varianten (`stable-x86_64-pc-windows-gnu`), inga
Microsoft-byggverktyg.

    powershell -ExecutionPolicy Bypass -File bygg.ps1          # bygger dist\rust-vyer.exe
    powershell -ExecutionPolicy Bypass -File bygg.ps1 -Test    # kör testerna

Koden är skriven för att även byggas på Linux och macOS med `cargo build --release`, men det är inte provat.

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
| `folder.rs`, `bevaka.rs` | listning av mappar och bevakning av ändringar |
| `uppdatera.rs` | uppdateringskoll och byte av exe-filen |
| `settings.rs` | inställningsfilen |

## Licens

GPL-3.0-or-later. Funktioner och kortkommandon bygger på nomacs, som har samma licens. Ikonerna är egna. Se
`LICENSE`.
