//! Offline 5-voice Rust synthesis engine, multi-cue script renderer, waveform peaks, WAV & SRT codecs.

use std::collections::VecDeque;
use std::time::Instant;

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use svaranva::numbers::speakable;
use svaranva::pieces::{pieces, word_ends, FAMILIAR};
use svaranva::reader::{day_first, Reader};
use svaranva::sound::RATE;
use svaranva::voice::{engine_from, Engine, Voice};

use crate::director;
use crate::embedded;

pub const VOICES: &[(&str, &str, &str, Option<i64>)] = &[
    ("svaranva", "Svaranva", "Main · US Female · 2.59 MB", None),
    ("american_woman", "Clara", "US Female", Some(0)),
    ("american_man", "Daniel", "US Male", Some(1)),
    ("indian_woman", "Kavya", "Indian Female", Some(2)),
    ("indian_man", "Arjun", "Indian Male", Some(3)),
];

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CueInput {
    pub text: String,
    #[serde(default = "default_voice")]
    pub voice: String,
    #[serde(default)]
    pub controls: [f32; 4],
    #[serde(default = "default_speed")]
    pub speed: f32,
    #[serde(default = "default_pause")]
    pub pause_s: f32,
}

fn default_voice() -> String {
    "svaranva".into()
}
fn default_speed() -> f32 {
    1.0
}
fn default_pause() -> f32 {
    0.30
}

