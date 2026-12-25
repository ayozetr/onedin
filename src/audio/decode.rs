use super::{CHANNELS, ExtraReader};
use crate::disc::{self, DiscReader};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::Duration;
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::{Time, TimeBase};

#[derive(Debug)]
pub enum AudioError {
    Open(PathBuf, std::io::Error),
    Unsupported(PathBuf, String),
    Output(String),
}

impl std::fmt::Display for AudioError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Open(path, e) => write!(f, "cannot open {}: {e}", path.display()),
            Self::Unsupported(path, e) => write!(f, "cannot decode {}: {e}", path.display()),
            Self::Output(e) => write!(f, "audio output: {e}"),
        }
    }
}

impl std::error::Error for AudioError {}

/// Whatever a path stands for: a file, or a track of an audio disc.
pub enum Reader {
    File(Box<FileReader>),
    Extra(ExtraReader),
    Disc(DiscReader),
}

impl Reader {
    pub fn open(path: &Path) -> Result<Self, AudioError> {
        match DiscReader::open(path) {
            Some(disc) => disc.map(Self::Disc),
            None if ExtraReader::knows(path) => ExtraReader::open(path).map(Self::Extra),
            None => FileReader::open(path).map(|r| Self::File(Box::new(r))),
        }
    }

    /// A disc's next track takes a moment to open, so it must be done before this one ends.
    pub fn wants_next(&self) -> bool {
        matches!(self, Self::Disc(r) if r.is_fetched())
    }

    pub fn rate(&self) -> u32 {
        match self {
            Self::File(r) => r.rate(),
            Self::Extra(r) => r.rate(),
            Self::Disc(_) => disc::RATE,
        }
    }

    /// Appends the next piece to `out`; a disc may need another call. False at the end.
    pub fn read(&mut self, out: &mut Vec<f32>) -> bool {
        match self {
            Self::File(r) => r.read(out),
            Self::Extra(r) => r.read(out),
            Self::Disc(r) => r.read(out),
        }
    }

    pub fn seek(&mut self, to: Duration) -> bool {
        match self {
            Self::File(r) => r.seek(to),
            Self::Extra(r) => r.seek(to),
            Self::Disc(r) => r.seek(to),
        }
    }
}

/// Decodes one file to interleaved stereo at the file's own rate.
pub struct FileReader {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track: u32,
    time_base: Option<TimeBase>,
    rate: u32,
    raw: Vec<f32>,
    /// Decoded already while probing, still to be handed out.
    pending: Vec<f32>,
    /// Frames to drop after a seek that landed early.
    skip: usize,
}

impl FileReader {
    pub fn open(path: &Path) -> Result<Self, AudioError> {
        let file = File::open(path).map_err(|e| AudioError::Open(path.to_owned(), e))?;
        let bad = |e: String| AudioError::Unsupported(path.to_owned(), e);
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }
        let stream = MediaSourceStream::new(Box::new(file), MediaSourceStreamOptions::default());
        let format = symphonia::default::get_probe()
            .probe(&hint, stream, FormatOptions::default(), MetadataOptions::default())
            .map_err(|e| bad(e.to_string()))?;
        let track = format.default_track(TrackType::Audio).ok_or_else(|| bad("no audio track".into()))?;
        let params = track.codec_params.as_ref().and_then(|p| p.audio()).ok_or_else(|| bad("no codec".into()))?;
        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(params, &AudioDecoderOptions::default())
            .map_err(|e| bad(e.to_string()))?;
        let (track, time_base) = (track.id, track.time_base);
        let mut reader = Self { format, decoder, track, time_base, rate: 0, raw: vec![], pending: vec![], skip: 0 };
        // The first packet settles the real rate, and proves the file is playable.
        let mut first = vec![];
        if !reader.decode(&mut first) || reader.rate == 0 {
            return Err(bad("no audio in it".into()));
        }
        reader.pending = first;
        Ok(reader)
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// Appends the next piece to `out`. False at the end of the file.
    pub fn read(&mut self, out: &mut Vec<f32>) -> bool {
        if !self.pending.is_empty() {
            out.append(&mut self.pending);
            return true;
        }
        self.decode(out)
    }

    pub fn seek(&mut self, to: Duration) -> bool {
        let Some(time) = Time::try_from_secs_f64(to.as_secs_f64()) else { return false };
        let target = SeekTo::Time { time, track_id: Some(self.track) };
        let Ok(landed) = self.format.seek(SeekMode::Accurate, target) else { return false };
        self.decoder.reset();
        self.pending.clear();
        self.skip = self.time_base.map_or(0, |tb| {
            let at = |ts| tb.calc_time_saturating(ts).as_secs_f64();
            ((at(landed.required_ts) - at(landed.actual_ts)).max(0.0) * f64::from(self.rate)).round() as usize
        });
        true
    }

    fn decode(&mut self, out: &mut Vec<f32>) -> bool {
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(packet)) if packet.track_id == self.track => packet,
                Ok(Some(_)) => continue,
                // A cut-off file ends here; what was read has already been played.
                Ok(None) | Err(_) => return false,
            };
            match self.decoder.decode(&packet) {
                Ok(buffer) if buffer.frames() > 0 => {
                    let spec = buffer.spec();
                    let channels = spec.channels().count();
                    if self.rate == 0 {
                        self.rate = spec.rate();
                    }
                    buffer.copy_to_vec_interleaved(&mut self.raw);
                    let frames = self.raw.len() / channels;
                    let skipped = self.skip.min(frames);
                    self.skip -= skipped;
                    if skipped == frames {
                        continue;
                    }
                    to_stereo(&self.raw[skipped * channels..], channels, out);
                    return true;
                }
                Ok(_) | Err(Error::DecodeError(_)) => {}
                Err(_) => return false,
            }
        }
    }
}

pub(super) fn to_stereo(raw: &[f32], channels: usize, out: &mut Vec<f32>) {
    match channels {
        1 => out.extend(raw.iter().flat_map(|&s| [s; CHANNELS])),
        CHANNELS => out.extend_from_slice(raw),
        // Left and right plus half the power of centre and surrounds, scaled so it cannot clip.
        _ => out.extend(raw.chunks_exact(channels).flat_map(|f| {
            const HALF: f32 = std::f32::consts::FRAC_1_SQRT_2;
            let at = |i: usize| f.get(i).copied().unwrap_or(0.0);
            let scale = 1.0 / (1.0 + 2.0 * HALF);
            let (centre, sl, sr) = if channels >= 5 {
                (at(2), at(channels - 2), at(channels - 1))
            } else if channels == 4 {
                (0.0, at(2), at(3))
            } else {
                (at(2), 0.0, 0.0)
            };
            [(at(0) + HALF * (centre + sl)) * scale, (at(1) + HALF * (centre + sr)) * scale]
        })),
    }
}
