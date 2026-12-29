//! Pure-Rust Auto-Enhancer (`enhance_text`) and inline performance tag parser (`parse_tagged`).
//!
//! Honest by design:
//! - Supported audible tags (reshaped physically in `Voice::say_sculpted`):
//!   `[calm]`, `[lively]`, `[slow]`, `[brisk]`, `[normal]`, `[whisper]`, `[warm]`, `[sad]`,
//!   `[firm]`, `[fearful]`, `[pause]`, `[pause:0.4]`, `((stress))`, `(((strong stress)))`,
//!   and `[word](/ipa/)` pronunciation overrides.
//! - Unsupported non-speech vocalizations (`[laugh]`, `[sigh]`, `[gasp]`, `[sob]`, etc.):
//!   never spoken literally; converted cleanly to a short pause and transparently reported.

use serde::Serialize;
use svaranva::voice::Sculpt;

const UNSUPPORTED_SOUNDS: &[&str] = &[
    "laugh", "laughs", "laughing", "chuckle", "giggle", "sigh", "gasp", "sob", "cry", "crying",
    "cough", "yawn", "gulp", "breath", "inhale", "exhale", "clear_throat", "groan", "shush",
];

const STRONG_WORDS: &[&str] = &[
    "never", "hardly", "barely", "nothing", "nobody", "impossible", "absolutely", "completely",
    "totally", "finally", "everything", "exactly", "definitely", "really", "incredible",
    "amazing", "worst", "best", "every",
];

const SHOUTED_WORDS: &[&str] = &[
    "never", "hardly", "barely", "nothing", "nobody", "impossible", "absolutely", "completely",
    "totally", "finally", "everything", "exactly", "definitely", "really", "incredible",
    "amazing", "worst", "best", "every", "not", "no", "yes", "now", "stop", "always", "very",
    "so", "too", "all", "must", "only", "huge", "again", "why", "what", "how", "please", "wait",
    "done", "free", "new", "love", "hate", "more", "most", "big", "great", "good", "bad",
    "right", "wrong", "today", "ever", "cannot", "don't", "can't", "won't", "didn't", "this",
    "that",
];

const GRAVE_WORDS: &[&str] = &[
    "sorry", "passed away", "died", "death", "funeral", "condolences", "unfortunately", "sadly",
    "regret", "bad news", "heartbroken", "grieving", "your loss",
];

const GLAD_WORDS: &[&str] = &[
    "congratulations", "congrats", "hooray", "yay", "we won", "you won", "i won", "amazing",
    "fantastic", "wonderful", "great news", "good news", "can't wait", "so excited", "thrilled",
];

const CAREFUL_WORDS: &[&str] = &[
    "code", "number", "password", "pin", "reference", "serial", "dial", "call", "platform", "gate",
    "flight",
];

const TURN_PREFIXES: &[&str] = &["However", "Suddenly", "Meanwhile", "Yet", "Still", "But"];

