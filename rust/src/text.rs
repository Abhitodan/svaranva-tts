//! English text to phonemes: the dictionary and the rules of misaki (hexgrad, Apache-2.0), in American English.
//!
//! misaki asks a part-of-speech tagger how a word is used. Here the word before it has to answer that, which only matters
//! for words like "record".

use std::io::Read;

use anyhow::{bail, Context, Result};
use flate2::read::GzDecoder;

/// How to say a word that is in no dictionary, or None if that cannot be guessed either.
pub type Guess<'a> = &'a mut dyn FnMut(&str) -> Option<String>;

const VOWELS: &str = "AIOQWYaiuæɑɒɔəɛɜɪʊʌᵻ";
const CONSONANTS: &str = "bdfhjklmnpstvwzðŋɡɹɾʃʒʤʧθ";
/// In capitals these are letters, although the dictionary also has a word for them.
const LETTERS: &str = " AA COO ER ETA GI ID ";
const PAUSES: &str = ";:,.!?—…";
const SILENT: &str = "',-._/:";
const TITLES: &str = " Mr. Mrs. Ms. Dr. St. Jr. Sr. Prof. Gen. Rep. Sen. Gov. Lt. Col. Capt. Sgt. Mt. Ft. Rev. vs. Jan. Feb. Aug. Sept. Oct. Nov. Dec. Inc. Ltd. Co. Corp. Bros. ";
const CLIPPED: &str = " 't 'm 'll 's 're 've 'd 'em 'til 'tis 'twas ";
const BEFORE_A_VERB: &str = " to will would can could should may might must shall do does did not don't doesn't didn't can't couldn't won't wouldn't let's please ";
const SUBJECTS: [&str; 2] = [" i you we they ", " he she it who which that there "];
const BEFORE_A_NOUN: &str = " the a an this that these those my your his its our their of in on for with from at no some any each every another first second last new ";
const BEFORE_A_PARTICIPLE: &str = " have has had having was were been be is are being i've you've we've they've ";
const BEFORE_THAT_ONE: &str = " of in on for with from at by to after before than like about do did does ";
const SENTENCE_STARTS: &str = " the a an this that these those it he she they we you i his her its their our my in on at for from with as by of to but and or so if when while although though however after before since then there most some many no not ";
const NUMBERED: &str = " war part act chapter volume phase type title class elizabeth charles james george henry ";
const LARGE: [(u64, &str); 5] = [(1_000_000_000_000, "trillion"), (1_000_000_000, "billion"), (1_000_000, "million"), (1000, "thousand"), (100, "hundred")];
const SMALL: [&str; 20] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen",
                           "seventeen", "eighteen", "nineteen"];
const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];

/// One word per line, sorted: the word, a tab, its phonemes. `~` marks the less reliable half of the dictionary. A word
/// with several pronunciations has the form `DEFAULT=…|VERB=…`.
pub struct English {
    text: String,
    lines: Vec<usize>,
}

/// What follows a word decides how "the", "to" and "a" sound.
#[derive(Clone, Copy, PartialEq)]
enum Next {
    Pause,
    Vowel,
    Consonant,
}

struct Token {
    text: String,
    /// Known already: punctuation, or a pronunciation that was given.
    phonemes: Option<String>,
    money: Option<char>,
    space: bool,
}

impl English {
    /// The dictionary, compressed with gzip.
    pub fn new(file: &[u8]) -> Result<Self> {
        let mut text = String::new();
        GzDecoder::new(file).read_to_string(&mut text).context("cannot unpack the dictionary")?;
        let lines = [0].into_iter().chain(text.match_indices('\n').map(|(i, _)| i + 1)).filter(|&i| i < text.len()).collect();
        Ok(Self { text, lines })
    }

    pub fn read(&self, text: &str, guess: Guess) -> Result<String> {
        let mut tokens = self.tokens(text);
        let (mut next, mut unknown) = (Next::Pause, Vec::new());
        for i in (0..tokens.len()).rev() {
            if tokens[i].phonemes.is_none() {
                let before = tokens[..i].last().filter(|t| t.space).map_or("", |t| t.text.as_str());
                let after = tokens.get(i + 1).map_or("", |t| t.text.as_str());
                // "$5 million": the unit follows the last part of the number.
                let part_of_money = i > 0 && tokens[i - 1].money.is_some() && LARGE.iter().any(|l| l.1 == tokens[i].text);
                let money = tokens[i].money.filter(|_| !LARGE.iter().any(|l| l.1 == after));
                let mut phonemes = self.word(&tokens[i].text, before, after, money, next, guess);
                if part_of_money {
                    phonemes = phonemes.zip(self.plural(units(tokens[i - 1].money.unwrap_or('$')).0)).map(|(p, unit)| format!("{p} {unit}"));
                }
                tokens[i].phonemes = phonemes;
            }
            match &tokens[i].phonemes {
                Some(p) => next = first_sound(p).unwrap_or(next),
                None => unknown.push(tokens[i].text.clone()),
            }
        }
        if !unknown.is_empty() {
            unknown.reverse();
            bail!("not in the dictionary: {}. Add the pronunciation like this: [Svaranva](/svɑɹˈɑnvə/)", unknown.join(", "));
        }
        let said: String = tokens.iter().map(|t| format!("{}{}", t.phonemes.as_deref().unwrap_or(""), if t.space { " " } else { "" })).collect();
        Ok(said.trim().replace('ɾ', "T").replace('ʔ', "t"))
    }

