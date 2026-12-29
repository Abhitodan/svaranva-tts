//! An exported voice: two networks and the phoneme inventory. The samples are calculated in `sound`.

use std::{collections::HashMap, env, path::Path};

use anyhow::{ensure, Context, Result};
use ort::{session::Session, value::Tensor};
pub use ort::environment::Environment as Engine;
use ort::environment::Environment;
use serde_json::Value;

use crate::folder::Folder;
use crate::sound::{Sound, FRAME, RATE};

/// Samples for every unit of duration.
const UNIT: usize = 600;

/// The same numbers as in `svaranva/export.py`. Frames in the first piece of a stream and in the others, frames around a piece
/// that is made alone, samples over which two pieces are blended, and frames kept before the first phoneme.
const FIRST: usize = 24;
const THEN: usize = 160;
const CONTEXT: usize = 4;
const FADE: usize = 240;
const ONSET: usize = 10;

/// What the networks have planned for a text.
struct Plan {
    filters: Vec<f32>,
    bursts: Vec<f32>,
    f0: Vec<f32>,
    ends: Vec<usize>,
}

/// Start ONNX Runtime, once per program. The library lies next to the program, or where SVARANVA_ONNXRUNTIME points.
pub fn engine() -> Result<Environment> {
    let name = format!("{}onnxruntime{}", env::consts::DLL_PREFIX, env::consts::DLL_SUFFIX);
    let library = match env::var_os("SVARANVA_ONNXRUNTIME") {
        Some(path) => path.into(),
        None => env::current_exe()?.with_file_name(name),
    };
    engine_from(&library)
}

/// The same with a library from another place, for a voice that lives inside other programs.
pub fn engine_from(library: &Path) -> Result<Environment> {
    Ok(ort::init_from(library).with_context(|| format!("cannot load ONNX Runtime from {}", library.display()))?.build()?)
}

pub(crate) fn open(engine: &Environment, graph: &[u8], threads: usize) -> ort::Result<Session> {
    Session::builder(engine)?.with_intra_threads(threads)?.with_inter_threads(1)?.commit_from_memory(graph)
}

pub struct Voice {
    prosody: Session,
    decoder: Session,
    sound: Sound,
    phonemes: HashMap<char, i64>,
    noise: Noise,
    /// Size of the files that speaking needs.
    pub bytes: usize,
}

/// Acoustic delivery shaping applied between prosody/decoder networks and physical source-filter synthesis.
#[derive(Debug, Clone, Default)]
pub struct Sculpt {
    /// Pitch shift in semitones on voiced frames.
    pub pitch_st: f32,
    /// Log multiplier on F0 range around sentence mean.
    pub range_log: f32,
    /// Output loudness shift in decibels.
    pub energy_db: f32,
    /// Breathiness (0..1): softens upper harmonics and lifts aspiration noise.
    pub breath: f32,
    /// Vocal tension (0..1): brightens upper harmonic slope.
    pub tense: f32,
    /// Irregular 5.8 Hz vocal vibrato/tremor (0..1) on voiced F0.
    pub tremble: f32,
    /// Full breathy whisper mode: strongly suppresses vocal-cord harmonics, lifts filtered breath.
    pub whisper: bool,
    /// Emphasized phoneme index ranges `(start_id_idx, end_id_idx, level)` where level is 2 (`((w))`) or 3 (`(((w)))`).
    pub stress_spans: Vec<(usize, usize, u8)>,
}

pub struct Speech {
    pub audio: Vec<f32>,
    /// The sample at which every phoneme ends, with the silence before the first and after the last one.
    pub ends: Vec<usize>,
}

impl Voice {
    pub fn load(folder: &Folder, engine: &Environment, threads: usize) -> Result<Self> {
        let (prosody, decoder, inventory) = (folder.read("prosody.onnx")?, folder.read("decoder.onnx")?, folder.read("phonemes.json")?);
        Self::load_from_memory(&prosody, &decoder, &inventory, engine, threads)
    }

    /// Load a voice directly from embedded ONNX & phoneme-table bytes in RAM (zero disk reads).
    pub fn load_from_memory(prosody: &[u8], decoder: &[u8], inventory: &[u8], engine: &Environment, threads: usize) -> Result<Self> {
        let symbols: HashMap<String, i64> = serde_json::from_slice::<Value>(inventory)?.as_object().context("phonemes.json holds no object")?
            .iter().map(|(symbol, id)| Ok((symbol.clone(), id.as_i64().context("a phoneme without a number")?))).collect::<Result<_>>()?;
        Ok(Self {
            prosody: open(engine, prosody, threads)?,
            decoder: open(engine, decoder, threads)?,
            sound: Sound::default(),
            phonemes: symbols.iter().filter_map(|(symbol, &id)| Some((symbol.chars().next()?, id))).collect(),
            noise: Noise(0),
            bytes: prosody.len() + decoder.len() + inventory.len(),
        })
    }

