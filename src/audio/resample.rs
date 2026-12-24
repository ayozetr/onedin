use super::CHANNELS;
use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Indexing, Resampler, WindowFunction};

/// Input frames per block. Long blocks give a steep filter that keeps the treble.
const BLOCK: usize = 4704;

/// Streaming rate conversion. Does nothing at all when the rates match.
pub struct Resample {
    from: u32,
    to: u32,
    inner: Option<Inner>,
}

struct Inner {
    fft: Fft<f32>,
    input: Vec<f32>,
    block: Vec<f32>,
    /// Filter delay still to be removed from the start.
    delay: usize,
    frames_in: u64,
    frames_out: u64,
}

impl Resample {
    pub fn new(from: u32, to: u32) -> Self {
        let inner = (from != to).then(|| {
            let window = WindowFunction::BlackmanHarris2;
            let fft = Fft::new_custom(from as usize, to as usize, BLOCK, 1, CHANNELS, window, FixedSync::Input)
                .expect("rates come from decoded audio, so they are valid");
            let block = vec![0.0; fft.output_frames_max() * CHANNELS];
            let delay = fft.output_delay();
            Inner { fft, input: vec![], block, delay, frames_in: 0, frames_out: 0 }
        });
        Self { from, to, inner }
    }

    pub fn from(&self) -> u32 {
        self.from
    }

    /// Output frames that belong to input already pushed but have not come out yet.
    pub fn held(&self) -> u64 {
        let (from, to) = (u64::from(self.from), u64::from(self.to));
        self.inner.as_ref().map_or(0, |i| ((i.frames_in * to + from / 2) / from).saturating_sub(i.frames_out))
    }

    pub fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        let Some(inner) = &mut self.inner else {
            out.extend_from_slice(input);
            return;
        };
        inner.frames_in += (input.len() / CHANNELS) as u64;
        inner.input.extend_from_slice(input);
        while inner.input.len() / CHANNELS >= inner.fft.input_frames_next() {
            inner.step(None, u64::MAX, out);
        }
    }

    /// Flushes the tail, so the output lasts exactly as long as the input.
    pub fn finish(&mut self, out: &mut Vec<f32>) {
        let (from, to) = (u64::from(self.from), u64::from(self.to));
        let Some(inner) = &mut self.inner else { return };
        let total = (inner.frames_in * to + from / 2) / from;
        while inner.frames_out < total {
            let left = inner.input.len() / CHANNELS;
            inner.step(Some(left), total, out);
        }
    }
}

impl Inner {
    fn step(&mut self, partial: Option<usize>, total: u64, out: &mut Vec<f32>) {
        let need = self.fft.input_frames_next();
        if partial.is_some() {
            self.input.resize(need * CHANNELS, 0.0);
        }
        let mut indexing = Indexing::new();
        indexing.partial_len = partial;
        let input = InterleavedSlice::new(&self.input, CHANNELS, need).expect("sized above");
        let room = self.block.len() / CHANNELS;
        let mut output = InterleavedSlice::new_mut(&mut self.block, CHANNELS, room).expect("sized at creation");
        let (_, written) = self.fft.process_into_buffer(&input, &mut output, Some(&indexing)).expect("buffers fit");
        self.input.drain(..need * CHANNELS);
        let skip = self.delay.min(written);
        self.delay -= skip;
        let keep = ((written - skip) as u64).min(total - self.frames_out) as usize;
        self.frames_out += keep as u64;
        out.extend_from_slice(&self.block[skip * CHANNELS..(skip + keep) * CHANNELS]);
    }
}