    // --- words and marks -------------------------------------------------------------------------------------------------

    fn tokens(&self, text: &str) -> Vec<Token> {
        let c: Vec<char> = text.chars().map(|c| if "‘’".contains(c) { '\'' } else { c }).collect();
        let (mut found, mut i): (Vec<Token>, usize) = (Vec::new(), 0);
        let blank = |i: usize| c.get(i).is_none_or(|c| c.is_whitespace());
        while i < c.len() {
            if blank(i) {
                if let Some(last) = found.last_mut() {
                    last.space = true;
                }
                i += 1;
            } else if let Some((word, phonemes, length)) = link(&c[i..]) {
                found.push(Token { text: word, phonemes: Some(phonemes), money: None, space: false });
                i += length;
            } else if let Some(mark) = self.mark(&c, i, i) {
                found.push(Token { text: String::new(), phonemes: Some(mark), money: None, space: false });
                i += 1;
            } else {
                let amount = (i + 1..c.len()).find(|&n| c[n] != ' ').filter(|&n| "$£€".contains(c[i]) && c[n].is_ascii_digit());
                let money = amount.map(|_| c[i]);
                i = amount.unwrap_or(i);
                let start = i;
                while !blank(i) && (i == start || self.mark(&c, start, i).is_none()) && (i == start || link(&c[i..]).is_none()) {
                    i += 1;
                }
                found.push(Token { text: c[start..i].iter().collect(), phonemes: None, money, space: false });
            }
        }
        found
    }

    /// The sound of a mark, or None if the character belongs to the word that began at `start`.
    fn mark(&self, c: &[char], start: usize, i: usize) -> Option<String> {
        let blank = |i: usize| c.get(i).is_none_or(|c| c.is_whitespace());
        let digit = |i: usize| c.get(i).is_some_and(char::is_ascii_digit);
        let opens = i == 0 || c[i - 1].is_whitespace() || "([{\"“—".contains(c[i - 1]);
        let own = |mark: &str| Some(mark.to_owned());
        match c[i] {
            ';' | '!' | '?' | '—' | '…' | '“' | '”' => own(&c[i].to_string()),
            '–' => own("—"),
            '"' => {
                // The number of marks before it tells which one it is in ` " this " , `.
                let second = !c.get(i + 1).is_some_and(|c| c.is_alphanumeric()) && c[..i].iter().filter(|c| **c == '"').count() % 2 == 1;
                own(if opens && !second { "“" } else { "”" })
            }
            '(' | '[' | '{' => own("("),
            ')' | ']' | '}' => own(")"),
            ',' | ':' if !(i > start && digit(i - 1) && digit(i + 1)) => own(&c[i].to_string()),
            '-' if i > 0 && c[i - 1] == '-' => own(""),
            '-' if opens && blank(i + 1) || c.get(i + 1) == Some(&'-') => own("—"),
            '\'' if opens || !c.get(i + 1).is_some_and(|c| c.is_alphanumeric()) => {
                let word: String = c[i..].iter().take_while(|c| c.is_alphabetic() || **c == '\'').collect();
                if CLIPPED.contains(&format!(" {word} ")) { None } else { own("") }
            }
            '.' if !c[i + 1..].iter().take_while(|c| !c.is_whitespace()).any(|c| c.is_alphanumeric()) => {
                let word: String = c[start..=i].iter().collect();
                let short = TITLES.contains(&format!(" {word} ")) && self.find(&word, true).is_some() || initials(&word) || first_name(&word, &c[i + 1..]);
                if short && i > start { None } else { own(".") }
            }
            _ => None,
        }
    }

    // --- one word --------------------------------------------------------------------------------------------------------

