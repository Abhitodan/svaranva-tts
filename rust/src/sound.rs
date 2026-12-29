//! Sound from what the network asks for in every frame: pulses that follow the pitch curve, and noise, both shaped by filters.
//!
//! This is the arithmetic of `SourceFilterHead` in src/svaranva/acoustic/decoder.py, which is also exported as sound.onnx. A
//! runtime for neural networks would work on whole sentences as large tables. One window at a time and a fast Fourier transform
//! take less time and far less memory. Nothing in here is learned.

use std::f32::consts::{FRAC_1_PI, FRAC_PI_2, PI, TAU};
use std::sync::Arc;

use anyhow::{ensure, Result};
use realfft::num_complex::{Complex32, Complex64};
use realfft::{ComplexToReal, RealFftPlanner, RealToComplex};

/// Samples per second, one channel.
pub const RATE: usize = 24_000;
/// Samples for every value of pitch and loudness.
pub const FRAME: usize = 300;

/// What the network draws over frequency, twice per frame: loudness of the pulses, cosine and sine of their phase, loudness of the
/// noise, and how much the noise follows the pulses (four curves). One more number moves the pulses in time.
const CURVES: usize = 8;
const POINTS: usize = 80;
/// Four times per frame it draws the loudness of short bursts, as in p, t and k.
const BURST_POINTS: usize = 24;
const LOUDEST: f32 = 6.0;
const HARMONICS: f32 = 64.0;
const HIGHEST: f32 = 11_000.0; // hertz; there are no harmonics above
const UNVOICED_BELOW: f32 = 10.0; // hertz

pub struct Sound {
    windows: Fourier,
    bursts: Fourier,
    between: Between,
    burst_between: Between,
    /// The pulses, and noise that swells and fades with them, once and twice per cycle.
    signals: [Vec<f32>; 5],
}

impl Default for Sound {
    fn default() -> Self {
        let (windows, bursts) = (Fourier::new(600, 150), Fourier::new(150, 75));
        Self { between: Between::new(windows.bins(), POINTS), burst_between: Between::new(bursts.bins(), BURST_POINTS), windows, bursts, signals: Default::default() }
    }
}

impl Sound {
    /// `f0`: hertz for every frame. `noise`: normal random numbers, `FRAME` for every frame. The others come from the network.
    pub fn render(&mut self, filters: &[f32], bursts: &[f32], f0: &[f32], noise: &[f32]) -> Result<Vec<f32>> {
        let (frames, row) = (f0.len(), CURVES * POINTS + 1);
        ensure!(frames > 1 && filters.len() == 2 * frames * row && bursts.len() == 4 * frames * BURST_POINTS && noise.len() == frames * FRAME, "the network and the program do not fit together");
        self.excite(f0, noise);
        let empty = vec![Complex32::default(); self.windows.bins()];
        let (mut breath, mut pulses, mut result) = (empty.clone(), [(); 5].map(|_| empty.clone()), empty);
        let mut voice = Overlap::new(noise.len());
        for window in 0..=2 * frames {
            let half = window.min(2 * frames - 1); // there is one window more than half frames
            let drawn = &filters[half * row..][..row];
            self.windows.spectrum(noise, window, &mut breath);
            let nearby = &f0[(window / 2).saturating_sub(2)..(window.div_ceil(2) + 1).min(frames)];
            if nearby.iter().all(|&f| f <= UNVOICED_BELOW) {
                for (bin, out) in result.iter_mut().enumerate() {
                    *out = breath[bin] * self.between.at(&drawn[3 * POINTS..], bin).min(LOUDEST).exp();
                }
            } else {
                for (signal, spectrum) in self.signals.iter().zip(&mut pulses) {
                    self.windows.spectrum(signal, window, spectrum);
                }
                let shift = 0.5 * f64::from(drawn[row - 1]).tanh() * std::f64::consts::TAU;
                let turn = Complex64::cis(shift * (RATE / 2) as f64 / (self.windows.bins() - 1) as f64 / f64::from(f0[half / 2].max(60.0)));
                let mut angle = Complex64::new(1.0, 0.0);
                for (bin, out) in result.iter_mut().enumerate() {
                    let curve = |number: usize| self.between.at(&drawn[number * POINTS..], bin);
                    let (cos, sin) = (curve(1), curve(2));
                    let gain = curve(0).min(LOUDEST).exp() / (cos * cos + sin * sin).sqrt().max(1e-4);
                    let filter = Complex32::new(cos, sin) * Complex32::new(angle.re as f32, angle.im as f32) * gain;
                    let air: Complex32 = breath[bin] + (1..5).map(|i| pulses[i][bin] * curve(3 + i)).sum::<Complex32>();
                    *out = pulses[0][bin] * filter + air * curve(3).min(LOUDEST).exp();
                    angle *= turn;
                }
            }
            self.windows.add(&mut result, window, &mut voice);
        }

        let backwards: Vec<f32> = noise.iter().rev().copied().collect();
        let (mut spectrum, mut clicks) = (vec![Complex32::default(); self.bursts.bins()], Overlap::new(noise.len()));
        for window in 0..=4 * frames {
            let drawn = &bursts[window.min(4 * frames - 1) * BURST_POINTS..][..BURST_POINTS];
            self.bursts.spectrum(&backwards, window, &mut spectrum);
            for (bin, out) in spectrum.iter_mut().enumerate() {
                *out *= self.burst_between.at(drawn, bin).min(LOUDEST).exp();
            }
            self.bursts.add(&mut spectrum, window, &mut clicks);
        }
        Ok(voice.finish().zip(clicks.finish()).map(|(a, b)| a + b).collect())
    }

