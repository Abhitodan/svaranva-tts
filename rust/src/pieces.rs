//! Long texts in short pieces, cut the same way as in `svaranva/speak.py`.

/// 95 % of the sentences the voice has learned from have at most 176 phonemes, the longest has 220.
pub const FAMILIAR: usize = 200;
/// Phonemes that a text spoken alone should have.
const SHORTEST: usize = 30;

/// Whole sentences, together as long as they fit. A sentence that is too long is cut after a late comma, or else between two words.
pub fn pieces(phonemes: &str, most: usize) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    for sentence in sentences(phonemes.trim()) {
        let mut rest: Vec<char> = sentence.trim().chars().collect();
        while rest.len() > most {
            let after = |first: usize, marks: &str| (first..most).rev().find(|&i| marks.contains(rest[i])).map(|i| i + 1);
            let cut = after(most / 3, ",;:—").or_else(|| after(0, " ")).unwrap_or(most);
            let tail: String = rest[cut..].iter().collect();
            parts.push(rest[..cut].iter().collect::<String>().trim().to_owned());
            rest = tail.trim().chars().collect();
        }
        let rest: String = rest.iter().collect();
        match parts.last_mut() {
            Some(last) if last.chars().count() + 1 + rest.chars().count() <= most => {
                last.push(' ');
                last.push_str(&rest);
            }
            _ => parts.push(rest),
        }
    }
    parts
}

/// Like `pieces`, but the first sentence stands alone, so that it can be heard before the others are planned.
pub fn opening(phonemes: &str, most: usize) -> Vec<String> {
    let all = sentences(phonemes.trim());
    let (mut first, mut taken) = (all[0].to_owned(), 1);
    while taken < all.len() && first.chars().count() < SHORTEST {
        first = format!("{first} {}", all[taken].trim());
        taken += 1;
    }
    let mut parts = pieces(&first, most);
    if taken < all.len() {
        parts.extend(pieces(&all[taken..].concat(), most));
    }
    parts
}

fn sentences(text: &str) -> Vec<&str> {
    let (mut found, mut start, mut before) = (Vec::new(), 0, ' ');
    for (i, c) in text.char_indices() {
        if c.is_whitespace() && ".!?…".contains(before) {
            found.push(&text[start..i]);
            start = i;
        }
        before = c;
    }
    found.push(&text[start..]);
    found
}

/// The sample at which every word of a piece has been spoken completely. `ends`: the same for every phoneme, see `Speech`.
pub fn word_ends(phonemes: &str, ends: &[usize]) -> Vec<usize> {
    let p: Vec<char> = phonemes.chars().collect();
    assert_eq!(ends.len(), p.len() + 2, "every phoneme and the silence on both sides have an end");
    (0..p.len()).filter(|&i| p[i] != ' ' && p.get(i + 1).is_none_or(|&next| next == ' ')).map(|i| ends[i + 1]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_like_the_python_version() {
        let (short, medium, clause, rest) = ("a".repeat(30) + ".", "b".repeat(40) + "!", "c".repeat(150) + ",", "d".repeat(120) + ".");
        assert_eq!(pieces(&format!("{short} {medium} {clause} {rest}"), 200), [format!("{short} {medium}"), clause, rest]);
        let words = vec!["word"; 300].join(" ");
        let cut = pieces(&words, 200);
        assert!(cut.iter().all(|p| p.len() <= 200));
        assert_eq!(cut.join(" "), words);
        assert_eq!(pieces(&"x".repeat(450), 200), ["x".repeat(200), "x".repeat(200), "x".repeat(50)]);
    }

    #[test]
    fn the_first_sentence_stands_alone_unless_it_is_tiny() {
        let [a, b, c] = ["a", "b", "c"].map(|x| x.repeat(40) + ".");
        assert_eq!(opening(&format!("{a} {b} {c}"), 200), [a.clone(), format!("{b} {c}")]);
        assert_eq!(opening(&format!("hi. {b} {c}"), 200), [format!("hi. {b}"), c]);
        assert_eq!(opening("hi.", 200), ["hi."]);
    }

    #[test]
    fn an_early_comma_does_not_leave_a_scrap() {
        let said = format!("However, {}.", vec!["word"; 45].join(" "));
        assert!(pieces(&said, 200)[0].len() > 150);
    }

    #[test]
    fn words_end_where_their_last_phoneme_ends() {
        assert_eq!(word_ends("ab c", &[10, 20, 30, 40, 50, 60]), [30, 50]);
    }
}