    /// A word that is not in the dictionary as a whole is read in parts, the longest known end first.
    fn word(&self, word: &str, before: &str, after: &str, money: Option<char>, mut next: Next, guess: Guess) -> Option<String> {
        let parts = split(word);
        let mut said: Vec<Option<String>> = vec![None; parts.len()];
        let (mut left, mut right) = (0, parts.len());
        while left < right {
            if let Some(p) = self.known_word(&parts[left..right].concat(), left == 0, before, after, money, next) {
                next = first_sound(&p).unwrap_or(next);
                said[left..right].fill(Some(String::new()));
                said[left] = Some(p);
                (right, left) = (left, 0);
            } else if left + 1 < right {
                left += 1;
            } else {
                right -= 1;
                left = 0;
                if parts[right].chars().all(|c| SILENT.contains(c)) {
                    said[right] = Some(String::new());
                } else if parts[right].starts_with(char::is_alphabetic) {
                    let owner = parts[right].strip_suffix("'s");
                    said[right] = guess(owner.unwrap_or(&parts[right])).map(|p| if owner.is_some() { add_s(&p) } else { p });
                    next = said[right].as_deref().and_then(first_sound).unwrap_or(next);
                }
            }
        }
        let mut said = said.into_iter().collect::<Option<Vec<String>>>()?;
        let mut kinds: Vec<u8> = word.chars().filter(|&c| !SILENT.contains(c)).map(|c| if c.is_alphabetic() { 0 } else if c.is_ascii_digit() { 1 } else { 2 }).collect();
        kinds.sort_unstable();
        kinds.dedup();
        if kinds.len() > 1 || word.contains(['/', ':']) {
            return Some(said.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" "));
        }
        // A word made of words has one main stress.
        let weight = |p: &str| p.chars().map(|c| if "AIOQWYʤʧ".contains(c) { 2 } else { 1 }).sum::<usize>();
        let mut voiced: Vec<(bool, usize, usize)> = said.iter().enumerate().filter(|(_, p)| !p.is_empty()).map(|(i, p)| (p.contains('ˈ'), weight(p), i)).collect();
        let weaker: Vec<usize> = if voiced.len() == 2 && parts[voiced[0].2].chars().count() == 1 {
            vec![voiced[1].2]
        } else if voiced.len() < 2 || voiced.iter().filter(|v| v.0).count() <= voiced.len().div_ceil(2) {
            vec![]
        } else {
            voiced.sort_unstable();
            voiced[..voiced.len() / 2].iter().map(|v| v.2).collect()
        };
        for i in weaker {
            said[i] = stress(&said[i], Some(-0.5));
        }
        Some(said.concat())
    }

    fn known_word(&self, word: &str, head: bool, before: &str, after: &str, money: Option<char>, next: Next) -> Option<String> {
        let force = if word == word.to_lowercase() { None } else { Some(if word == word.to_uppercase() { 2.0 } else { 0.5 }) };
        self.special(word, before, after, next).or_else(|| self.regular(word, force, before, next)).or_else(|| self.number(word, head, money))
    }

    fn special(&self, word: &str, before: &str, after: &str, next: Next) -> Option<String> {
        let name = before.starts_with(char::is_uppercase);                         // "Vitamin A"
        Some(match word {
            "%" | "&" | "+" | "@" => return self.lookup(["percent", "and", "plus", "at"]["%&+@".find(word)?], None, before, next),
            "a" => "ɐ".to_owned(),
            "A" if !name && next != Next::Pause => "ɐ".to_owned(),
            "am" if next != Next::Pause => "ɐm".to_owned(),
            "an" | "An" | "AN" => "ɐn".to_owned(),
            "I" if !follows(before, NUMBERED) => "ˌI".to_owned(),
            "to" | "To" | "TO" if next != Next::Pause => if next == Next::Vowel { "tʊ" } else { "tə" }.to_owned(),
            "in" | "In" | "IN" => if next == Next::Pause { "ˈɪn" } else { "ɪn" }.to_owned(),
            "the" | "The" | "THE" => if next == Next::Vowel { "ði" } else { "ðə" }.to_owned(),
            "vs" | "vs." => return self.lookup("versus", None, before, next),
            "used" | "Used" | "USED" => if after == "to" && SUBJECTS.iter().any(|s| follows(before, s)) { "jˈust" } else { "jˈuzd" }.to_owned(),
            "That" => "ðˈæt".to_owned(),
            "that" if follows(before, BEFORE_THAT_ONE) => "ðˈæt".to_owned(),
            "US" | "IT" => return self.spell(word),
            "WHO" if before == "the" => return self.spell(word),
            _ if initials(word) => return self.spell(word),
            _ => return None,
        })
    }

    fn regular(&self, word: &str, force: Option<f32>, before: &str, next: Next) -> Option<String> {
        let (lower, upper) = (word.to_lowercase(), word == word.to_uppercase());
        let mut tail = word.chars();
        tail.next();
        let plain = word.chars().count() > 1 && word != lower && word.chars().all(|c| c.is_alphabetic() || c == '\'') && self.find(word, true).or_else(|| self.find(word, false)).is_none()
            && (upper && word.chars().count() > 7 || tail.as_str() == tail.as_str().to_lowercase());
        let word = if plain && (self.known(&lower) || self.ending(&lower, force, before, next).is_some()) { lower.as_str() } else { word };
        if self.known(word) {
            return self.lookup(word, force, before, next);
        }
        if let Some(owner) = word.strip_suffix("s'").map(|w| format!("{w}'s")).filter(|w| self.known(w)) {
            return self.lookup(&owner, force, before, next);
        }
        if let Some(short) = word.strip_suffix('\'').filter(|w| self.known(w)) {
            return self.lookup(short, force, before, next);
        }
        self.ending(word, force, before, next)
    }

    /// Words that are not in the dictionary, but would be without -s, -ed or -ing.
    fn ending(&self, word: &str, force: Option<f32>, before: &str, next: Next) -> Option<String> {
        let length = word.chars().count();
        let known = |stem: Option<String>| stem.filter(|s| self.known(s));
        let cut = |end: &str| word.strip_suffix(end).map(str::to_owned);
        let mut stem = None;
        if length > 2 && word.ends_with('s') {
            stem = known(cut("s").filter(|s| !s.ends_with('s'))).or_else(|| known(cut("'s"))).or_else(|| known(cut("es").filter(|s| length > 4 && !s.ends_with('i'))))
                .or_else(|| known(cut("ies").filter(|_| length > 4).map(|s| s + "y")));
            if let Some(stem) = &stem {
                return self.lookup(stem, force, before, next).map(|p| add_s(&p));
            }
        }
        if length > 3 && word.ends_with('d') {
            stem = known(cut("d").filter(|s| !s.ends_with('d'))).or_else(|| known(cut("ed").filter(|s| length > 4 && !s.ends_with('e'))));
            if let Some(stem) = &stem {
                return self.lookup(stem, force, before, next).map(|p| add_ed(&p));
            }
        }
        if let Some(root) = cut("ing").filter(|_| length > 4) {
            let end: Vec<char> = root.chars().rev().take(2).collect();
            let doubled = length > 5 && end.len() == 2 && (end[0] == end[1] && "bcdgklmnprstvxz".contains(end[0]) || end[0] == 'k' && end[1] == 'c');
            stem = known(Some(root.clone()).filter(|_| length > 5)).or_else(|| known(Some(format!("{root}e")))).or_else(|| known(Some(root[..root.len() - 1].to_owned()).filter(|_| doubled)));
        }
        self.lookup(&stem?, force.or(Some(0.5)), before, next).map(|p| add_ing(&p))
    }

    // --- the dictionary --------------------------------------------------------------------------------------------------

    fn line(&self, word: &str) -> Option<&str> {
        let entry = |i: usize| self.text[self.lines[i]..].lines().next().and_then(|l| l.split_once('\t')).unwrap_or_default();
        let (mut low, mut high) = (0, self.lines.len());
        while low < high {
            let middle = (low + high) / 2;
            let (key, value) = entry(middle);
            match key.cmp(word) {
                std::cmp::Ordering::Equal => return Some(value),
                std::cmp::Ordering::Less => low = middle + 1,
                std::cmp::Ordering::Greater => high = middle,
            }
        }
        None
    }

    /// "word" also stands for "Word", and the other way round.
    fn find(&self, word: &str, reliable: bool) -> Option<&str> {
        let mut letters = word.chars();
        let first = letters.next()?;
        let rest = letters.as_str();
        let twin = if rest.is_empty() || rest != rest.to_lowercase() { None }
            else if first.is_lowercase() { Some(first.to_uppercase().chain(rest.chars()).collect::<String>()) }
            else { Some(word.to_lowercase()) };
        [Some(word.to_owned()), twin].into_iter().flatten().find_map(|w| self.line(&w).and_then(|v| if reliable { Some(v).filter(|v| !v.starts_with('~')) } else { v.strip_prefix('~') }))
    }

    fn known(&self, word: &str) -> bool {
        let letters = word.chars().all(|c| c.is_ascii_alphabetic());
        self.find(word, true).is_some() || self.find(word, false).is_some() || letters && !word.is_empty() && word[1..] == word[1..].to_uppercase()
    }

    fn lookup(&self, word: &str, force: Option<f32>, before: &str, next: Next) -> Option<String> {
        let capitals = word == word.to_uppercase() && self.find(word, true).is_none();
        let word = if capitals { word.to_lowercase() } else { word.to_owned() };
        let found = self.find(&word, true).or_else(|| if capitals { None } else { self.find(&word, false) });
        found.filter(|_| !LETTERS.contains(&format!(" {word} "))).and_then(|v| variant(v, before, next)).map(|p| stress(p, force)).or_else(|| self.spell(&word))
    }

    /// Letter by letter, with the stress on the last one.
    fn spell(&self, word: &str) -> Option<String> {
        let letters: Vec<&str> = word.chars().filter(|c| c.is_alphabetic()).map(|c| self.line(&c.to_uppercase().to_string())).collect::<Option<_>>()?;
        let said = stress(&letters.concat(), Some(0.0));
        Some(match said.rfind('ˌ') {
            Some(i) => format!("{}ˈ{}", &said[..i], &said[i + 'ˌ'.len_utf8()..]),
            None => said,
        })
    }

    fn plural(&self, unit: &str) -> Option<String> {
        self.lookup(unit, None, "", Next::Consonant).map(|p| if unit == "pence" { p } else { add_s(&p) })
    }

    // --- numbers ---------------------------------------------------------------------------------------------------------

    fn number(&self, word: &str, head: bool, money: Option<char>) -> Option<String> {
        let digits = word.trim_end_matches(|c: char| c.is_ascii_lowercase() || c == '\'');
        let suffix = &word[digits.len()..];
        let (minus, digits) = digits.strip_prefix('-').map_or((false, digits), |d| (head, d));
        if !["", "ing", "'d", "ed", "'s", "st", "nd", "rd", "th", "s"].contains(&suffix) || !digits.contains(|c: char| c.is_ascii_digit()) || !digits.chars().all(|c| c.is_ascii_digit() || ",.".contains(c)) {
            return None;
        }
        let (whole, plain) = (!digits.contains([',', '.']), digits.replace(',', ""));
        let ordinal = ["st", "nd", "rd", "th"].contains(&suffix);
        let count = |n: &str| n.parse::<u64>().ok().map(cardinal);
        let singly = |n: &str| n.chars().filter_map(|c| c.to_digit(10)).map(|d| SMALL[d as usize]).collect::<Vec<_>>();
        let mut said = if minus { vec!["minus"] } else { vec![] };
        let mut last = None;
        if ordinal && plain.parse::<u64>().is_ok() {
            said.extend(count(&plain)?);
            last = said.pop().map(nth);
        } else if !minus && whole && plain.len() == 4 && money.is_none() {
            said.extend(year(plain.parse().ok()?));
        } else if !head && !plain.contains('.') {
            match plain.as_bytes() {
                [b'0', ..] => said.extend(singly(&plain)),
                [_, _, _, _, ..] => said.extend(singly(&plain)),
                [_, b'0', b'1'..=b'9'] => said.extend([singly(&plain[..1])[0], "O", singly(&plain[2..])[0]]),
                [_, b'1'..=b'9', _] => said.extend(count(&plain[..1])?.into_iter().chain(count(&plain[1..])?)),
                _ => said.extend(count(&plain)?),
            }
        } else if !head || plain.matches('.').count() > 1 {
            for part in plain.split('.').filter(|p| !p.is_empty()) {
                let one_by_one = part.starts_with('0') || part.len() != 2 && part[1..].contains(|c| c != '0');
                said.extend(if one_by_one { singly(part) } else { count(part)? });
            }
        } else if let Some(units) = money.map(units).filter(|_| plain.split_once('.').is_none_or(|(_, cents)| cents.len() < 3)) {
            let (large, small) = plain.split_once('.').unwrap_or((&plain, ""));
            let (large, small) = (large.parse::<u64>().unwrap_or(0), small.parse::<u64>().unwrap_or(0));
            let parts: Vec<(u64, &str)> = [(large, units.0), (small, units.1)].into_iter().enumerate().filter(|&(i, (n, _))| n > 0 || i == 0 && small == 0).map(|(_, p)| p).collect();
            let mut all = Vec::new();
            for (n, unit) in parts {
                let amount = self.say(&cardinal(n))?;
                let unit = if n == 1 { self.lookup(unit, None, "", Next::Consonant)? } else { self.plural(unit)? };
                all.push(format!("{amount} {unit}"));
            }
            return Some(all.join(&format!(" {} ", self.say(&["and"])?)));
        } else if let Some((large, small)) = plain.split_once('.') {
            if !large.is_empty() {
                said.extend(count(large)?);
            }
            let trimmed = small.trim_end_matches('0');
            said.push("point");
            said.extend(singly(if trimmed.is_empty() { "0" } else { trimmed }));
        } else {
            said.extend(count(&plain)?);
        }
        let mut result = self.say(&said).unwrap_or_default();
        if let Some(last) = last {
            result = format!("{result} {}", self.lookup(&last, None, "", Next::Consonant)?).trim().to_owned();
        }
        Some(match suffix {
            "s" | "'s" => add_s(&result),
            "ed" | "'d" => add_ed(&result),
            "ing" => add_ing(&result),
            _ => result,
        }).filter(|r| !r.is_empty())
    }

    fn say(&self, words: &[&str]) -> Option<String> {
        let said: Vec<String> = words.iter().map(|w| self.lookup(w, if ["point", "O"].contains(w) { Some(-2.0) } else { None }, "", Next::Consonant)).collect::<Option<_>>()?;
        Some(said.join(" "))
    }
}