    /// The pitch is given for the centre of every frame. In between, the phase moves evenly.
    fn excite(&mut self, f0: &[f32], noise: &[f32]) {
        for signal in &mut self.signals {
            signal.clear();
            signal.resize(noise.len(), 0.0);
        }
        let [pulses, cos_1, sin_1, cos_2, sin_2] = &mut self.signals;
        let step = |i: usize| f64::from(f0[i]) * FRAME as f64 / RATE as f64; // cycles from the frame before to this one
        let (mut phase, mut before) = (0.0, 0.0);
        for (i, &pitch) in f0.iter().enumerate() {
            phase = f64::fract(phase + step(i));
            let now = phase as f32;
            if pitch > UNVOICED_BELOW {
                let count = ((HIGHEST / pitch).ceil() - 1.0).clamp(0.0, HARMONICS);
                let first = if i == 0 { (now, 0.0) } else { (before, step(i) as f32) };
                let second = (now, if i + 1 == f0.len() { 0.0 } else { step(i + 1) as f32 });
                for (half, (begin, speed)) in [first, second].into_iter().enumerate() {
                    let (start, passed) = (i * FRAME + half * FRAME / 2, 0.5 - 0.5 * half as f32);
                    let here = start..start + FRAME / 2;
                    let outputs = pulses[here.clone()].iter_mut().zip(&mut cos_1[here.clone()]).zip(&mut sin_1[here.clone()]).zip(&mut cos_2[here.clone()]).zip(&mut sin_2[here.clone()]);
                    for (j, (((((pulse, c1), s1), c2), s2), &air)) in outputs.zip(&noise[here]).enumerate() {
                        let cycles = begin + speed * (passed + (j as f32 + 0.5) / FRAME as f32);
                        let x = PI * (cycles - nearest(cycles));
                        // sin 2x + sin 4x + ... + sin 2nx = sin nx sin (n + 1)x / sin x
                        let (sin, cos) = (sine(x), sine(x + FRAC_PI_2));
                        let near = x.abs() < 1e-4;
                        let sum = sine(count * x) * sine((count + 1.0) * x) / if near { 1.0 } else { sin };
                        *pulse = 0.1 * if near { count * (count + 1.0) * x } else { sum };
                        let (once_cos, once_sin) = (1.0 - 2.0 * sin * sin, 2.0 * sin * cos);
                        (*c1, *s1) = (air * once_cos, air * once_sin);
                        (*c2, *s2) = (air * (2.0 * once_cos * once_cos - 1.0), air * 2.0 * once_sin * once_cos);
                    }
                }
            }
            before = now;
        }
    }
}

/// 1.5 * 2^23: a number of this size has no digits after the point, so adding it rounds.
const ROUNDER: f32 = 12_582_912.0;

#[inline(always)]
fn nearest(x: f32) -> f32 {
    (x + ROUNDER) - ROUNDER
}

