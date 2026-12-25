//! The formats that Symphonia does not know, read by karbon-audio.
use super::AudioError;
use super::decode::to_stereo;
use karbon_audio::decoder::{AudioDecoder, AudioPlanes, DecoderOptions, SampleFormat, open_audio_decoder_from};
use std::fs::File;
use std::path::Path;
use std::time::Duration;

const EXTENSIONS: [&str; 2] = ["wma", "opus"];

/// Decodes one file to interleaved stereo at the file's own rate.
pub struct ExtraReader {
    decoder: Box<dyn AudioDecoder>,
    raw: Vec<f32>,
    /// Decoded already while opening, still to be handed out.
    pending: Vec<f32>,
}

impl ExtraReader {
    pub fn knows(path: &Path) -> bool {
        path.extension().is_some_and(|e| EXTENSIONS.iter().any(|known| e.eq_ignore_ascii_case(known)))
    }

    pub fn open(path: &Path) -> Result<Self, AudioError> {
        let file = File::open(path).map_err(|e| AudioError::Open(path.to_owned(), e))?;
        let bad = |e: String| AudioError::Unsupported(path.to_owned(), e);
        let decoder =
            open_audio_decoder_from(Box::new(file), DecoderOptions::default()).map_err(|e| bad(e.to_string()))?;
        let mut reader = Self { decoder, raw: vec![], pending: vec![] };
        // The first piece proves the file is playable.
        let mut first = vec![];
        if reader.rate() == 0 || !reader.decode(&mut first) {
            return Err(bad("no audio in it".into()));
        }
        reader.pending = first;
        Ok(reader)
    }

    pub fn rate(&self) -> u32 {
        self.decoder.spec().sample_rate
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
        self.pending.clear();
        let frame = (to.as_secs_f64() * f64::from(self.rate())).round() as u64;
        // Past the end it lands on the end.
        self.decoder.seek(frame).is_ok_and(|landed| landed == frame)
    }

    fn decode(&mut self, out: &mut Vec<f32>) -> bool {
        loop {
            // A damaged file ends here; what was read has already been played.
            let Ok(Some(block)) = self.decoder.next_block() else { return false };
            if block.frames == 0 {
                continue;
            }
            self.raw.clear();
            match block.planes {
                AudioPlanes::Float(planes) => {
                    self.raw.extend((0..block.frames).flat_map(|i| planes.iter().map(move |p| p[i])));
                }
                AudioPlanes::Int(planes) => {
                    let SampleFormat::Int { bits } = block.spec.format else { return false };
                    let full = 2f32.powi(i32::from(bits) - 1);
                    self.raw.extend((0..block.frames).flat_map(|i| planes.iter().map(move |p| p[i] as f32 / full)));
                }
                AudioPlanes::Dsd(_) => return false,
            }
            to_stereo(&self.raw, block.spec.channels.into(), out);
            return true;
        }
    }
}