/// `[word](/phonemes/)`: the word, its phonemes, and how many characters this takes.
fn link(c: &[char]) -> Option<(String, String, usize)> {
    if c.first() != Some(&'[') {
        return None;
    }
    let text: String = c.iter().collect();
    let (word, rest) = text[1..].split_once("](/").filter(|(word, _)| !word.contains([']', '[']))?;
    let (phonemes, _) = rest.split_once("/)")?;
    Some((word.to_owned(), phonemes.to_owned(), word.chars().count() + phonemes.chars().count() + 6))
}

/// "U.S." and "e.g.", but not "end."
fn initials(word: &str) -> bool {
    word.trim_matches('.').contains('.') && word.chars().all(|c| c == '.' || c.is_alphabetic()) && word.split('.').all(|p| p.chars().count() < 3)
}

/// Numbers, runs of hyphens, words, and single signs. "YouTube" is two words.
fn split(word: &str) -> Vec<String> {
    let c: Vec<char> = word.chars().collect();
    let digit = |i: usize| c.get(i).is_some_and(char::is_ascii_digit);
    let (mut parts, mut i) = (Vec::new(), 0);
    while i < c.len() {
        let start = i;
        if digit(i) || (",.".contains(c[i]) || c[i] == '-' && i == 0) && digit(i + 1) {
            i += 1;
            while digit(i) || c.get(i).is_some_and(|c| ",.".contains(*c)) && digit(i + 1) {
                i += 1;
            }
            // The end of "3rd" and "1990s" belongs to the number.
            let end = c[i..].iter().take_while(|c| c.is_ascii_lowercase() || **c == '\'').count();
            if ["ing", "'d", "ed", "'s", "st", "nd", "rd", "th", "s"].contains(&c[i..i + end].iter().collect::<String>().as_str()) {
                i += end;
            }
        } else if c[i].is_alphabetic() {
            i += 1;
            while c.get(i).is_some_and(|c| c.is_alphabetic()) && !(c[i].is_uppercase() && c[i - 1].is_lowercase()) || c.get(i) == Some(&'\'') && c.get(i + 1).is_some_and(|c| c.is_alphabetic()) {
                i += 1;
            }
        } else {
            i += 1;
            while "-_'".contains(c[start]) && c.get(i) == Some(&c[start]) {
                i += 1;
            }
        }
        parts.push(c[start..i].iter().collect());
    }
    parts
}

