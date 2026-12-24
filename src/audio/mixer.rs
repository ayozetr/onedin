use super::{CHANNELS, Dsp, Shared, Spectrum, volume_gain};
use std::sync::Arc;
use std::sync::atomic::Ordering::{Acquire, Relaxed, Release};

/// The audio callback's half. Never allocates, locks or waits.
pub struct Mixer {
    shared: Arc<Shared>,
    ring: rtrb::Consumer<f32>,
    dsp: Dsp,
    spectrum: Spectrum,
    /// One channel, ready to play.
    click: Vec<f32>,
    /// The next sample of it; at the end when silent.
    click_at: usize,
    clicks: u32,
}

/// A light tick as the catch gives, then the duller knock of plastic on plastic.
fn click(rate: u32) -> Vec<f32> {
    let burst = |t: f32, freq: f32, decay: f32| {
        if t < 0.0 { 0.0 } else { (std::f32::consts::TAU * freq * t).sin() * (-t / decay).exp() }
    };
    let mut noise = 0x2545_f491_u32;
    (0..rate / 6)
        .map(|i| {
            noise ^= noise << 13;
            noise ^= noise >> 17;
            noise ^= noise << 5;
            let hiss = noise as f32 / u32::MAX as f32 * 2.0 - 1.0;
            let (a, b) = (i as f32 / rate as f32, i as f32 / rate as f32 - 0.055);
            let tick = burst(a, 3100.0, 0.003) * 0.12 + hiss * (-a / 0.0015).exp() * 0.08;
            let knock = burst(b, 1700.0, 0.004) * 0.16 + burst(b, 240.0, 0.018) * 0.22;
            let scrape = if b < 0.0 { 0.0 } else { hiss * (-b / 0.003).exp() * 0.14 };
            tick + knock + scrape
        })
        .collect()
}

impl Mixer {
    pub fn new(shared: Arc<Shared>, ring: rtrb::Consumer<f32>, rate: u32) -> Self {
        let dsp = Dsp::new(rate, shared.eq(), 0.0);
        let click = click(rate);
        let clicks = shared.clicks.load(Relaxed);
        Self { shared, ring, dsp, spectrum: Spectrum::new(rate), click_at: click.len(), click, clicks }
    }

    /// Fills `out` with interleaved stereo.
    pub fn render(&mut self, out: &mut [f32]) {
        let flush = self.shared.flush.load(Acquire);
        let flushing = flush != self.shared.flushed.load(Relaxed);
        let open = self.shared.playing.load(Relaxed) && !flushing;
        // Pausing and seeking fade out first; once silent, nothing more is consumed.
        let wanted = if open { volume_gain(self.shared.volume.load(Relaxed) as u8) } else { 0.0 };
        let silent = !open && self.dsp.gain() == 0.0;
        let count = if silent { 0 } else { self.ring.slots().min(out.len()) / CHANNELS * CHANNELS };
        if let Ok(chunk) = self.ring.read_chunk(count) {
            let (a, b) = chunk.as_slices();
            out[..a.len()].copy_from_slice(a);
            out[a.len()..count].copy_from_slice(b);
            chunk.commit_all();
        }
        out[count..].fill(0.0);
        for (c, level) in self.shared.levels.iter().enumerate() {
            let peak = out[..count].iter().skip(c).step_by(CHANNELS).fold(0f32, |m, s| m.max(s.abs()));
            level.fetch_max(peak.to_bits(), Relaxed);
        }
        for (peak, band) in self.spectrum.peaks(&out[..count]).into_iter().zip(&self.shared.bands) {
            band.fetch_max(peak.to_bits(), Relaxed);
        }
        self.dsp.process(&mut out[..count], self.shared.eq(), wanted);
        self.shared.played.fetch_add((count / CHANNELS) as u64, Relaxed);
        let clicks = self.shared.clicks.load(Relaxed);
        if clicks != self.clicks {
            (self.clicks, self.click_at) = (clicks, 0);
        }
        let gain = volume_gain(self.shared.volume.load(Relaxed) as u8);
        for (frame, sample) in out.as_chunks_mut::<CHANNELS>().0.iter_mut().zip(&self.click[self.click_at..]) {
            frame.iter_mut().for_each(|s| *s = (*s + sample * gain).clamp(-1.0, 1.0));
        }
        self.click_at = (self.click_at + out.len() / CHANNELS).min(self.click.len());
        if flushing && (silent || self.dsp.gain() == 0.0 || self.ring.is_empty()) {
            if let Ok(rest) = self.ring.read_chunk(self.ring.slots()) {
                rest.commit_all();
            }
            self.dsp.reset();
            self.shared.played.store(0, Relaxed);
            self.shared.flushed.store(flush, Release);
        }
    }
}