    pub fn encode(&self, phonemes: &str) -> Result<Vec<i64>> {
        let known = phonemes.chars().map(|p| self.phonemes.get(&p).copied().with_context(|| format!("not in the phoneme inventory: {p}")));
        [Ok(0)].into_iter().chain(known).chain([Ok(0)]).collect()
    }

    /// `controls`: rate, pitch, range, energy; zero leaves the voice as it is. `noise`: None makes new noise.
    pub fn say(&mut self, ids: &[i64], controls: [f32; 4], speed: f32, noise: Option<Vec<f32>>) -> Result<Speech> {
        self.say_voice(ids, controls, speed, None, noise)
    }

    /// Same as `say`, with optional `voice_id` for multi-speaker bundles (`four_voices`).
    pub fn say_voice(&mut self, ids: &[i64], controls: [f32; 4], speed: f32, voice_id: Option<i64>, noise: Option<Vec<f32>>) -> Result<Speech> {
        let plan = self.plan_voice(ids, controls, speed, voice_id)?;
        let noise = self.breath(plan.f0.len(), noise)?;
        Ok(Speech { audio: self.sound.render(&plan.filters, &plan.bursts, &plan.f0, &noise)?, ends: plan.ends })
    }

    /// Synthesize with physical source-filter sculpting (whisper, stress emphasis, tremble, tense, pitch/energy).
    pub fn say_sculpted(
        &mut self,
        ids: &[i64],
        controls: [f32; 4],
        speed: f32,
        voice_id: Option<i64>,
        sculpt: &Sculpt,
        noise: Option<Vec<f32>>,
    ) -> Result<Speech> {
        let mut plan = self.plan_voice(ids, controls, speed, voice_id)?;
        let frames = plan.f0.len();
        let mut gain_curve = vec![1.0_f32; frames];

        // 1. Compute voiced mean pitch in semitones
        let mut sum_st = 0.0_f32;
        let mut voiced_n = 0usize;
        for &f in &plan.f0 {
            if f > 60.0 {
                sum_st += 12.0 * f.log2();
                voiced_n += 1;
            }
        }
        let mean_st = if voiced_n > 0 { sum_st / voiced_n as f32 } else { 0.0 };

        // 2. Per-frame F0 boost & gain boost from stressed phoneme spans ((word)) / (((word)))
        let mut frame_st_boost = vec![0.0_f32; frames];
        for &(a, b, level) in &sculpt.stress_spans {
            if a >= b || a >= plan.ends.len() {
                continue;
            }
            let start_sample = if a == 0 { 0 } else { plan.ends[a - 1] };
            let end_sample = plan.ends[b.min(plan.ends.len() - 1)];
            let fa = (start_sample / FRAME).min(frames.saturating_sub(1));
            let fb = (end_sample / FRAME).clamp(fa + 1, frames);
            let center = (fa as f32 + fb as f32) * 0.5;
            let sigma = ((fb - fa) as f32 * 0.38).max(2.0);
            let (peak_st, boost_db) = if level >= 3 { (3.8_f32, 4.2_f32) } else { (2.6_f32, 3.0_f32) };
            let lin_boost = 10.0_f32.powf(boost_db / 20.0);
            for t in fa..fb {
                let d = (t as f32 - center) / sigma;
                let env = (-0.5 * d * d).exp();
                frame_st_boost[t] += peak_st * env;
                gain_curve[t] *= 1.0 + (lin_boost - 1.0) * (0.45 + 0.55 * env);
            }
        }

        // 3. Apply pitch shift, range scaling, and irregular vocal tremor on voiced frames
        let range_mult = sculpt.range_log.exp();
        let needs_f0 = sculpt.pitch_st.abs() > 1e-4
            || sculpt.range_log.abs() > 1e-4
            || sculpt.tremble > 1e-4
            || !sculpt.stress_spans.is_empty();
        if needs_f0 && voiced_n > 0 {
            for (t, f) in plan.f0.iter_mut().enumerate() {
                if *f > 60.0 {
                    let sec = t as f32 * FRAME as f32 / RATE as f32;
                    let shake = if sculpt.tremble > 1e-4 {
                        sculpt.tremble * 0.48 * (std::f32::consts::TAU * 5.8 * sec + 1.5 * (std::f32::consts::TAU * 0.9 * sec).sin()).sin()
                    } else {
                        0.0
                    };
                    let st = mean_st + (12.0 * f.log2() - mean_st) * range_mult + sculpt.pitch_st + frame_st_boost[t] + shake;
                    *f = 2.0_f32.powf(st / 12.0).clamp(62.0, 520.0);
                }
            }
        }

        // 4. Sculpt physical source-filter harmonic (curve 0) and aspiration noise (curve 3) gains
        let breath = if sculpt.whisper { 1.0 } else { sculpt.breath.clamp(0.0, 1.0) };
        let tense = sculpt.tense.clamp(-0.6, 1.0);
        if sculpt.whisper || breath > 1e-4 || tense.abs() > 1e-4 {
            const POINTS: usize = 80;
            const ROW: usize = 8 * POINTS + 1;
            for half in 0..(2 * frames) {
                let f_idx = (half / 2).min(frames - 1);
                if plan.f0[f_idx] <= 10.0 {
                    continue;
                }
                let row = &mut plan.filters[half * ROW..(half + 1) * ROW];
                for p in 0..POINTS {
                    let h = p as f32 / (POINTS - 1) as f32;
                    if sculpt.whisper {
                        // Suppress vocal-cord pulses strongly; boost breath/noise channel so formants whisper clearly
                        row[p] -= 3.6 + 1.8 * h;
                        row[3 * POINTS + p] += 1.25 - 0.15 * h;
                    } else {
                        row[p] += -breath * (0.25 + 1.9 * h) + tense * 1.15 * (h - 0.25);
                        row[3 * POINTS + p] += breath * 1.05;
                    }
                }
            }
        }

        let noise = self.breath(frames, noise)?;
        let mut audio = self.sound.render(&plan.filters, &plan.bursts, &plan.f0, &noise)?;

        // 5. Apply smooth per-sample loudness envelope (global dB + stressed-word emphasis)
        let base_gain = 10.0_f32.powf(sculpt.energy_db / 20.0);
        let whisper_gain = if sculpt.whisper { 0.62 } else { 1.0 };
        let total_base = base_gain * whisper_gain;
        if (total_base - 1.0).abs() > 1e-3 || !sculpt.stress_spans.is_empty() {
            for (s, sample) in audio.iter_mut().enumerate() {
                let fi = (s / FRAME).min(frames.saturating_sub(1));
                *sample = (*sample * total_base * gain_curve[fi]).clamp(-0.99, 0.99);
            }
        }

        Ok(Speech { audio, ends: plan.ends })
    }