fn follows(before: &str, words: &str) -> bool {
    !before.is_empty() && words.contains(&format!(" {} ", before.to_lowercase()))
}

/// "J." in "J. Smith", but not in "This is plan J. It is good."
fn first_name(word: &str, text_after: &[char]) -> bool {
    let next: String = text_after.iter().skip_while(|c| !c.is_alphanumeric()).take_while(|c| c.is_alphabetic() || **c == '\'').collect();
    word.chars().count() == 2 && word.starts_with(char::is_uppercase) && !next.is_empty() && (next.starts_with(char::is_lowercase) || !follows(&next, SENTENCE_STARTS))
}

fn first_sound(phonemes: &str) -> Option<Next> {
    phonemes.chars().find_map(|c| if PAUSES.contains(c) { Some(Next::Pause) } else if VOWELS.contains(c) { Some(Next::Vowel) } else if CONSONANTS.contains(c) { Some(Next::Consonant) } else { None })
}

/// Which of several pronunciations fits after the word `before`.
fn variant<'a>(entry: &'a str, before: &str, next: Next) -> Option<&'a str> {
    if !entry.contains('=') {
        return Some(entry);
    }
    let get = |tag: &str| entry.split('|').filter_map(|v| v.split_once('=')).find(|v| v.0 == tag).map(|v| v.1);
    let tags: &[&str] = if next == Next::Pause && get("None").is_some() { &["None"] }
        else if follows(before, BEFORE_A_VERB) { &["VERB"] }
        else if follows(before, BEFORE_A_NOUN) { &["NOUN"] }
        else if follows(before, BEFORE_A_PARTICIPLE) { &["VBN"] }
        else if follows(before, SUBJECTS[0]) { &["VBP", "VERB"] }
        else if follows(before, SUBJECTS[1]) { &["VBD", "VERB"] }
        else { &[] };
    tags.iter().find_map(|t| get(t)).or_else(|| get("DEFAULT")).filter(|p| !p.is_empty())
}

