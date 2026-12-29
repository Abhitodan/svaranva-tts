//! English text to phonemes with everything that an exported folder has for it: the dictionary and its rules, and for words that
//! are in no dictionary a small network, see src/svaranva/guess.py. Its guesses are always named.

use std::collections::HashMap;
use std::io::Read;

use anyhow::{Context, Result};
use ort::{environment::Environment, session::Session, value::Tensor};
use serde_json::Value;

use crate::{folder::Folder, numbers::speakable, text::English, voice::open};

/// Written by src/svaranva/rust.py.
const DICTIONARY: &str = "english.tsv.gz";
/// Written by src/svaranva/more_words.py: names and other words that the dictionary lacks.
const MORE: &str = "more_words.tsv.gz";
/// The first letter of the network's alphabet stands in front of names.
const NAME: i64 = 1;

pub struct Reader {
    /// How to read 09/10 when the text itself does not show it.
    pub day_first: bool,
    english: English,
    more: HashMap<String, String>,
    guess: Option<Guess>,
}

pub struct Reading {
    pub phonemes: String,
    /// Words that are in no dictionary, so that their pronunciation is a guess.
    pub guessed: Vec<String>,
}

impl Reader {
    pub fn load(folder: &Folder, engine: &Environment) -> Result<Self> {
        let english = folder.read(DICTIONARY)?;
        let more = if folder.has(MORE) { Some(folder.read(MORE)?) } else { None };
        let (guess_onnx, guess_json) = if folder.has("guess.onnx") {
            (Some(folder.read("guess.onnx")?), Some(folder.read("guess.json")?))
        } else {
            (None, None)
        };
        Self::load_from_memory(&english, more.as_deref(), guess_onnx.as_deref(), guess_json.as_deref(), engine)
    }

    /// Load the English reader, extra names dictionary, and neural word guesser directly from memory.
    pub fn load_from_memory(
        english_gz: &[u8],
        more_gz: Option<&[u8]>,
        guess_onnx: Option<&[u8]>,
        guess_json: Option<&[u8]>,
        engine: &Environment,
    ) -> Result<Self> {
        // The first number would have to wait until all patterns are prepared. That happens now, while the voice is loaded.
        std::thread::spawn(|| speakable("At 5.", true));
        let guess = match (guess_onnx, guess_json) {
            (Some(onnx), Some(json)) => Some(Guess::load_from_memory(onnx, json, engine)?),
            _ => None,
        };
        let mut lines = String::new();
        if let Some(bytes) = more_gz {
            flate2::read::GzDecoder::new(bytes).read_to_string(&mut lines)?;
        }
        let more = lines.lines().filter_map(|line| line.split_once('\t')).map(|(word, said)| (word.to_owned(), said.to_owned())).collect();
        Ok(Self { day_first: true, english: English::new(english_gz)?, more, guess })
    }

    /// Guess IPA phonemes for a single unknown word (for interactive pronunciation editing).
    pub fn guess_word(&mut self, word: &str) -> Result<Option<String>> {
        match self.guess.as_mut() {
            Some(g) => g.word(word),
            None => Ok(None),
        }
    }

    /// Fails if a word can neither be read nor guessed.
    pub fn read(&mut self, text: &str) -> Result<Reading> {
        let (mut guessed, mut broken) = (Vec::new(), None);
        let phonemes = self.english.read(&speakable(text, self.day_first), &mut |word| {
            if let Some(said) = self.more.get(&word.to_lowercase().replace('’', "'")) {
                return Some(said.clone());
            }
            if let Some(both) = two_words(word) {
                let said: Option<String> = both.iter().map(|w| match self.more.get(&w.to_lowercase()) {
                    Some(said) => Some(said.clone()),
                    None => self.english.read(w, &mut |w| self.guess.as_mut()?.word(w).ok()?).ok(),
                }).collect();
                return said;
            }
            let said = self.guess.as_mut()?.word(word).unwrap_or_else(|problem| {
                broken = Some(problem);
                None
            });
            if said.is_some() {
                guessed.push(word.to_owned());
            }
            said
        });
        guessed.reverse(); // a text is read from its end
        match broken {
            Some(problem) => Err(problem),
            None => Ok(Reading { phonemes: phonemes?, guessed }),
        }
    }
}

/// TogiNet, but not McDonald: the parts have three letters or more, the same as TWO_WORDS in speak.py.
fn two_words(word: &str) -> Option<Vec<String>> {
    let mut parts: Vec<String> = Vec::new();
    for c in word.chars() {
        if c.is_ascii_uppercase() {
            parts.push(c.into());
        } else if c.is_ascii_lowercase() {
            parts.last_mut()?.push(c);
        } else {
            return None;
        }
    }
    (parts.len() > 1 && parts.iter().all(|p| p.len() > 2)).then_some(parts)
}

/// Does the user of this computer write the day before the month? That is a setting of Windows.
#[cfg(windows)]
pub fn day_first() -> bool {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocaleInfoEx(name: *const u16, kind: u32, text: *mut u16, size: i32) -> i32;
    }
    const SHORT_DATE: u32 = 0x1F;
    let mut text = [0u16; 80];
    // SAFETY: no name stands for the user's own region, and Windows writes no more than the size it is given.
    let length = unsafe { GetLocaleInfoEx(std::ptr::null(), SHORT_DATE, text.as_mut_ptr(), text.len() as i32) };
    let form = String::from_utf16_lossy(&text[..usize::try_from(length).unwrap_or(0)]);
    match (form.find('d'), form.find('M')) {
        (Some(day), Some(month)) => day < month,
        _ => true,
    }
}

#[cfg(not(windows))]
pub fn day_first() -> bool {
    true
}

struct Guess {
    network: Session,
    letters: HashMap<char, i64>,
    sounds: Vec<char>,
    /// Letters with accents, and what is left without them.
    plain: HashMap<char, String>,
}

impl Guess {
    fn load_from_memory(onnx: &[u8], json: &[u8], engine: &Environment) -> Result<Self> {
        let table: Value = serde_json::from_slice(json)?;
        let text = |key: &str| table[key].as_str().with_context(|| format!("guess.json has no {key}"));
        Ok(Self {
            network: open(engine, onnx, 1)?,
            letters: text("letters")?.chars().zip(NAME..).skip(1).collect(),
            sounds: text("sounds")?.chars().collect(),
            plain: table["plain"].as_object().context("guess.json has no plain")?.iter().filter_map(|(letter, plain)| Some((letter.chars().next()?, plain.as_str()?.to_owned()))).collect(),
        })
    }

    /// None if the word has letters of another script.
    fn word(&mut self, word: &str) -> Result<Option<String>> {
        let mut ids = Vec::new();
        for letter in word.to_lowercase().chars() {
            for plain in self.plain.get(&letter).map_or_else(|| letter.to_string(), String::clone).chars() {
                match self.letters.get(&plain) {
                    Some(&id) => ids.push(id),
                    None if plain.is_alphabetic() => return Ok(None),
                    None => {}
                }
            }
        }
        if ids.is_empty() {
            return Ok(None);
        }
        if word.starts_with(char::is_uppercase) {
            ids.insert(0, NAME);
        }
        let written = self.network.run(ort::inputs!["letters" => Tensor::from_array(([1, ids.len()], ids))?])?;
        let (mut said, mut before) = (String::new(), 0);
        for &place in written["places"].try_extract_tensor::<i64>()?.1 {
            if place != 0 && place != before {
                said.push(self.sounds[place as usize - 1]);
            }
            before = place;
        }
        Ok(Some(said).filter(|said| !said.is_empty()))
    }
}