#[derive(Debug, Clone, Deserialize)]
pub struct SynthRequest {
    pub cues: Vec<CueInput>,
    #[serde(default)]
    pub day_first: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WordTiming {
    pub word: String,
    pub start_s: f32,
    pub end_s: f32,
    pub cue_index: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct GuessedWord {
    pub word: String,
    pub ipa: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SynthResponse {
    pub take_id: u64,
    pub audio_url: String,
    pub duration_s: f32,
    pub synth_ms: f32,
    pub rtfx: f32,
    pub sample_rate: usize,
    pub peaks: Vec<f32>,
    pub words: Vec<WordTiming>,
    pub guessed: Vec<GuessedWord>,
    pub active_tags: Vec<String>,
    pub unsupported_tags: Vec<String>,
    pub normalized_preview: String,
    pub phonemes_preview: String,
}

pub struct StoredTake {
    pub id: u64,
    pub wav: Vec<u8>,
    pub words: Vec<WordTiming>,
}

pub struct StudioEngine {
    engine: Engine,
    reader: Reader,
    main_voice: Voice,
    four_voice: Option<Voice>,
    threads: usize,
    next_id: u64,
    takes: VecDeque<StoredTake>,
    default_day_first: bool,
}

impl StudioEngine {
    pub fn init() -> Result<Self> {
        let dll = embedded::ensure_onnxruntime_dll()?;
        let engine = engine_from(&dll)?;
        let threads = std::thread::available_parallelism()
            .map(|n| n.get().clamp(1, 4))
            .unwrap_or(2);

        let prosody = embedded::gunzip(embedded::PROSODY_MAIN_GZ)?;
        let decoder = embedded::gunzip(embedded::DECODER_MAIN_GZ)?;
        let guess = embedded::gunzip(embedded::GUESS_ONNX_GZ)?;

        let main_voice = Voice::load_from_memory(&prosody, &decoder, embedded::PHONEMES_JSON, &engine, threads)?;
        let mut reader = Reader::load_from_memory(
            embedded::ENGLISH_TSV_GZ,
            Some(embedded::MORE_WORDS_TSV_GZ),
            Some(&guess),
            Some(embedded::GUESS_JSON),
            &engine,
        )?;
        let df = day_first();
        reader.day_first = df;

        Ok(Self {
            engine,
            reader,
            main_voice,
            four_voice: None,
            threads,
            next_id: 1,
            takes: VecDeque::new(),
            default_day_first: df,
        })
    }

    pub fn default_day_first(&self) -> bool {
        self.default_day_first
    }

    fn ensure_four_voice(&mut self) -> Result<&mut Voice> {
        if self.four_voice.is_none() {
            let prosody = embedded::gunzip(embedded::PROSODY_FOUR_GZ)?;
            let decoder = embedded::gunzip(embedded::DECODER_FOUR_GZ)?;
            let v = Voice::load_from_memory(&prosody, &decoder, embedded::PHONEMES_JSON, &self.engine, self.threads)?;
            self.four_voice = Some(v);
        }
        Ok(self.four_voice.as_mut().unwrap())
    }

    pub fn get_take(&self, id: u64) -> Option<&StoredTake> {
        self.takes.iter().find(|t| t.id == id)
    }

    pub fn latest_take(&self) -> Option<&StoredTake> {
        self.takes.back()
    }

    pub fn synthesize(&mut self, req: &SynthRequest) -> Result<SynthResponse> {
        let active_cues: Vec<(usize, &CueInput)> = req
            .cues
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.text.trim().is_empty())
            .collect();
        if active_cues.is_empty() {
            bail!("Write some text first before speaking.");
        }

        self.reader.day_first = req.day_first.unwrap_or(self.default_day_first);
        let started = Instant::now();

        let mut full_audio: Vec<f32> = Vec::new();
        let mut all_words: Vec<WordTiming> = Vec::new();
        let mut guessed_map: Vec<GuessedWord> = Vec::new();
        let mut active_tags: Vec<String> = Vec::new();
        let mut unsupported_tags: Vec<String> = Vec::new();
        let mut norm_parts: Vec<String> = Vec::new();
        let mut ph_parts: Vec<String> = Vec::new();

        let inter_piece_pause = (0.20 * RATE as f32).round() as usize;

        for (pos, (cue_idx, cue)) in active_cues.iter().enumerate() {
            let voice_id = resolve_voice(&cue.voice)?;
            let base_speed = cue.speed.clamp(0.60, 1.50);
            let base_controls = [
                cue.controls[0].clamp(-1.0, 1.0),
                cue.controls[1].clamp(-1.0, 1.0),
                cue.controls[2].clamp(-1.0, 1.0),
                cue.controls[3].clamp(-1.0, 1.0),
            ];

            let parsed = director::parse_tagged(cue.text.trim());
            for u in parsed.unsupported_tags {
                if !unsupported_tags.contains(&u) {
                    unsupported_tags.push(u);
                }
            }
            if parsed.segments.is_empty() {
                continue;
            }

            for seg in &parsed.segments {
                if seg.style_tag != "normal" {
                    let lbl = format!("[{}]", seg.style_tag);
                    if !active_tags.contains(&lbl) {
                        active_tags.push(lbl);
                    }
                }
                if !seg.stressed_words.is_empty() && !active_tags.iter().any(|x| x == "((stress))") {
                    active_tags.push("((stress))".into());
                }
                if seg.pause_after_s >= 0.15 && !active_tags.iter().any(|x| x == "[pause]") {
                    active_tags.push("[pause]".into());
                }

                let eff_speed = (base_speed * seg.speed_mult).clamp(0.60, 1.50);
                let eff_controls = [
                    (base_controls[0] + seg.controls_delta[0]).clamp(-1.0, 1.0),
                    (base_controls[1] + seg.controls_delta[1]).clamp(-1.0, 1.0),
                    (base_controls[2] + seg.controls_delta[2]).clamp(-1.0, 1.0),
                    (base_controls[3] + seg.controls_delta[3]).clamp(-1.0, 1.0),
                ];

                let clean_text = seg.text.trim();
                if clean_text.is_empty() {
                    continue;
                }
                let spoken_text = speakable(clean_text, self.reader.day_first);
                norm_parts.push(spoken_text);

                let reading = self.reader.read(clean_text)?;
                ph_parts.push(reading.phonemes.clone());
                for g in &reading.guessed {
                    if !guessed_map.iter().any(|x| x.word.eq_ignore_ascii_case(g)) {
                        let ipa = self.reader.guess_word(g).ok().flatten().unwrap_or_default();
                        guessed_map.push(GuessedWord { word: g.clone(), ipa });
                    }
                }

                let display_words: Vec<String> = display_tokens(clean_text);
                let total_display_words = display_words.len().max(1);
                let seg_start_sample = full_audio.len();
                let mut seg_word_ends: Vec<usize> = Vec::new();
                let chunks = pieces(&reading.phonemes, FAMILIAR);
                let total_ph_words: usize = chunks.iter().map(|c| c.split_whitespace().count()).sum::<usize>().max(1);
                let mut ph_word_cursor = 0usize;

                for (ci, chunk) in chunks.iter().enumerate() {
                    if chunk.trim().is_empty() {
                        continue;
                    }
                    if ci > 0 {
                        full_audio.resize(full_audio.len() + inter_piece_pause, 0.0);
                    }
                    let piece_offset = full_audio.len();
                    let mut seg_sculpt = seg.sculpt.clone();
                    seg_sculpt.stress_spans = map_stress_spans(
                        chunk,
                        ph_word_cursor,
                        total_ph_words,
                        total_display_words,
                        &seg.stressed_words,
                    );
                    ph_word_cursor += chunk.split_whitespace().count();

                    let speech = match voice_id {
                        None => {
                            let ids = self.main_voice.encode(chunk)?;
                            self.main_voice.say_sculpted(&ids, eff_controls, eff_speed, None, &seg_sculpt, None)?
                        }
                        Some(vid) => {
                            let fv = self.ensure_four_voice()?;
                            let ids = fv.encode(chunk)?;
                            fv.say_sculpted(&ids, eff_controls, eff_speed, Some(vid), &seg_sculpt, None)?
                        }
                    };
                    for end in word_ends(chunk, &speech.ends) {
                        seg_word_ends.push(piece_offset + end);
                    }
                    append_smooth(&mut full_audio, &speech.audio);
                }

                let seg_end_sample = full_audio.len();
                let mapped = align_words(&display_words, &seg_word_ends, seg_start_sample, seg_end_sample, *cue_idx);
                all_words.extend(mapped);

                if seg.pause_after_s > 0.0 {
                    let ps = (seg.pause_after_s * RATE as f32).round() as usize;
                    full_audio.resize(full_audio.len() + ps, 0.0);
                }
            }

            if pos + 1 < active_cues.len() {
                let pause_samples = (cue.pause_s.clamp(0.0, 5.0) * RATE as f32).round() as usize;
                full_audio.resize(full_audio.len() + pause_samples, 0.0);
            }
        }

        let synth_ms = started.elapsed().as_secs_f32() * 1000.0;
        let duration_s = full_audio.len() as f32 / RATE as f32;
        let rtfx = if synth_ms > 0.0 { duration_s / (synth_ms / 1000.0) } else { 0.0 };
        let peaks = compute_peaks(&full_audio, 240);
        let wav = encode_wav(&full_audio);

        let take_id = self.next_id;
        self.next_id += 1;
        self.takes.push_back(StoredTake {
            id: take_id,
            wav,
            words: all_words.clone(),
        });
        while self.takes.len() > 8 {
            self.takes.pop_front();
        }

        Ok(SynthResponse {
            take_id,
            audio_url: format!("/audio/{take_id}.wav"),
            duration_s,
            synth_ms,
            rtfx,
            sample_rate: RATE,
            peaks,
            words: all_words,
            guessed: guessed_map,
            active_tags,
            unsupported_tags,
            normalized_preview: norm_parts.join(" "),
            phonemes_preview: ph_parts.join(" "),
        })
    }
}

/// Map stressed word indices from `((word))` onto exact phoneme index spans `(start_id, end_id, level)` in `chunk`.
fn map_stress_spans(
    chunk: &str,
    ph_word_offset: usize,
    total_ph_words: usize,
    total_display_words: usize,
    stressed_words: &[(usize, u8)],
) -> Vec<(usize, usize, u8)> {
    if stressed_words.is_empty() {
        return Vec::new();
    }
    let chars: Vec<char> = chunk.chars().collect();
    let mut word_spans: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        while i < chars.len() && chars[i] == ' ' {
            i += 1;
        }
        let start = i;
        while i < chars.len() && chars[i] != ' ' {
            i += 1;
        }
        if i > start {
            // +1 offset for leading BOS id=0 in `Voice::encode`
            word_spans.push((start + 1, i + 1));
        }
    }
    let mut out = Vec::new();
    for &(w_idx, level) in stressed_words {
        let target_ph = (w_idx * total_ph_words) / total_display_words.max(1);
        if target_ph >= ph_word_offset && target_ph < ph_word_offset + word_spans.len() {
            let (a, b) = word_spans[target_ph - ph_word_offset];
            out.push((a, b, level));
        }
    }
    out
}

/// Append a rendered audio segment with 6 ms edge fade so tag/mood transitions never click.
fn append_smooth(dst: &mut Vec<f32>, src: &[f32]) {
    if src.is_empty() {
        return;
    }
    const EDGE: usize = 144; // 6 ms at 24 kHz
    let start = dst.len();
    dst.extend_from_slice(src);
    let n = src.len();
    let f = EDGE.min(n / 2);
    for i in 0..f {
        let g = i as f32 / f as f32;
        dst[start + i] *= g;
        dst[start + n - 1 - i] *= g;
    }
}

fn resolve_voice(name: &str) -> Result<Option<i64>> {
    for &(id, _, _, slot) in VOICES {
        if id == name {
            return Ok(slot);
        }
    }
    bail!("unknown voice: {name}")
}

/// Strip `[word](/ipa/)` markup down to visible `word` tokens for read-along highlighting.
fn display_tokens(text: &str) -> Vec<String> {
    let mut cleaned = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '[' {
            if let Some(close_br) = chars[i + 1..].iter().position(|&c| c == ']') {
                let close_idx = i + 1 + close_br;
                if close_idx + 2 < chars.len() && chars[close_idx + 1] == '(' && chars[close_idx + 2] == '/' {
                    if let Some(end_paren) = chars[close_idx + 3..].iter().position(|&c| c == ')') {
                        for &c in &chars[i + 1..close_idx] {
                            cleaned.push(c);
                        }
                        i = close_idx + 3 + end_paren + 1;
                        continue;
                    }
                }
            }
        }
        cleaned.push(chars[i]);
        i += 1;
    }
    cleaned.split_whitespace().map(|s| s.to_owned()).collect()
}