/// Strengthen or weaken the stress of a word: misaki's rules, by the same numbers.
fn stress(phonemes: &str, force: Option<f32>) -> String {
    let Some(force) = force else { return phonemes.to_owned() };
    let (main, side) = (phonemes.contains('ˈ'), phonemes.contains('ˌ'));
    let mark = |mark: char| phonemes.find(|c| VOWELS.contains(c)).map_or(phonemes.to_owned(), |i| format!("{}{mark}{}", &phonemes[..i], &phonemes[i..]));
    if force < -1.0 { phonemes.replace(['ˈ', 'ˌ'], "") }
        else if force == -1.0 || force <= 0.0 && main { phonemes.replace('ˌ', "").replace('ˈ', "ˌ") }
        else if !main && !side && force >= 0.0 { mark(if force > 1.0 { 'ˈ' } else { 'ˌ' }) }
        else if !main && force >= 1.0 { phonemes.replace('ˌ', "ˈ") }
        else { phonemes.to_owned() }
}

fn add_s(stem: &str) -> String {
    let end = stem.chars().last().unwrap_or(' ');
    format!("{stem}{}", if "ptkfθ".contains(end) { "s" } else if "szʃʒʧʤ".contains(end) { "ᵻz" } else { "z" })
}

/// A t between a vowel and an ending becomes a tap.
fn tapped(stem: &str) -> Option<&str> {
    stem.strip_suffix('t').filter(|s| s.ends_with(|c| "AIOWYiuæɑəɛɪɹʊʌ".contains(c)))
}