#[derive(Debug, Clone, Serialize)]
pub struct EnhanceResult {
    pub marked: String,
    pub reasons: Vec<String>,
    pub unsupported: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct DirectedSegment {
    pub text: String,
    /// Stressed words inside `text`: `(word_index_0_based, level 2 or 3)`.
    pub stressed_words: Vec<(usize, u8)>,
    pub style_tag: String,
    pub controls_delta: [f32; 4],
    pub speed_mult: f32,
    pub sculpt: Sculpt,
    pub pause_after_s: f32,
}

#[derive(Debug, Clone)]
pub struct ParsedScript {
    pub segments: Vec<DirectedSegment>,
    pub unsupported_tags: Vec<String>,
}

#[derive(Debug, Clone)]
struct MoodPreset {
    controls_delta: [f32; 4],
    speed_mult: f32,
    sculpt: Sculpt,
}

fn mood_preset(tag: &str) -> Option<MoodPreset> {
    let mut s = Sculpt::default();
    match tag {
        "normal" | "neutral" => Some(MoodPreset {
            controls_delta: [0.0, 0.0, 0.0, 0.0],
            speed_mult: 1.0,
            sculpt: s,
        }),
        "calm" => {
            s.pitch_st = -1.1;
            s.range_log = -0.22;
            s.energy_db = -1.8;
            s.breath = 0.25;
            Some(MoodPreset {
                controls_delta: [-0.30, -0.25, -0.25, -0.25],
                speed_mult: 0.94,
                sculpt: s,
            })
        }
        "slow" => Some(MoodPreset {
            controls_delta: [-0.45, 0.0, 0.0, 0.0],
            speed_mult: 0.84,
            sculpt: s,
        }),
        "brisk" => {
            s.energy_db = 0.8;
            Some(MoodPreset {
                controls_delta: [0.55, 0.10, 0.05, 0.15],
                speed_mult: 1.14,
                sculpt: s,
            })
        }
        "lively" | "excited" | "happy" => {
            s.pitch_st = 1.6;
            s.range_log = 0.32;
            s.energy_db = 1.8;
            s.tense = 0.25;
            Some(MoodPreset {
                controls_delta: [0.22, 0.35, 0.55, 0.25],
                speed_mult: 1.05,
                sculpt: s,
            })
        }
        "warm" | "tender" | "empathetic" => {
            s.pitch_st = -0.7;
            s.range_log = -0.08;
            s.energy_db = -1.4;
            s.breath = 0.50;
            s.tense = -0.35;
            Some(MoodPreset {
                controls_delta: [-0.20, -0.15, -0.10, -0.20],
                speed_mult: 0.95,
                sculpt: s,
            })
        }
        "sad" | "grieving" => {
            s.pitch_st = -1.8;
            s.range_log = -0.32;
            s.energy_db = -2.8;
            s.breath = 0.55;
            s.tremble = 0.35;
            s.tense = -0.35;
            Some(MoodPreset {
                controls_delta: [-0.35, -0.30, -0.35, -0.35],
                speed_mult: 0.88,
                sculpt: s,
            })
        }
        "fearful" | "anxious" | "tremble" => {
            s.pitch_st = 1.8;
            s.range_log = 0.05;
            s.energy_db = -1.0;
            s.breath = 0.55;
            s.tremble = 0.80;
            Some(MoodPreset {
                controls_delta: [0.20, 0.20, -0.05, -0.10],
                speed_mult: 1.06,
                sculpt: s,
            })
        }
        "firm" | "furious" | "angry" => {
            s.pitch_st = 0.9;
            s.range_log = 0.35;
            s.energy_db = 3.2;
            s.tense = 0.85;
            Some(MoodPreset {
                controls_delta: [0.15, 0.10, 0.40, 0.55],
                speed_mult: 1.03,
                sculpt: s,
            })
        }
        "whisper" | "whispering" => {
            s.whisper = true;
            s.pitch_st = -0.8;
            s.range_log = -0.35;
            s.energy_db = 0.0;
            Some(MoodPreset {
                controls_delta: [-0.25, -0.15, -0.30, -0.45],
                speed_mult: 0.93,
                sculpt: s,
            })
        }
        _ => None,
    }
}

/// Strip markdown formatting cleanly while keeping existing SVARANVA tags and `[word](/ipa/)`.
fn clean_markdown(input: &str) -> String {
    let mut out_lines = Vec::new();
    let mut in_fence = false;
    for raw in input.lines() {
        let trimmed = raw.trim();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        if trimmed.is_empty() {
            out_lines.push(String::new());
            continue;
        }
        let mut line = trimmed.to_owned();
        // Strip leading markdown heading / quote / bullet markers
        for prefix in ["###### ", "##### ", "#### ", "### ", "## ", "# ", "> ", "- ", "* ", "• "] {
            if let Some(rest) = line.strip_prefix(prefix) {
                line = rest.trim().to_owned();
                if !line.is_empty() && !line.ends_with(['.', '!', '?', ':', ';', '…']) {
                    line.push('.');
                }
                break;
            }
        }
        line = line.replace('`', "");
        while line.contains("!!") {
            line = line.replace("!!", "!");
        }
        while line.contains("??") {
            line = line.replace("??", "?");
        }
        while line.contains("....") {
            line = line.replace("....", "...");
        }
        out_lines.push(line);
    }
    out_lines.join("\n")
}

fn split_sentences(paragraph: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = paragraph.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        cur.push(c);
        let is_end = matches!(c, '.' | '!' | '?' | '…');
        if is_end && i + 1 < chars.len() && chars[i + 1].is_whitespace() {
            let trimmed = cur.trim();
            let abbrev = ["Mr.", "Mrs.", "Ms.", "Dr.", "Prof.", "St.", "Jr.", "Sr.", "vs.", "etc.", "a.m.", "p.m."]
                .iter()
                .any(|a| trimmed.ends_with(a));
            // Don't split inside "..."
            let ellipsis_mid = c == '.' && i + 1 < chars.len() && chars[i + 1] == '.';
            if !abbrev && !ellipsis_mid {
                out.push(trimmed.to_owned());
                cur.clear();
                while i + 1 < chars.len() && chars[i + 1].is_whitespace() {
                    i += 1;
                }
            }
        }
        i += 1;
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_owned());
    }
    out
}