    /// Like `say`, but hands over the sound in pieces, so that the first can be played while the others are made. `early`: without
    /// most of the silence before the first phoneme. Returns where the phonemes end in what was handed over.
    pub fn tell(&mut self, ids: &[i64], controls: [f32; 4], speed: f32, early: bool, noise: Option<Vec<f32>>, hear: impl FnMut(&[f32]) -> Result<()>) -> Result<Vec<usize>> {
        self.stream(ids, controls, speed, early, noise, |_| (), hear)
    }

    /// Like `tell`, but says where the phonemes will end before the first sound is handed over.
    #[allow(clippy::too_many_arguments)]
    pub fn stream(&mut self, ids: &[i64], controls: [f32; 4], speed: f32, early: bool, noise: Option<Vec<f32>>, planned: impl FnOnce(&[usize]), mut hear: impl FnMut(&[f32]) -> Result<()>) -> Result<Vec<usize>> {
        let plan = self.plan(ids, controls, speed)?;
        let (n, start) = (plan.f0.len(), if early { (plan.ends[0] / FRAME).saturating_sub(ONSET) } else { 0 });
        let ends: Vec<usize> = plan.ends.iter().map(|end| end.saturating_sub(start * FRAME)).collect();
        planned(&ends);
        let noise = self.breath(n, noise)?;
        let (wide, narrow) = (plan.filters.len() / n, plan.bursts.len() / n);
        let phase: Vec<f64> = plan.f0.iter().scan(0.0, |turned, &f| {
            *turned += f64::from(f) * FRAME as f64 / RATE as f64;
            Some(*turned)
        }).collect();
        let (mut a, mut tail) = (start, Vec::new());
        while a < n {
            let b = n.min(a + if a == start { FIRST } else { THEN });
            let (left, right) = (a.saturating_sub(CONTEXT), n.min(b + CONTEXT));
            let mut f0 = plan.f0[left..right].to_vec();
            if left > 0 {
                f0[0] = (phase[left].fract() * RATE as f64 / FRAME as f64) as f32; // never heard, but leads to the phase of the whole sentence
            }
            let mut sound = self.sound.render(&plan.filters[left * wide..right * wide], &plan.bursts[left * narrow..right * narrow], &f0, &noise[left * FRAME..right * FRAME])?;
            let (from, to) = ((a - left) * FRAME, (b - left) * FRAME);
            for (i, (new, old)) in sound[from..to].iter_mut().zip(&tail).enumerate() {
                *new += (old - *new) * (1.0 - i as f32 / (FADE - 1) as f32);
            }
            tail = sound[to..sound.len().min(to + FADE)].to_vec();
            hear(&sound[from..to])?;
            a = b;
        }
        Ok(ends)
    }