fn add_ed(stem: &str) -> String {
    match stem.chars().last().unwrap_or(' ') {
        c if "pkfθʃsʧ".contains(c) => format!("{stem}t"),
        'd' => format!("{stem}ᵻd"),
        't' => tapped(stem).map_or(format!("{stem}ᵻd"), |s| format!("{s}ɾᵻd")),
        _ => format!("{stem}d"),
    }
}

fn add_ing(stem: &str) -> String {
    tapped(stem).map_or(format!("{stem}ɪŋ"), |s| format!("{s}ɾɪŋ"))
}

fn units(sign: char) -> (&'static str, &'static str) {
    match sign {
        '£' => ("pound", "pence"),
        '€' => ("euro", "cent"),
        _ => ("dollar", "cent"),
    }
}

fn cardinal(n: u64) -> Vec<&'static str> {
    if let Some(&(size, name)) = LARGE.iter().find(|l| n >= l.0) {
        let rest = if n.is_multiple_of(size) { vec![] } else { cardinal(n % size) };
        return [cardinal(n / size), vec![name], rest].concat();
    }
    match (n / 10, n % 10) {
        (0 | 1, _) => vec![SMALL[n as usize]],
        (tens, 0) => vec![TENS[tens as usize]],
        (tens, ones) => vec![TENS[tens as usize], SMALL[ones as usize]],
    }
}

fn year(n: u64) -> Vec<&'static str> {
    let (high, low) = (n / 100, n % 100);
    match low {
        _ if high == 0 || high % 10 == 0 && low < 10 => cardinal(n),
        0 => [cardinal(high), vec!["hundred"]].concat(),
        1..=9 => [cardinal(high), vec!["oh"], cardinal(low)].concat(),
        _ => [cardinal(high), cardinal(low)].concat(),
    }
}