/// Precise to about 1e-6 below 200. In contrast to `f32::sin`, the compiler can calculate several of these at once.
#[inline(always)]
fn sine(x: f32) -> f32 {
    let rounded = x * FRAC_1_PI + ROUNDER;
    let half_turns = rounded - ROUNDER;
    let x = (x - half_turns * 3.140_625) - half_turns * 9.676_536e-4; // pi in two parts, the first one without rounding
    let y = x * x;
    let sin = x + x * y * (-1.0 / 6.0 + y * (1.0 / 120.0 + y * (-1.0 / 5040.0 + y * (1.0 / 362_880.0 - y / 39_916_800.0))));
    f32::from_bits(sin.to_bits() ^ (rounded.to_bits() << 31)) // the last bit says whether the number of half turns is odd
}

/// Values at every frequency of a spectrum from a few points that are equally spaced for the ear.
struct Between(Vec<(usize, f32)>);

impl Between {
    fn new(bins: usize, points: usize) -> Self {
        let mel = |bin: usize| (RATE as f32 / 2.0 * bin as f32 / (bins - 1) as f32 / 700.0).ln_1p();
        Self((0..bins).map(|bin| {
            let position = mel(bin) / mel(bins - 1) * (points - 1) as f32;
            let lower = (position as usize).min(points - 2);
            (lower, position - lower as f32)
        }).collect())
    }

    #[inline(always)]
    fn at(&self, points: &[f32], bin: usize) -> f32 {
        let (lower, share) = self.0[bin];
        points[lower] * (1.0 - share) + points[lower + 1] * share
    }
}

/// Spectra of overlapping windows whose centres lie `hop` samples apart, and the way back.
struct Fourier {
    size: usize,
    hop: usize,
    window: Vec<f32>,
    forward: Arc<dyn RealToComplex<f32>>,
    backward: Arc<dyn ComplexToReal<f32>>,
    cut: Vec<f32>,
    scratch: Vec<Complex32>,
}

impl Fourier {
    fn new(size: usize, hop: usize) -> Self {
        let mut planner = RealFftPlanner::new();
        let (forward, backward) = (planner.plan_fft_forward(size), planner.plan_fft_inverse(size));
        let scratch = vec![Complex32::default(); forward.get_scratch_len().max(backward.get_scratch_len())];
        Self { size, hop, window: (0..size).map(|i| 0.5 - 0.5 * (TAU * i as f32 / size as f32).cos()).collect(), forward, backward, cut: vec![0.0; size], scratch }
    }

    fn bins(&self) -> usize {
        self.size / 2 + 1
    }

    /// Beyond its ends, a signal is continued by its mirror image.
    fn spectrum(&mut self, signal: &[f32], number: usize, into: &mut [Complex32]) {
        let (start, last) = ((number * self.hop) as isize - (self.size / 2) as isize, signal.len() as isize - 1);
        if start >= 0 && start as usize + self.size <= signal.len() {
            for ((cut, sample), window) in self.cut.iter_mut().zip(&signal[start as usize..]).zip(&self.window) {
                *cut = sample * window;
            }
        } else {
            for (i, (cut, window)) in self.cut.iter_mut().zip(&self.window).enumerate() {
                let at = (start + i as isize).abs();
                *cut = signal[at.min(2 * last - at) as usize] * window;
            }
        }
        self.forward.process_with_scratch(&mut self.cut, into, &mut self.scratch).expect("all lengths come from the same plan");
    }

    fn add(&mut self, spectrum: &mut [Complex32], number: usize, to: &mut Overlap) {
        let last = spectrum.len() - 1;
        (spectrum[0].im, spectrum[last].im) = (0.0, 0.0); // the spectrum of a real signal has nothing there
        self.backward.process_with_scratch(spectrum, &mut self.cut, &mut self.scratch).expect("all lengths come from the same plan");
        let (centre, half, scale) = (number * self.hop, self.size / 2, 1.0 / self.size as f32);
        let (skipped, start) = (half.saturating_sub(centre), centre.saturating_sub(half));
        let samples = to.sum[start..].iter_mut().zip(&mut to.weight[start..]);
        for ((sum, weight), (cut, window)) in samples.zip(self.cut[skipped..].iter().zip(&self.window[skipped..])) {
            *sum += cut * window * scale;
            *weight += window * window;
        }
    }
}

