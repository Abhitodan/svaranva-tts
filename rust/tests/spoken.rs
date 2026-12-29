//! The numbers of many texts are said in the same words as in Python. tools/build_spoken_cases.py writes the file.

use svaranva::numbers::speakable;

#[test]
fn numbers_are_said_like_in_python() {
    let cases = include_str!("spoken.tsv").lines().map(|line| line.split_once('\t').expect("a text and its words"));
    let wrong: Vec<String> = cases.filter_map(|(text, words)| Some(speakable(text, true)).filter(|said| said != words).map(|said| format!("{text}\n  Python {words}\n  here   {said}"))).collect();
    assert!(wrong.is_empty(), "{} texts differ:\n{}", wrong.len(), wrong.join("\n"));
}