fn align_words(
    words: &[String],
    phoneme_word_ends: &[usize],
    cue_start: usize,
    cue_end: usize,
    cue_index: usize,
) -> Vec<WordTiming> {
    if words.is_empty() || cue_end <= cue_start {
        return Vec::new();
    }
    let sr = RATE as f32;
    let n = words.len();
    let m = phoneme_word_ends.len();
    let mut out = Vec::with_capacity(n);

    if m == n {
        let mut prev = cue_start;
        for (w, &end_s) in words.iter().zip(phoneme_word_ends.iter()) {
            let end_clamped = end_s.max(prev);
            out.push(WordTiming {
                word: w.clone(),
                start_s: prev as f32 / sr,
                end_s: end_clamped as f32 / sr,
                cue_index,
            });
            prev = end_clamped;
        }
        return out;
    }

    // Proportional mapping when number expansion (e.g. 14:30 -> "fourteen thirty") changes word count.
    let mut prev = cue_start;
    for (i, w) in words.iter().enumerate() {
        let end_sample = if m > 0 {
            let target = ((i + 1) * m).div_ceil(n).saturating_sub(1).min(m - 1);
            phoneme_word_ends[target]
        } else {
            cue_start + ((i + 1) * (cue_end - cue_start)) / n
        }
        .max(prev);
        out.push(WordTiming {
            word: w.clone(),
            start_s: prev as f32 / sr,
            end_s: end_sample as f32 / sr,
            cue_index,
        });
        prev = end_sample;
    }
    out
}

