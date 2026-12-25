# OneDIN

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

## Credits

The Pioneer name and logo, the photograph of the DEH-P7600MP and its animations
belong to Pioneer. The Panasonic name and logo belong to Panasonic. OneDIN is a
fan project, not affiliated with these companies, with Sony or with Philips.

Inspired by [Carozerra](https://github.com/youxufkhan/carozerra), which worked
out the format of the animations. The Philips DC480 is drawn after
[a photograph by Vogler](https://commons.wikimedia.org/wiki/File:Philips_DC480_car_stereo.jpg)
([CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0)). Fonts:
Michroma, Barlow Condensed, Open Sans, Liberation Sans, Liberation Serif,
Libertinus Sans and Kalam (SIL OFL). WMA and Opus are played by
[karbon-audio](https://crates.io/crates/karbon-audio) (MIT or Apache-2.0, its
WMA part LGPL-2.1-or-later).

The sound of the hazard lights comes from a recording by Eneas Mentzel.

The code is [GPL-3.0-or-later](LICENSE).
