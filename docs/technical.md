# Technical notes

## Sound

Local files play through OneDIN's own engine: gapless, 32-bit float
throughout, and not resampled when the output already runs at the file's rate.
Formats: MP3, AAC/M4A, FLAC, WAV, Ogg Vorbis, Opus and WMA. Symphonia decodes
them, except Opus and WMA, which go through karbon-audio. Its version is fixed
in `Cargo.toml` because it is young; the tests compare both with ffmpeg, so run
them before moving to a newer one. The sound card rests while nothing local
plays.

Spotify is different: OneDIN only controls the desktop app, which makes the
sound itself. The equaliser therefore works with local files only. For the level
meters and the spectrum, OneDIN measures a copy of Spotify's output that
PipeWire gives it: only while Spotify is the source, only that app, never the
microphone, and nothing is recorded. This needs WirePlumber. Turning Spotify's
own volume down also lowers the bars.

## The desktop

OneDIN shows its local track to the desktop (MPRIS), which can also set the
volume, shuffle and repeat. Only one OneDIN runs at a time; opening it again
brings the first one to the front.

## Discs

Audio CDs are read digitally, about eight seconds ahead, so a scratch can be
read again before it is heard. Their tracks are called Track 1, Track 2 and so
on; nothing is looked up online. Discs with files are mounted through UDisks2.
Films on DVD do not play.

## Languages

Rust for the program, Slint for the interface, Python to generate the artwork.

## Building

Needs Rust and the development files of PipeWire, ALSA and fontconfig.

    cargo build --release
    packaging/appimage.sh target/release/onedin appimagetool runtime-x86_64 OneDIN-x86_64.AppImage

`.github/workflows/ci.yml` says which versions of appimagetool and of the
AppImage runtime are used, and checks them.

## Artwork

The results are in the repository, so this is only needed to change them.

| Script | Generates | Needs |
|---|---|---|
| `art/red.py` | `ui/red`, `ui/red_keys.slint`, `src/ui/segments.rs` | fontTools |
| `art/dash.py` | `ui/dash`, `ui/red/off.png`, `ui/red/thumb.png` | fontTools, rsvg-convert, ImageMagick |
| `art/blue.py` | `ui/blue`, from a photograph | rsvg-convert, NumPy, Pillow |
| `art/silver.py` | `ui/silver`, `ui/silver_marks.slint`, `src/ui/silver_shapes.rs` | fontTools, rsvg-convert, NumPy, SciPy, Pillow |
| `art/chrome.py` | `ui/chrome`, `assets/scenes` | fontTools, rsvg-convert, NumPy, SciPy, Pillow |
| `art/philips.py` | `ui/philips` | fontTools, rsvg-convert, NumPy, SciPy, Pillow |
| `art/sony.py` | `ui/sony` | fontTools, rsvg-convert, NumPy, SciPy, Pillow |
| `art/disc.py` | `ui/disc` | fontTools, rsvg-convert, NumPy, SciPy, Pillow |

## Day and night

`art/dash.py` draws the dashboard three times, by day, at sunset and by night,
and its lights apart. One number, `dusk`, goes from 0 to 1 and fades one picture
into the next, so a change can turn back halfway. The radios darken under a
black copy of themselves that lies below their lights.

## The blue radio's display

It has 256x64 dots and plays the 83 `.lkd` clips in `assets/clips`. A `.lkd`
file is a 20-byte header followed by a gzipped tar with one tall BMP, its frames
stacked. The clips called `meter` hold one frame per sound level, for the left
channel and then the right one.

## The silver radio

The faceplate (`art/silver_face.py`) is a drawing traced over photographs of a
real one. The display (`art/silver_display.py`) is drawn as outlines measured on the photographs. Eight band-pass filters
between 60 Hz and 14 kHz listen to the music before the volume and the
equaliser, and move the bars.

## The chrome radio

The faceplate (`art/chrome_face.py`) is a drawing, too, traced over the studio
photograph of a CQ-DF801U. What it shares with the silver one is in
`art/faceplate.py`. The display (`src/ui/chrome.rs`) has the original's 240x64
dots; the city is modelled on the one in that photograph, and the sea and the
mountains are our own.

## The cassette radio

The faceplate (`art/philips_face.py`) is a drawing traced over a photograph of a
DC480. Its five sliders are five peaking filters in the engine, and they rest
while another radio is fitted. Everything is lowered by the biggest boost, so
boosting does not clip.

## Discs going in and out

`ui/disc.slint` lies over the radio while a disc moves. One number goes from 0,
the disc is out, to 1, it is in, and everything follows from it, so coming out
is going in backwards. It starts when the drive reports the disc, not when the
key is pressed.