fn has_digits_sequence(s: &str) -> bool {
    let mut run = 0;
    for c in s.chars() {
        if c.is_ascii_digit() {
            run += 1;
            if run >= 3 {
                return true;
            }
        } else if !matches!(c, '-' | ' ' | ':') {
            run = 0;
        }
    }
    false
}

/// Auto-enhance plain text into an editable tagged script (`[lively]`, `[calm]`, `[slow]`, `((word))`, `[pause:0.2]`).
pub fn enhance_text(input: &str) -> EnhanceResult {
    let cleaned = clean_markdown(input);
    let mut reasons = Vec::new();
    let mut unsupported = Vec::new();
    let mut out_parts: Vec<String> = Vec::new();
    let mut current_mood = "normal";
    let mut last_stressed = false;

    for (p_idx, para) in cleaned.split("\n\n").enumerate() {
        let flat = para.split_whitespace().collect::<Vec<_>>().join(" ");
        if flat.is_empty() {
            continue;
        }
        for (s_idx, mut sent) in split_sentences(&flat).into_iter().enumerate() {
            // Check if sentence already contains explicit tags or stress
            let lead = if p_idx > 0 && s_idx == 0 && !out_parts.is_empty() {
                "[pause:0.4] "
            } else {
                ""
            };
            if sent.contains('[') || sent.contains("((") {
                // Report unsupported vocal tags if present
                let low = sent.to_lowercase();
                for &u in UNSUPPORTED_SOUNDS {
                    if low.contains(&format!("[{u}]")) && !unsupported.iter().any(|x| x == u) {
                        unsupported.push(u.to_owned());
                    }
                }
                out_parts.push(format!("{lead}{sent}"));
                continue;
            }

            let low = sent.to_lowercase();
            let has_happy_emoji = sent.chars().any(|c| "😂🤣😀😃😄😁🎉🥳🎊🔥🚀😍".contains(c));
            let has_sad_emoji = sent.chars().any(|c| "😢😭💔🙏😞😔".contains(c));
            sent = sent.chars().filter(|&c| !('\u{1F000}'..='\u{1FAFF}').contains(&c)).collect();
            sent = sent.split_whitespace().collect::<Vec<_>>().join(" ");
            if sent.is_empty() {
                continue;
            }

            let is_grave = has_sad_emoji || GRAVE_WORDS.iter().any(|w| low.contains(w));
            let is_careful = has_digits_sequence(&sent) && CAREFUL_WORDS.iter().any(|w| low.contains(w));
            let is_glad = (has_happy_emoji || GLAD_WORDS.iter().any(|w| low.contains(w)) || sent.ends_with('!'))
                && !sent.contains('?');

            let mood = if is_grave {
                "calm"
            } else if is_careful {
                "slow"
            } else if is_glad {
                "lively"
            } else {
                "normal"
            };
            if mood != "normal" {
                reasons.push(format!("[{mood}] tone"));
            }

            // Mark *emphasized* / **bold** / ALL-CAPS shout words / strong words
            let mut stressed_here = false;
            let tokens: Vec<String> = sent.split_whitespace().map(|s| s.to_owned()).collect();
            let mut rebuilt = Vec::with_capacity(tokens.len());
            for (ti, tok) in tokens.iter().enumerate() {
                let (pre, core, post) = split_punct(tok);
                if (tok.starts_with('*') && tok.ends_with('*') && tok.len() > 2)
                    || (tok.starts_with('_') && tok.ends_with('_') && tok.len() > 2)
                {
                    let inner = tok.trim_matches(|c| c == '*' || c == '_');
                    rebuilt.push(format!("((({inner})))"));
                    reasons.push(format!("strong stress: {inner}"));
                    stressed_here = true;
                } else if core.len() >= 2
                    && core.chars().all(|c| !c.is_alphabetic() || c.is_uppercase())
                    && SHOUTED_WORDS.contains(&core.to_lowercase().as_str())
                {
                    let fixed = if ti == 0 {
                        let mut chs = core.to_lowercase().chars().collect::<Vec<_>>();
                        if let Some(first) = chs.first_mut() {
                            *first = first.to_ascii_uppercase();
                        }
                        chs.into_iter().collect()
                    } else {
                        core.to_lowercase()
                    };
                    rebuilt.push(format!("{pre}((({fixed}))){post}"));
                    reasons.push(format!("strong stress: {fixed}"));
                    stressed_here = true;
                } else if !stressed_here
                    && !last_stressed
                    && mood != "calm"
                    && !sent.ends_with('?')
                    && STRONG_WORDS.contains(&core.to_lowercase().as_str())
                {
                    rebuilt.push(format!("{pre}(({core})){post}"));
                    reasons.push(format!("stress: {core}"));
                    stressed_here = true;
                } else {
                    rebuilt.push(tok.clone());
                }
            }
            sent = rebuilt.join(" ");
            last_stressed = stressed_here;

            // Pause after ellipses
            if sent.contains("... ") {
                sent = sent.replace("... ", "... [pause:0.25] ");
                reasons.push("[pause:0.25] at ellipsis".into());
            }

            let mut turn_lead = lead.to_owned();
            if turn_lead.is_empty()
                && !out_parts.is_empty()
                && TURN_PREFIXES.iter().any(|p| sent.starts_with(p))
            {
                turn_lead = "[pause:0.15] ".into();
                reasons.push("short pause at turn".into());
            }

            let mood_prefix = if mood != current_mood {
                format!("[{mood}] ")
            } else {
                String::new()
            };
            out_parts.push(format!("{turn_lead}{mood_prefix}{sent}"));
            current_mood = mood;
        }
    }

    EnhanceResult {
        marked: out_parts.join(" "),
        reasons,
        unsupported,
    }
}

