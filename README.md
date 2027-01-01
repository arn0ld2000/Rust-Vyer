# Rust-Vyer

**Built for large timelapse archives. Extremely fast, open source and just one single exe file.**

[Svenska](README.sv.md)

### [⬇ Download rust-vyer.exe](../../releases/latest/download/rust-vyer.exe)

Rust-Vyer is an image viewer for Windows, written in Rust. It was made for browsing thousands of timelapse
frames stored in one folder per day, and it works just as well for everyday photos. It looks and behaves much
like [nomacs](https://nomacs.org), but is a separate, much smaller program and not affiliated with the nomacs
project. The menus and buttons are in English.

## Why

- **Small.** One portable exe of about 13 MB. No installer: download it and double-click.
- **Quick to start.** The window appears in about 30 ms on the developer's PC.
- **Smooth playback.** Up to 50 frames per second. Measured 48 frames per second with 4K test images.
- **Made for timelapse.** Jump between days, compare the same time of day, loop the whole archive.
- **Follows the folder.** New and removed images show up by themselves, also in subfolders and on network shares, and the folder tree keeps up.
- **Updates when you say so.** At startup it asks GitHub for a newer version and shows an **Update** button. Nothing is downloaded until you click it; turn the check off in Settings.
- **A full viewer too.** Thumbnails, folder tree, file information, star ratings, rotate, crop and resize.

![Viewing an image with the player](docs/1-visning.jpg)

| Information and rating | Context menu |
| --- | --- |
| ![Information](docs/2-info.jpg) | ![Menu](docs/3-meny.jpg) |

![Folder tree and thumbnails](docs/4-miniatyrer.jpg)

Photos in the screenshots are from [Unsplash](https://unsplash.com) via [Lorem Picsum](https://picsum.photos).

## Requirements

Windows 10 or 11 (64-bit) and a normal graphics driver with OpenGL. The file is not signed, so Windows
SmartScreen may warn the first time: click **More info** and **Run anyway**.

## Using it

Start `rust-vyer.exe`, drag an image into the window, or run `rust-vyer.exe picture.jpg`.

| Action | How |
|---|---|
| Play or pause | `Space` or the Play button. Speed from 5 s per frame to 50 frames per second |
| Previous / next image | `←` `→` |
| Previous / next day | `Alt` + `←` `→` |
| Same time of day, every day | `Alt` + `T` |
| Include all subfolders | the rightmost button in the player |
| Zoom | mouse wheel, `↑` `↓` |
| Fullscreen | `F11` |
| File information (EXIF, GPS, text fields) | `I` |
| Rate with stars | `1`–`5`, `0` removes the rating |
| All shortcuts | `Ctrl` + `K` |
| Check for a new version | About (`F1`), **Check for updates** |

- Drag the image to move the window. When zoomed in, dragging moves the image instead.
- The buttons hide when the mouse is still. `Ctrl+B` keeps them visible. Menus are under ☰ and on right-click.
- Star ratings are written into the JPEG file itself, without re-encoding the image.
- Settings are saved in `rust-vyer.json` next to the exe, or in `%APPDATA%\rust-vyer` if that folder is read-only.
- Thumbnails are cached in `%TEMP%\rust-vyer-miniatyrer` (at most 200 MB) and can be deleted at any time.

## Updates and privacy

When it starts, Rust-Vyer asks GitHub whether there is a newer release. That is its only network request of its
own, and it sends nothing about you or your images (GitHub sees your IP address, as with any download). Turn it
off under **Settings**. **Update** downloads the new exe, checks it against the checksum GitHub publishes,
replaces the old file and restarts. Versions up to 0.1.2 cannot do this and have to be downloaded by hand once.

## Memory use

Measured on the developer's PC (AMD integrated graphics): about 180 MB with no image and about 220 MB with a
4K image. Most of it is the graphics driver. Neighbouring images are preloaded, up to 256 MB, so it grows
while you browse or play.

## Formats

| Format | Read by |
|---|---|
| JPEG, PNG, GIF, WebP, TIFF, BMP, ICO, TGA, QOI, HDR, EXR, PNM, DDS, Farbfeld | built in |
| JPEG XL, SVG, PSD/PSB (flattened image) | built in |
| RAW (NEF, CR2, ARW, DNG, ORF, RW2 …) | the camera's embedded JPEG, not developed raw data |
| HEIC, AVIF, JPEG XR | Windows codecs, needs the extensions from Microsoft Store |

Saves to JPEG, PNG, WebP, TIFF, BMP, TGA, QOI, GIF, ICO and PPM. Rotating and flipping a JPEG is lossless
(only the EXIF orientation changes).

## Not included (compared with nomacs)

Syncing between windows, plugins, batch processing, printing, frameless mode, colour profiles (ICC) and
crossfade between images.

## Building

On Windows you only need [rustup](https://rustup.rs) with the GNU toolchain
(`stable-x86_64-pc-windows-gnu`), no Microsoft build tools.

    powershell -ExecutionPolicy Bypass -File bygg.ps1          # builds dist\rust-vyer.exe
    powershell -ExecutionPolicy Bypass -File bygg.ps1 -Test    # runs the tests

The code is written to also build on Linux and macOS with `cargo build --release`, but that is untested.

The source code and its comments are in Swedish.

| File | Contents |
|---|---|
| `app.rs` | state, tabs and commands |
| `ram.rs` | floating buttons, menus, folder tree, dialogs |
| `bildyta.rs` | the image, overlay panels and thumbnail views |
| `vy.rs` | zoom and pan maths |
| `fonster.rs` | window position and file dialog ownership |
| `loader.rs` | background threads, preloading and caches |
| `decode.rs`, `psd.rs`, `raw.rs`, `wic.rs` | decoding |
| `edit.rs` | editing and saving |
| `folder.rs`, `bevaka.rs` | listing folders and watching them for changes |
| `uppdatera.rs` | update check and replacing the exe |
| `settings.rs` | settings file |

## License

GPL-3.0-or-later. Features and keyboard shortcuts are modelled on nomacs, which has the same license. The icons
are original. See `LICENSE`.
