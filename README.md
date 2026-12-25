# OneDIN

<!-- For the first release:
[![Version](https://img.shields.io/github/v/release/ayozetr/onedin?label=version)](https://github.com/ayozetr/onedin/releases)
-->

[![Rust](https://img.shields.io/badge/Rust-B7410E?logo=rust&logoColor=white)](https://www.rust-lang.org)
[![Slint](https://img.shields.io/badge/Slint-2379F4?logo=slint&logoColor=white)](https://slint.dev)
[![AppImage](https://img.shields.io/badge/AppImage-2B5B84?logo=appimage&logoColor=white)](https://appimage.org)
[![Spotify](https://img.shields.io/badge/Spotify-1DB954?logo=spotify&logoColor=white)](https://www.spotify.com)

A music player for Linux that looks and works like a real car stereo.

![The radios, and one of them in the dashboard](docs/onedin.jpg)

- Plays your own music and CDs, and controls Spotify.
- Six radios: the Pioneer DEH-09BT, the Pioneer DEH-P7600MP with its original
  animations, the Panasonic DFX888, the Panasonic CQ-DF801U, the Sony
  CDX-G1200U, and the Philips DC480, which plays cassettes.
- Watch your discs and tapes go in and come out.
- See the radio alone, or in a car's dashboard where you can swap it,
  by day or by night.

## Use

Open the AppImage and press the radio's buttons. To have OneDIN in the
applications menu, run `packaging/install.sh OneDIN-x86_64.AppImage`.

| Key | |
|---|---|
| **F1** | All the controls |
| **V** | Radio or dashboard |
| **N** | Day or night, in the dashboard |
| **R** | Change the radio |
| **E** | Choose your music folder |

## More

- [Controls](docs/controls.md)
- [Technical notes and building](docs/technical.md)
- [Credits](docs/credits.md)

## License

[GPL-3.0-or-later](LICENSE). OneDIN is a fan project, not affiliated with the
brands it shows.