fn split_punct(tok: &str) -> (&str, &str, &str) {
    let start = tok
        .find(|c: char| c.is_alphanumeric())
        .unwrap_or(tok.len());
    let end = tok
        .rfind(|c: char| c.is_alphanumeric())
        .map(|i| i + tok[i..].chars().next().map_or(1, char::len_utf8))
        .unwrap_or(start);
    if start >= end {
        ("", tok, "")
    } else {
        (&tok[..start], &tok[start..end], &tok[end..])
    }
}

/// Parse inline tags (`[calm]`, `[lively]`, `[whisper]`, `[slow]`, `[pause:0.4]`, `((stress))`, `(((stress)))`)
/// while preserving `[word](/ipa/)` pronunciation overrides untouched.
pub fn parse_tagged(input: &str) -> ParsedScript {
    let mut segments: Vec<DirectedSegment> = Vec::new();
    let mut unsupported_tags: Vec<String> = Vec::new();
    let mut cur_tag = "normal".to_owned();
    let mut cur_preset = mood_preset("normal").unwrap();
    let mut buf = String::new();

    let flush = |segments: &mut Vec<DirectedSegment>,
                 buf: &mut String,
                 cur_tag: &str,
                 cur_preset: &MoodPreset,
                 pause_after: f32| {
        let trimmed = buf.trim();
        if trimmed.is_empty() {
            if pause_after > 0.0 {
                if let Some(last) = segments.last_mut() {
                    last.pause_after_s += pause_after;
                }
            }
            buf.clear();
            return;
        }
        let (clean_text, stressed_words) = extract_stress(trimmed);
        segments.push(DirectedSegment {
            text: clean_text,
            stressed_words,
            style_tag: cur_tag.to_owned(),
            controls_delta: cur_preset.controls_delta,
            speed_mult: cur_preset.speed_mult,
            sculpt: cur_preset.sculpt.clone(),
            pause_after_s: pause_after,
        });
        buf.clear();
    };

    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'[' {
            if let Some(rel_close) = input[i + 1..].find(']') {
                let close = i + 1 + rel_close;
                // Keep [word](/ipa/) verbatim for the phoneme reader!
                if input[close + 1..].starts_with("(/") {
                    if let Some(rel_end) = input[close + 3..].find(')') {
                        let end = close + 3 + rel_end + 1;
                        buf.push_str(&input[i..end]);
                        i = end;
                        continue;
                    }
                }
                let raw_tag = input[i + 1..close].trim().to_lowercase();
                if raw_tag == "pause" {
                    flush(&mut segments, &mut buf, &cur_tag, &cur_preset, 0.35);
                    i = close + 1;
                    continue;
                }
                if let Some(secs_str) = raw_tag.strip_prefix("pause:") {
                    if let Ok(secs) = secs_str.trim().parse::<f32>() {
                        flush(&mut segments, &mut buf, &cur_tag, &cur_preset, secs.clamp(0.05, 4.0));
                        i = close + 1;
                        continue;
                    }
                }
                if let Some(preset) = mood_preset(&raw_tag) {
                    flush(&mut segments, &mut buf, &cur_tag, &cur_preset, 0.06);
                    cur_tag = raw_tag;
                    cur_preset = preset;
                    i = close + 1;
                    continue;
                }
                if UNSUPPORTED_SOUNDS.contains(&raw_tag.as_str()) {
                    if !unsupported_tags.contains(&raw_tag) {
                        unsupported_tags.push(raw_tag);
                    }
                    flush(&mut segments, &mut buf, &cur_tag, &cur_preset, 0.25);
                    i = close + 1;
                    continue;
                }
            }
        }
        let ch = input[i..].chars().next().unwrap();
        buf.push(ch);
        i += ch.len_utf8();
    }
    flush(&mut segments, &mut buf, &cur_tag, &cur_preset, 0.0);

    ParsedScript {
        segments,
        unsupported_tags,
    }
}

/// Strip `((word))` / `(((word)))` markers and record which word indices carry stress level 2 or 3.
fn extract_stress(text: &str) -> (String, Vec<(usize, u8)>) {
    let mut words_out = Vec::new();
    let mut stressed = Vec::new();
    for raw in text.split_whitespace() {
        let idx = words_out.len();
        if let Some(inner) = strip_wrapped(raw, "(((", ")))") {
            words_out.push(inner);
            stressed.push((idx, 3));
        } else if let Some(inner) = strip_wrapped(raw, "((", "))") {
            words_out.push(inner);
            stressed.push((idx, 2));
        } else {
            words_out.push(raw.to_owned());
        }
    }
    (words_out.join(" "), stressed)
}

fn strip_wrapped(tok: &str, open: &str, close: &str) -> Option<String> {
    let a = tok.find(open)?;
    let b = tok.rfind(close)?;
    if b <= a + open.len() {
        return None;
    }
    let mut out = String::with_capacity(tok.len());
    out.push_str(&tok[..a]);
    out.push_str(&tok[a + open.len()..b]);
    out.push_str(&tok[b + close.len()..]);
    Some(out)
}