pub fn compute_peaks(audio: &[f32], bins: usize) -> Vec<f32> {
    if audio.is_empty() || bins == 0 {
        return vec![0.0; bins];
    }
    let mut out = Vec::with_capacity(bins);
    let step = (audio.len() as f64) / (bins as f64);
    let mut global_max = 1e-4_f32;
    for i in 0..bins {
        let a = (i as f64 * step) as usize;
        let b = (((i + 1) as f64 * step) as usize).max(a + 1).min(audio.len());
        let mut peak = 0.0_f32;
        for &s in &audio[a..b] {
            let v = s.abs();
            if v > peak {
                peak = v;
            }
        }
        if peak > global_max {
            global_max = peak;
        }
        out.push(peak);
    }
    for v in &mut out {
        *v = (*v / global_max).powf(0.75);
    }
    out
}

pub fn encode_wav(audio: &[f32]) -> Vec<u8> {
    let data_bytes = (audio.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&(RATE as u32).to_le_bytes());
    out.extend_from_slice(&((RATE * 2) as u32).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in audio {
        let q = (s.clamp(-1.0, 1.0) * 32767.0).round() as i16;
        out.extend_from_slice(&q.to_le_bytes());
    }
    out
}

pub fn format_srt(words: &[WordTiming]) -> String {
    let mut out = String::new();
    let mut idx = 1usize;
    let mut cur: Vec<&WordTiming> = Vec::new();
    let flush = |out: &mut String, idx: &mut usize, cur: &mut Vec<&WordTiming>| {
        if cur.is_empty() {
            return;
        }
        let start = cur.first().unwrap().start_s;
        let end = cur.last().unwrap().end_s.max(start + 0.15);
        let text: Vec<&str> = cur.iter().map(|w| w.word.as_str()).collect();
        out.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            *idx,
            srt_ts(start),
            srt_ts(end),
            text.join(" ")
        ));
        *idx += 1;
        cur.clear();
    };
    for w in words {
        let cue_changed = cur.last().is_some_and(|p| p.cue_index != w.cue_index);
        if cue_changed || cur.len() >= 9 {
            flush(&mut out, &mut idx, &mut cur);
        }
        cur.push(w);
        if w.word.ends_with(['.', '!', '?', '…']) && cur.len() >= 3 {
            flush(&mut out, &mut idx, &mut cur);
        }
    }
    flush(&mut out, &mut idx, &mut cur);
    out
}

fn srt_ts(sec: f32) -> String {
    let total_ms = (sec.max(0.0) * 1000.0).round() as u64;
    let h = total_ms / 3_600_000;
    let m = (total_ms % 3_600_000) / 60_000;
    let s = (total_ms % 60_000) / 1000;
    let ms = total_ms % 1000;
    format!("{h:02}:{m:02}:{s:02},{ms:03}")
}
