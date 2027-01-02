# Third-party software and assets

MonsterFX includes:

| Component | Use | Licence |
|---|---|---|
| FFmpeg 8.1 (shared build by BtbN), with x264, x265, SVT-AV1, libvpx and others | Decoding and encoding, run as a separate program | GPL-3.0 |
| Tauri, wry | Desktop shell | MIT or Apache-2.0 |
| wgpu | Graphics | MIT or Apache-2.0 |
| rustybuzz, ttf-parser, tiny-skia, unicode-bidi | Text | MIT, Apache-2.0, BSD-3-Clause |
| cpal, rustfft | Sound | MIT or Apache-2.0 |
| SQLite, rusqlite | Settings | Public domain, MIT |
| Svelte | Interface | MIT |
| Amiri, Bebas Neue, Cairo, Caveat Brush, IBM Plex Sans Arabic, Inter, Lalezar, Montserrat, Noto Naskh Arabic, Noto Sans Arabic, Oswald, Playfair Display, Rakkas, Roboto, Tajawal | Fonts | SIL Open Font License 1.1 |
| Permanent Marker | Font | Apache License 2.0 |

The full list of Rust libraries and all licence texts are in the `licenses` folder of the installation.

All effects, transitions, overlays, icons, templates and the sample project with its music were made for MonsterFX. No stock footage or third-party art is included.

## FFmpeg source

The FFmpeg build is unmodified. Its source is at https://github.com/FFmpeg/FFmpeg (branch `release/8.1`), and the scripts and library versions used to build it are at https://github.com/BtbN/FFmpeg-Builds.