fn nth(word: &str) -> String {
    match word {
        "one" => "first".to_owned(),
        "two" => "second".to_owned(),
        "three" => "third".to_owned(),
        "five" => "fifth".to_owned(),
        "eight" => "eighth".to_owned(),
        "nine" => "ninth".to_owned(),
        "twelve" => "twelfth".to_owned(),
        _ => word.strip_suffix('y').map_or(format!("{word}th"), |w| format!("{w}ieth")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn english(words: &[(&str, &str)]) -> English {
        let mut lines: Vec<String> = words.iter().map(|(w, p)| format!("{w}\t{p}\n")).collect();
        lines.sort();
        let text = lines.concat();
        let lines = [0].into_iter().chain(text.match_indices('\n').map(|(i, _)| i + 1)).filter(|&i| i < text.len()).collect();
        English { text, lines }
    }

    fn small() -> English {
        let numbers = SMALL.iter().chain(&TENS[2..]).chain(LARGE.iter().map(|l| &l.1)).map(|&w| (w, w));
        let words = [("read", "DEFAULT=ɹˈid|VBD=ɹˈɛd|VBN=ɹˈɛd"), ("he", "hi"), ("not", "nˌɑt"), ("that", "DEFAULT=ðæt|DT=ðˈæt"), ("'ll", "ᵊl"), ("J", "ʤˈA"), ("record", "DEFAULT=ɹˈɛkəɹd|VERB=ɹəkˈɔɹd"), ("apple", "ˈæpᵊl"), ("cat", "kˈæt"), ("U", "jˈu"), ("S", "ˈɛs"), ("Dr.", "dˈɑktəɹ"), ("Smith", "smˈɪθ"),
                     ("to", "tu"), ("hop", "hˈɑp"), ("pack", "pˈæk"), ("dollar", "dˈɑləɹ"), ("cent", "sˈɛnt"), ("and", "ænd"), ("point", "pˈYnt"), ("third", "θˈɜɹd"), ("percent", "pəɹsˈɛnt"), ("green", "ɡɹˈin"),
                     ("house", "hˈWs"), ("oh", "ˈO"), ("rare", "~ɹˈɛɹ")];
        english(&words.into_iter().chain(numbers).collect::<Vec<_>>())
    }

    fn say(english: &English, text: &str) -> Result<String> {
        english.read(text, &mut |_| None)
    }

    #[test]
    fn unknown_words_are_guessed_if_possible_and_named_if_not() {
        let (e, mut asked) = (small(), Vec::new());
        let said = e.read("Zorb's cat, green-zorb. The zorb", &mut |word| {
            asked.push(word.to_owned());
            Some("ˈɔɹb".to_owned())
        });
        assert_eq!(said.unwrap(), "ˈɔɹbz kˈæt, ɡɹˈinˌɔɹb. ði ˈɔɹb");
        assert_eq!(asked, ["zorb", "zorb", "Zorb"]);
        assert!(say(&e, "the zorb").unwrap_err().to_string().contains(": zorb."));
        assert!(e.read("the §", &mut |_| Some("s".to_owned())).is_err());
    }

    #[test]
    fn small_words_follow_the_sound_after_them() {
        let e = small();
        assert_eq!(say(&e, "The cat, the apple.").unwrap(), "ðə kˈæt, ði ˈæpᵊl.");
        assert_eq!(say(&e, "to hop to apple").unwrap(), "tə hˈɑp tʊ ˈæpᵊl");
    }

    #[test]
    fn the_word_before_decides_between_noun_and_verb() {
        assert_eq!(say(&small(), "a record to record").unwrap(), "ɐ ɹˈɛkəɹd tə ɹəkˈɔɹd");
    }

    #[test]
    fn words_with_two_readings_and_words_in_capitals() {
        let e = small();
        assert_eq!(say(&e, "He read, not read, to read.").unwrap(), "hˌi ɹˈɛd, nˌɑt ɹˈid, tə ɹˈid.");
        assert_eq!(say(&e, "He used to hop. A cat used to hop").unwrap(), "hˌi jˈust tə hˈɑp. ɐ kˈæt jˈuzd tə hˈɑp");
        assert_eq!(say(&e, "That cat in that house, not that the").unwrap(), "ðˈæt kˈæt ɪn ðˈæt hˈWs, nˌɑt ðæt ðə");
        assert_eq!(say(&e, "The US cat, NOT a CAT").unwrap(), "ðə jˌuˈɛs kˈæt, nˈɑt ɐ kˈæt");
    }

    #[test]
    fn names_with_initials_spaced_quotes_and_clipped_words() {
        let e = small();
        assert_eq!(say(&e, "Cat J. S. Smith and U. Smith. Cat S. The cat").unwrap(), "kˈæt ʤˈA ˈɛs smˈɪθ ænd jˈu smˈɪθ. kˈæt ˈɛs. ðə kˈæt");
        assert_eq!(say(&e, "the \" cat \", he 'll 'hop'").unwrap(), "ðə “ kˈæt ”, hi ᵊl hˈɑp");
        assert_eq!(say(&e, "read–cat").unwrap(), "ɹˈid—kˈæt");
    }

    #[test]
    fn endings_marks_and_abbreviations() {
        let e = small();
        assert_eq!(say(&e, "Cats hopping (packed)!").unwrap(), "kˈæts hˈɑpɪŋ (pˈækt)!");
        assert_eq!(say(&e, "Dr. Smith's \"cat\"...").unwrap(), "dˈɑktəɹ smˈɪθs “kˈæt”...");
        assert_eq!(say(&e, "the U.S. cat -- rare").unwrap(), "ðə jˌuˈɛs kˈæt — ɹˈɛɹ");
        assert_eq!(say(&e, "green-house").unwrap(), "ɡɹˌinhˈWs");
    }

    #[test]
    fn some_capitals_are_letters_and_shouted_words_are_not() {
        let e = english(&[("ID", "DEFAULT=ˈɪd|NOUN="), ("I", "ˈI"), ("D", "dˈi"), ("ticket", "tˈɪkət"), ("HI", "DEFAULT=hˈI|NOUN=")]);
        assert_eq!(say(&e, "ticket ID HI").unwrap(), "tˈɪkət ˌIdˈi hˈI");
    }

    #[test]
    fn numbers_years_and_money() {
        let e = small();
        for (text, said) in [("1984", "nineteen eighty four"), ("1905", "nineteen ˈO five"), ("2004", "two thousand four"), ("12,345", "twelve thousand three hundred forty five"), ("3rd", "θˈɜɹd"),
                             ("2.60", "two pˈYnt six"), ("$5", "five dˈɑləɹz"), ("$ 5", "five dˈɑləɹz"), ("$1.50", "one dˈɑləɹ ænd fifty sˈɛnts"), ("$3 million", "three million dˈɑləɹz"), ("50%", "fifty pəɹsˈɛnt")] {
            assert_eq!(say(&e, text).unwrap().replace("pYnt", "pˈYnt"), said, "{text}");
        }
    }

    #[test]
    fn a_pronunciation_can_be_given_and_unknown_words_are_named() {
        let e = small();
        assert_eq!(say(&e, "The [cat] and [Svaranva](/svɑɹˈɑnvə/) cat").unwrap(), "ðə (kˈæt) ænd svɑɹˈɑnvə kˈæt");
        assert!(say(&e, "the zorp hop blick").unwrap_err().to_string().contains("not in the dictionary: zorp, blick."));
    }
}