    fn breath(&mut self, frames: usize, given: Option<Vec<f32>>) -> Result<Vec<f32>> {
        let noise = given.unwrap_or_else(|| self.noise.samples(frames * FRAME));
        ensure!(noise.len() == frames * FRAME, "this sentence needs {} samples of noise, not {}", frames * FRAME, noise.len());
        Ok(noise)
    }

    fn plan(&mut self, ids: &[i64], controls: [f32; 4], speed: f32) -> Result<Plan> {
        self.plan_voice(ids, controls, speed, None)
    }

    fn plan_voice(&mut self, ids: &[i64], controls: [f32; 4], speed: f32, voice_id: Option<i64>) -> Result<Plan> {
        let read = match voice_id {
            Some(vid) => self.prosody.run(ort::inputs![
                "ids" => Tensor::from_array(([1, ids.len()], ids.to_vec()))?,
                "controls" => Tensor::from_array(([1, 4], controls.to_vec()))?,
                "speed" => Tensor::from_array(([1], vec![speed]))?,
                "voice_id" => Tensor::from_array(([1], vec![vid]))?,
            ])?,
            None => self.prosody.run(ort::inputs![
                "ids" => Tensor::from_array(([1, ids.len()], ids.to_vec()))?,
                "controls" => Tensor::from_array(([1, 4], controls.to_vec()))?,
                "speed" => Tensor::from_array(([1], vec![speed]))?,
            ])?,
        };
        let ends = read["frames"].try_extract_tensor::<i64>()?.1.iter().scan(0, |end, &frames| {
            *end += frames as usize * UNIT;
            Some(*end)
        }).collect();
        let drawn = match voice_id {
            Some(vid) => self.decoder.run(ort::inputs![
                "content" => &read["content"],
                "f0" => &read["f0"],
                "energy" => &read["energy"],
                "voice_id" => Tensor::from_array(([1], vec![vid]))?,
            ])?,
            None => self.decoder.run(ort::inputs!["content" => &read["content"], "f0" => &read["f0"], "energy" => &read["energy"]])?,
        };
        let floats = |outputs: &ort::session::SessionOutputs, name: &str| Ok::<_, anyhow::Error>(outputs[name].try_extract_tensor::<f32>()?.1.to_vec());
        Ok(Plan { filters: floats(&drawn, "filters")?, bursts: floats(&drawn, "bursts")?, f0: floats(&read, "f0")?, ends })
    }
}

/// Normal random numbers, from which breath and voiceless sounds are made.
struct Noise(u64);

impl Noise {
    /// Steele, Lea and Flood's SplitMix64, as a number above 0 and up to 1.
    fn uniform(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (((z ^ (z >> 31)) >> 40) + 1) as f32 / (1u64 << 24) as f32
    }

    /// Box and Muller's method.
    fn samples(&mut self, count: usize) -> Vec<f32> {
        let mut out = Vec::with_capacity(count + 1);
        while out.len() < count {
            let (radius, angle) = ((-2.0 * self.uniform().ln()).sqrt(), std::f32::consts::TAU * self.uniform());
            out.extend([radius * angle.cos(), radius * angle.sin()]);
        }
        out.truncate(count);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_is_normal_and_does_not_repeat_itself() {
        let mut noise = Noise(0);
        let x = noise.samples(200_001);
        let moment = |n: i32| x.iter().map(|&v| (v as f64).powi(n)).sum::<f64>() / x.len() as f64;
        assert!(moment(1).abs() < 0.01 && (moment(2) - 1.0).abs() < 0.02 && moment(3).abs() < 0.04 && (moment(4) - 3.0).abs() < 0.1);
        let next = noise.samples(1000);
        assert!(next != x[..1000]);
    }
}