/// Windows on their way to becoming a signal again.
struct Overlap {
    sum: Vec<f32>,
    weight: Vec<f32>,
}

impl Overlap {
    fn new(samples: usize) -> Self {
        Self { sum: vec![0.0; samples], weight: vec![0.0; samples] }
    }

    fn finish(self) -> impl Iterator<Item = f32> {
        self.sum.into_iter().zip(self.weight).map(|(sum, weight)| sum / weight)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SILENT: f32 = -100.0;

    /// Neutral filters: the pulses, the noise and the bursts keep their sound and get the given loudness (as a logarithm).
    fn neutral(frames: usize, pulses: f32, noise: f32, bursts: f32) -> (Vec<f32>, Vec<f32>) {
        let row: Vec<f32> = (0..CURVES).flat_map(|c| [[pulses, 1.0, 0.0, noise, 0.0, 0.0, 0.0, 0.0][c]; POINTS]).chain([0.0]).collect();
        (row.repeat(2 * frames), vec![bursts; 4 * frames * BURST_POINTS])
    }

    fn close(a: &[f32], b: &[f32], tolerance: f32) {
        assert_eq!(a.len(), b.len());
        let worst = a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        assert!(worst < tolerance, "largest difference {worst}");
    }

    #[test]
    fn sine_is_a_sine() {
        for i in -200_000..200_000 {
            let x = i as f32 * 1e-3;
            assert!((f64::from(sine(x)) - f64::from(x).sin()).abs() < 2e-6, "{x}");
        }
    }

    #[test]
    fn neutral_filters_leave_the_pulses_alone_and_they_follow_the_pitch() {
        let f0 = [0.0, 200.0, 200.0, 200.0, 210.0, 220.0, 0.0, 0.0];
        let (filters, bursts) = neutral(f0.len(), 0.0, SILENT, SILENT);
        let noise = vec![1.0; f0.len() * FRAME];
        let mut sound = Sound::default();
        // Added up one by one, with the phase in double precision: it reaches the sum of all steps at the centre of a frame.
        let reached: Vec<f64> = f0.iter().scan(0.0, |sum, &f| { *sum += f64::from(f) / 80.0; Some(*sum) }).collect();
        let expected: Vec<f32> = (0..f0.len() * FRAME).map(|s| {
            let (i, position) = (s / FRAME, (s % FRAME) as f64 + 0.5 - 150.0);
            let speed = if position < 0.0 { f0[i] } else { f0.get(i + 1).copied().unwrap_or(0.0) };
            let cycles = reached[i] + position / 300.0 * f64::from(speed) / 80.0;
            let harmonics = if f0[i] > 0.0 { ((11_000.0 / f64::from(f0[i])).ceil() - 1.0).min(64.0) as usize } else { 0 };
            (1..=harmonics).map(|h| (std::f64::consts::TAU * h as f64 * cycles).sin()).sum::<f64>() as f32 * 0.1
        }).collect();
        close(&sound.render(&filters, &bursts, &f0, &noise).unwrap(), &expected, 2e-3);
        assert!(expected.iter().any(|x| x.abs() > 1.0));
    }

    #[test]
    fn noise_passes_and_bursts_are_made_from_it_backwards() {
        let noise: Vec<f32> = (0..4 * FRAME).map(|i| ((i * i) as f32 * 0.37).sin()).collect();
        let backwards: Vec<f32> = noise.iter().rev().copied().collect();
        let mut sound = Sound::default();
        for f0 in [[0.0; 4], [150.0; 4]] {
            let (filters, bursts) = neutral(4, SILENT, 0.0, SILENT);
            close(&sound.render(&filters, &bursts, &f0, &noise).unwrap(), &noise, 1e-5);
            let (filters, bursts) = neutral(4, SILENT, SILENT, 0.0);
            close(&sound.render(&filters, &bursts, &f0, &noise).unwrap(), &backwards, 1e-5);
        }
    }

    #[test]
    fn a_network_that_does_not_fit_is_refused() {
        let (filters, bursts) = neutral(4, 0.0, 0.0, 0.0);
        assert!(Sound::default().render(&filters[1..], &bursts, &[100.0; 4], &[0.0; 4 * FRAME]).is_err());
    }
}
