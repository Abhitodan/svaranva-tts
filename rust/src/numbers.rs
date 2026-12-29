//! Numbers, dates, money, codes and signs in English text as the words a person would say. The same as src/svaranva/numbers.py:
//!
//! 1. Our own rules for what dizione gets wrong, then dizione's rules, see `rules`.
//! 2. A proof: the spoken words are turned back into digits. A number that got lost on the way is read plainly instead,
//!    digit by digit. So a text never fails and a number is never dropped in silence.

use std::collections::HashMap;
use std::sync::LazyLock;

use unicode_normalization::UnicodeNormalization;

use crate::rules::{among, cardinal, count, currency, digits, finds, fraction_words, int, number_words, ordinal, plural, replace, rx, scale, year, Found, Rules, CARDINAL_AFTER, END, LABELLED, MONTHS, ONES, SCALES, SPELL, TENS};

const DAY: &str = "(Mon|Tues?|Wed|Thu(?:rs?)?|Fri|Sat|Sun)";
const MONTH: &str = "(jan(?:uary)?|feb(?:ruary)?|mar(?:ch)?|apr(?:il)?|may|june?|july?|aug(?:ust)?|sept?(?:ember)?|oct(?:ober)?|nov(?:ember)?|dec(?:ember)?)";
const PLACE: &str = r"apartment|apt\.?|flat|unit|suite|room|gate|seat|row|block|building|platform|bay|door|exit|terminal|stand|desk|no\.";
/// 3B behind a place is a letter, not three billion.
const LETTERED: &str = r"\b(\d{1,4})([A-Z])\b";
const RULERS: &str = "henry elizabeth george charles louis paul william edward richard james philip alexander napoleon catherine nicholas francis leo pius benedict john gregory clement innocent urban frederick wilhelm ivan peter juan carlos felipe harald olav gustav christian margrethe mary ramesses ptolemy darius xerxes otto rudolf";
const FILES: &str = "jpg jpeg png gif txt pdf csv html css js py md mp wav xlsx docx pptx xml svg exe dll";

fn sign(c: char) -> &'static str {
    match c {
        '%' => "percent",
        '&' => "and",
        '+' => "plus",
        '=' => "equals",
        '@' => "at",
        '#' => "number",
        '$' => "dollars",
        '€' => "euros",
        '£' => "pounds",
        '¥' => "yen",
        '₹' => "rupees",
        '°' => "degrees",
        '/' => "slash",
        '*' => "star",
        '_' => "underscore",
        '^' => "to the power of",
        '~' => "about",
        '\\' => "backslash",
        '<' => "less than",
        '>' => "greater than",
        '×' => "times",
        '÷' => "divided by",
        '¢' => "cents",
        _ => "",
    }
}

fn day(short: &str) -> &'static str {
    ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"].into_iter().find(|d| d[..3] == short[..3]).unwrap_or("")
}

fn per(short: &str) -> &str {
    match short {
        "mo" => "month",
        "yr" | "y" => "year",
        "wk" => "week",
        "d" => "day",
        "h" | "hr" => "hour",
        "min" => "minute",
        "s" | "sec" => "second",
        "kg" => "kilogram",
        "lb" => "pound",
        "g" => "gram",
        "l" => "liter",
        "km" => "kilometer",
        "mi" => "mile",
        whole => whole,
    }
}

fn roman(m: &Found) -> String {
    let (before, letters) = (m.get(1), m.get(2));
    let capital = before.starts_with(|c: char| c.is_ascii_uppercase());
    if letters.is_empty() || ["XL", "XXL", "XXXL", "LL", "LI"].contains(&letters) || before.len() > 1 && !before.contains(|c: char| c.is_ascii_lowercase()) {
        return m.all().to_owned();
    }
    let values: Vec<i32> = letters.chars().map(|c| match c {
        'I' => 1,
        'V' => 5,
        'X' => 10,
        _ => 50,
    }).collect();
    let n = (0..values.len()).map(|i| if values[i..].iter().any(|&v| v > values[i]) { -values[i] } else { values[i] }).sum::<i32>().unsigned_abs().into();
    let name = before.to_lowercase();
    if among(&name, RULERS) {
        format!("{before} the {}", ordinal(n))
    } else if capital || among(&name, CARDINAL_AFTER) || among(&name, LABELLED) {
        format!("{before} {}", cardinal(n))
    } else {
        m.all().to_owned()
    }
}

/// january, JAN -> January
fn month(m: &Found) -> String {
    replace(m.all(), rx!("(?i)", MONTH), |k| k.all()[..1].to_uppercase() + &k.all()[1..].to_lowercase())
}

fn seconds(m: &Found) -> String {
    let before = m.before().to_lowercase();
    let last = before.split(|c: char| !c.is_ascii_lowercase()).rfind(|w| !w.is_empty()).unwrap_or("");
    if among(last, "the early late mid his her their my your our in") { m.all().to_owned() } else { format!("{} seconds", count(m.get(1))) }
}

fn mixed_unit(m: &Found) -> String {
    let (top, bottom) = m.get(2).split_once('/').map_or((0, 1), |(a, b)| (int(a), int(b)));
    let unit = match m.get(3) {
        "lb" | "lbs" => "pounds",
        "kg" => "kilograms",
        "in" | "inch" => "inches",
        "ft" => "feet",
        "mi" => "miles",
        "oz" => "ounces",
        "hour" => "hours",
        "cup" => "cups",
        whole => whole,
    };
    format!("{} and {} {unit}", count(m.get(1)), fraction_words(top, bottom, true))
}

fn ours(text: &str) -> String {
    let same = |m: &Found| m.all().to_owned();
    let mut t = replace(text, rx!(r"(?i)(?<![\w.,/-])\d{1,2}(?:st|nd|rd|th)?\s+(?!may\b(?! \d{4}))(?!mar\b)", MONTH, r"\b(?!\s*\d{1,2}\b)"), month);
    t = replace(&t, rx!(r"(?i)\b(?!may\b(?!\s\d{1,2},? \d{4}))(?!mar\b(?!\.))", MONTH, r"\b\.?[\s-]\d{1,2}(?:st|nd|rd|th)?\b(?!:)"), month);
    t = replace(&t, rx!(r"(?i)\b", MONTH, r"-(\d{1,2})(?:-(\d{4}))?\b"), |m| format!("{} {}{}", m.get(1), m.get(2), if m.has(3) { format!(", {}", m.get(3)) } else { String::new() }));
    t = replace(&t, rx!(r"(?<![\w-])(\d{1,2})-(\d{1,2})-(\d{4})(?![\w-])"), |m| {
        let (a, b) = (int(m.get(1)), int(m.get(2)));
        if (1..=31).contains(&a) && (1..=31).contains(&b) && a.min(b) <= 12 { m.all().replace('-', "/") } else { same(m) }
    });
    t = replace(&t, rx!(r"\b((?:ending|ends) (?:in|with)) (\d{3,4})\b"), |m| format!("{} {}", m.get(1), digits(m.get(2))));
    t = replace(&t, rx!(r"(?<=\d)/(person|month|night|week|year|hour|unit|user|day|min|sec|mo|yr|wk|hr|kg|lb|km|mi|y|d|h|s|g|l)\b"), |m| format!(" per {}", per(m.get(1))));
    t = replace(&t, rx!(r"\b(\d+(?:\.\d+)? (?:thousand|million|billion|trillion)) (kg|km|lbs?|tons?)\b"), |m| format!("{} {}", m.get(1), match m.get(2) {
        "kg" => "kilograms",
        "km" => "kilometers",
        "lb" | "lbs" => "pounds",
        tons => tons,
    }));
    t = replace(&t, rx!(r"(?<=[$€£])\.(?=\d)"), |_| "0.".to_owned());
    t = replace(&t, rx!(r"\b(\d+ (?:[A-Z][a-z]+ ){1,3})St\b\.?(?=\s+[A-Z]|\s*$)"), |m| format!("{}Street.", m.get(1)));
    t = replace(&t, rx!(r"\b(\d+ (?:[A-Z][a-z]+ ){1,3})St\b\.?"), |m| format!("{}Street", m.get(1)));
    t = replace(&t, rx!(r"(?<![\w.,])\d{1,3}(?:,\d{3})+(?=(?:st|nd|rd|th)\b)"), |m| m.all().replace(',', ""));
    t = replace(&t, rx!(r"\b((?:1[5-9]|20)\d0)s\s?[-–]\s?((?:1[5-9]|20)?\d0)s\b"), |m| {
        let last = m.get(2);
        format!("{} to {}", plural(&year(int(m.get(1)))), plural(&if last.len() == 4 { year(int(last)) } else { count(last) }))
    });
    t = replace(&t, rx!(r"\b(1[1-9]\d\d)[-–](\d\d)\b(?![-–/\w])"), |m| if int(m.get(2)) > int(&m.get(1)[2..]) { format!("{} to {}", year(int(m.get(1))), count(m.get(2))) } else { same(m) });
    t = replace(&t, rx!(r"\b(\d+) (1/2|1/4|3/4|1/3|2/3|1/8|3/8|5/8|7/8) ?(lbs?|kg|in|inch(?:es)?|ft|feet|mi|miles|hours?|cups?|oz)\b"), mixed_unit);
    t = replace(&t, rx!(r#"\b([3-8])['’′]\s?(\d{1,2})(?:["”″]|'')"#), |m| format!("{} foot {}", count(m.get(1)), count(m.get(2))));
    t = replace(&t, rx!(r"\((\d{3})\)(?=\d{3}-\d{4})"), |m| format!("({}) ", m.get(1)));
    t = replace(&t, rx!(r"(?<![\w.])(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})(?![\w]|\.\d)"), |m| (1..5).map(|i| if m.get(i).len() > 1 { digits(m.get(i)) } else { count(m.get(i)) }).collect::<Vec<_>>().join(" dot "));
    t = replace(&t, rx!(r"\bUSD?(?=\$)"), |_| String::new());
    t = replace(&t, rx!(r"\b(A|C)\$\s?(?=\d)"), |m| if m.get(1) == "A" { "AUD " } else { "CAD " }.to_owned());
    t = replace(&t, rx!(r"(?<![\w.,-])(\d+\.\d+)\s?[-–]\s?(?=\d+\.\d+(?![\w.]*\s?=))"), |m| format!("{} to ", m.get(1)));
    t = replace(&t, rx!(r"([$€£¥₹]\d[\d.,]*)\s?[-–]\s?(?=[$€£¥₹]\d)"), |m| format!("{} to ", m.get(1)));
    t = replace(&t, rx!(r"\b([Aa]n?) ([$€£])(\d[\d,]*) (?=[a-z]+\b)(?!(?:to|or|and|for|per|in|on|at|is|was|a|each)\b)"), |m| format!("{} {} {} ", m.get(1), number_words(m.get(3)), currency(m.get(2))[0]));
    t = replace(&t, rx!(r"(?<![\w.])(\d+)\s?[-–]\s?(?=\d+(?:\.\d+)?\s?%)"), |m| format!("{} to ", m.get(1)));
    t = replace(&t, rx!(r"\b(\d+)\s?h(?:rs?)?\s?(\d+)\s?m(?:in)?\b"), |m| {
        let part = |n: &str, unit: &str| format!("{} {unit}{}", count(n), if int(n) == 1 { "" } else { "s" });
        format!("{} {}", part(m.get(1), "hour"), part(m.get(2), "minute"))
    });
    t = replace(&t, rx!(r"(?<![\w.'’])([1-9]0)s\b"), seconds);
    t = replace(&t, rx!(r"\b", DAY, r"\b\.?(?=,?\s+\d)"), |m| day(m.get(1)).to_owned());
    t = replace(&t, rx!(r"\b", DAY, r"\b\.? (to|and|until|through|or) ", DAY, r"\b"), |m| format!("{} {} {}", day(m.get(1)), m.get(2), day(m.get(3))));
    t = replace(&t, rx!(r"\b([Ii]n|[Ss]ince|[Uu]ntil|[Aa]round|[Cc]irca) (10\d\d)\b(?!\s+[a-z]+s\b|[.,]\d)"), |m| format!("{} {}", m.get(1), year(int(m.get(2)))));
    t = replace(&t, rx!(r"(?<![\w-])((?:19|20)\d\d)[-–/](\d\d)(?![\w-]|/)"), |m| {
        let (first, second) = (int(m.get(1)), int(m.get(2)));
        if second == (first + 1) % 100 { format!("{} to {}", year(first), cardinal(second)) } else { same(m) }
    });
    t = replace(&t, rx!(r"(?<![\w.])(\d{1,5})\s?[x×]\s?(\d{1,5})(?!\w|\.\d|\s?=)"), |m| if m.all().contains('x') { format!("{} by {}", count(m.get(1)), count(m.get(2))) } else { same(m) });
    t = replace(&t, rx!(r"\b(?i:", PLACE, r")s?\b(?<!number)(?: is| are)?(?i: number| no\.?)?[\s#]+(?:", LETTERED, r"(?!\s\d)(?:, | and | or | to |[-–])?)+"),
                |m| replace(m.all(), rx!(LETTERED), |l| format!("{} {}", l.get(1), l.get(2))));
    t = replace(&t, rx!(r"(?<![\w.,$€£¥₹])(\d+\.\d+|\d+)(M|B|bn)\b"), |m| format!("{} {}", m.get(1), scale(m.get(2))));
    t = replace(&t, rx!(r"(?<![\w.,$€£¥₹])(\d+(?:\.\d+)?)([kK])(?= (?:people|[a-z]+s)\b)"), |m| format!("{} thousand", m.get(1)));
    t = replace(&t, rx!(r"(?<!\w)\+(?=\d{1,3}[\s-]?\(?\d{2})"), |_| " plus ".to_owned());
    t = replace(&t, rx!(r"\bMr\.? and (?=Mrs\b)"), |_| "Mister and ".to_owned());
    t = replace(&t, rx!(r"\bMrs\b\.?"), |_| "Missus".to_owned());
    t = replace(&t, rx!(r"\b([A-Za-z]+) (?=[IVXL]{2,}\b)(L?X{0,3}(?:IX|IV|V?I{0,3}))\b(?!['’-])"), roman);
    t = replace(&t, rx!(r"\bWorld War I\b"), |_| "World War one".to_owned());
    replace(&t, rx!(r"\b([Cc]hapter|[Pp]art|[Aa]ct|[Vv]olume|[Pp]hase) I\b(?=\s*(?:[.,;:!?)]|$|of\b|and\b))"), |m| format!("{} one", m.get(1)))
}

static WORDS: LazyLock<HashMap<String, u128>> = LazyLock::new(|| {
    let ones = ONES.iter().zip(0u128..).map(|(w, n)| ((*w).to_owned(), n));
    let tens = TENS.iter().zip((20u128..).step_by(10)).map(|(w, n)| ((*w).to_owned(), n));
    ones.chain(tens).chain([("oh".to_owned(), 0), ("o".to_owned(), 0)]).collect()
});
static SINGLE: LazyLock<HashMap<String, u128>> = LazyLock::new(|| {
    let ordinals = (1..=20).chain((30..100).step_by(10)).map(|n| (ordinal(n), n));
    let months = MONTHS.iter().zip(1..).map(|(name, n)| (name.to_lowercase(), n));
    let others = [("half", 2), ("halves", 2), ("quarter", 4), ("quarters", 4), ("midnight", 0)].map(|(w, n)| (w.to_owned(), n));
    ordinals.chain(others).chain(months).collect()
});

fn size(word: &str) -> Option<u128> {
    SCALES.iter().position(|s| *s == word).map(|i| 1000u128.pow(i as u32 + 1))
}

/// The digits a listener would write down, number after number.
pub fn heard_digits(words: &str) -> Vec<String> {
    let tokens: Vec<String> = words.to_lowercase().split(|c: char| !c.is_ascii_lowercase()).filter(|w| !w.is_empty()).map(|w| {
        let inner = if w.ends_with("dth") { &w[..w.len() - 2] }
            else if w.ends_with("dths") { &w[..w.len() - 3] }
            else if w.ends_with("nth") && size(&w[..w.len() - 2]).is_some() { &w[..w.len() - 2] }
            else { w };
        (if size(&inner[..inner.len() - 1]).is_some() { &inner[..inner.len() - 1] } else { inner }).to_owned()
    }).collect();
    let (words, single) = (&*WORDS, &*SINGLE);
    let (mut out, mut i) = (Vec::new(), 0);
    while i < tokens.len() {
        let w = &tokens[i];
        let stem = [("ies", "y"), ("es", ""), ("s", "")].into_iter().filter_map(|(end, new)| Some(format!("{}{new}", w.strip_suffix(end)?))).find(|s| words.contains_key(s) || single.contains_key(s));
        let w = stem.as_ref().unwrap_or(w);
        i += 1;
        if let Some(n) = single.get(w) {
            out.push(n.to_string());
            continue;
        }
        let Some(&first) = words.get(w) else { continue };
        let (mut total, mut part, mut last) = (0u128, first, first);
        while let Some(w) = tokens.get(i).map(String::as_str) {
            let tens = (20..100).contains(&last) && last % 10 == 0;
            if (w == "hundred" || w == "hundreds") && 0 < part && part < 100 {
                (part, last) = (part * 100, 100);
            } else if let (Some(size), true) = (size(w), part > 0) {
                (total, part, last) = (total.saturating_add(part.saturating_mul(size)), 0, 1000);
            } else if w == "and" && (last == 100 || last == 1000) && tokens.get(i + 1).is_some_and(|w| words.contains_key(w)) {
            } else if let Some(&n) = words.get(w).filter(|&&n| n > 0 && (last >= 100 || tens && n < 10)) {
                (part, last) = (part + n, n);
            } else if let Some(&n) = single.get(w).filter(|_| w != "half" && w != "quarter" && w.ends_with(['h', 't', 'd']) && last >= 20 && last % 10 == 0) {
                (part, last) = (part + n, 1);
            } else {
                break;
            }
            i += 1;
        }
        out.push(total.saturating_add(part).to_string());
    }
    out
}

/// Is every digit and every minus sign of the text still there in the words?
pub fn proven(written: &str, spoken: &str) -> bool {
    let run = heard_digits(spoken).concat();
    for m in rx!(r"(?<![\d.,])\d+(?:,\d{3})*(?!\d)|\d+").find_iter(written).map_while(Result::ok) {
        let n = m.as_str().replace(',', "");
        let (before, after) = (written[..m.start()].chars().next_back(), written[m.end()..].chars().next());
        let near = |c: Option<char>| c.is_some_and(|c| c != ' ');
        if n == "1" && after == Some('/') && finds(spoken, rx!(r"\b(?:an?|one) (?:half|quarter|\w+(?:th|rd))\b")) {
            continue; // half a, two and a half: the 1 is not said
        }
        if before == Some('/') && !n.starts_with('0') && finds(spoken, rx!(r"\b(?:hal(?:f|ves)|quarters?|\w+(?:ths?|rds?|nds?|sts?))\b")) {
            continue;
        }
        let mut forms = vec![n.clone()];
        if n.len() == 2 && (near(before) || near(after)) {
            forms.push(n.trim_start_matches('0').to_owned()); // 09/10, 07:05; but 007 keeps its zeros
        }
        let joined = before.is_some_and(|c| ".:,".contains(c));
        if n.trim_matches('0').is_empty() {
            if after == Some('.') || joined {
                continue; // $0.99, 5.00, 10:00
            }
            forms.push("0".to_owned());
        }
        if joined {
            forms.extend([n.trim_end_matches('0').to_owned(), format!("{n}0")]);
        }
        if !forms.iter().any(|f| !f.is_empty() && run.contains(f.as_str())) {
            return false;
        }
    }
    if finds(written, rx!(r"(?:(?<=\s)|^|(?<=\())[-−]\s?[$€£¥₹]?\d")) && !finds(spoken, rx!(r"\b(?:minus|negative|to)\b")) {
        return finds(written, rx!(r"\w\s[-−]\s\d")); // "Monday - 9 people": a dash, not a sign
    }
    true
}

fn decimal(c: char) -> Option<u32> {
    if !c.is_numeric() || !finds(c.encode_utf8(&mut [0; 4]), rx!(r"^\p{Nd}$")) {
        return None;
    }
    c.to_digit(10).or_else(|| c.nfkc().next()?.to_digit(10)).or_else(|| {
        // The digits of a script stand in a row, and every row begins at …0 or …6.
        let place = u32::from(c) % 16;
        Some(if place >= 6 && !finds(&char::from_u32(u32::from(c) - place)?.to_string(), rx!(r"^\p{Nd}$")) { place - 6 } else { place })
    })
}

/// The careful reading: every digit, letter group and sign by itself.
pub fn plainly(piece: &str) -> String {
    let c: Vec<char> = piece.chars().collect();
    let letter = |i: usize| c.get(i).is_some_and(|c| c.is_alphabetic());
    let digit = |i: usize| c.get(i).is_some_and(|&c| decimal(c).is_some());
    let (mut out, mut i): (Vec<String>, usize) = (Vec::new(), 0);
    while i < c.len() {
        let start = i;
        i += 1;
        if let Some(n) = decimal(c[start]).or_else(|| c[start].nfkc().next().filter(|_| "⁰¹²³⁴⁵⁶⁷⁸⁹".contains(c[start]))?.to_digit(10)) {
            out.push(ONES[n as usize].to_owned());
        } else if letter(start) {
            while letter(i) || c.get(i).is_some_and(|c| "'’".contains(*c)) && letter(i + 1) {
                i += 1;
            }
            out.push(c[start..i].iter().collect());
        } else if c[start] == '.' && c.get(i).is_some_and(|c| c.is_alphanumeric()) {
            out.push(if digit(i) { "point" } else { "dot" }.to_owned());
        } else if "-−".contains(c[start]) && digit(i) && !(start > 0 && c[start - 1].is_alphanumeric()) {
            out.push("minus".to_owned());
        } else if ".,;:!?".contains(c[start]) {
            if let (true, Some(last)) = (i == c.len(), out.last_mut()) {
                last.push(c[start]);
            }
        } else {
            out.push(sign(c[start]).to_owned());
        }
    }
    out.retain(|o| !o.is_empty());
    out.join(" ")
}

fn tidy(text: &str) -> String {
    let single = |text: &str| text.chars().filter(|c| *c != ' ').map(|c| c.to_uppercase().to_string()).collect::<Vec<_>>().join(" ");
    let mut t = replace(text, rx!(r"\x{E000}([A-Za-z ]+)\x{E001}"), |m| format!(" {} ", single(m.get(1))));
    debug_assert!(SPELL == '\u{E000}' && END == '\u{E001}');
    t = replace(&t, rx!(r"(?<![\w.])\d[\d,]*(?:\.\d+)?|\d+"), |m| format!(" {}{} ", number_words(m.all().trim_end_matches(',')), if m.all().ends_with(',') { "," } else { "" }));
    t = replace(&t, rx!(r"\b(dot|slash) ([a-z]{2,4})\b"), |m| if among(m.get(2), FILES) { format!("{} {}", m.get(1), single(m.get(2))) } else { m.all().to_owned() });
    t = replace(&t, rx!(r"(?<=[a-z]{2})\.(?=[a-z]{2,}\b)"), |_| " dot ".to_owned());
    t = replace(&t, rx!(r"[*_^~\\|<>=+%°#$€£¥₹¢×÷]"), |m| format!(" {} ", m.all().chars().next().map_or("", sign)));
    t = replace(&t, rx!(r"(?<=\w)/(?=\w)"), |_| " ".to_owned()).replace('/', " ");
    t = replace(&t, rx!(r"\s"), |_| " ".to_owned());
    t = replace(&t, rx!(r"\p{C}"), |_| String::new());
    t = replace(&t, rx!(r"\s+"), |_| " ".to_owned());
    t = replace(&t, rx!(r"\b([Tt]he)\s+the\b"), |m| m.get(1).to_owned());
    t = replace(&t, rx!(r"\s+([.,;:!?…])"), |m| m.get(1).to_owned());
    t = replace(&t, rx!(r"([.,;:!?])(?:\s*,)+"), |m| m.get(1).to_owned());
    replace(&t, rx!(r"([.!?])\.(?!\.)"), |m| m.get(1).to_owned()).trim().to_owned()
}

fn by_rule(text: &str, day_first: bool) -> String {
    static RULES: LazyLock<Rules> = LazyLock::new(Rules::new);
    tidy(&RULES.rewrite(&ours(text), day_first))
}

/// Is there anything to do? A digit, a sign, a short form with a full stop, capitals that may be a Roman number, a short day.
fn needs_work(text: &str) -> bool {
    finds(text, rx!(r#"[^A-Za-z\s,;:!?'’"“”().…—–-]|\b[A-Za-z]{1,6}\.(?=\s*\S)|\b[IVXL]{2,}\b|\b(?:War|[Cc]hapter|[Pp]art|[Aa]ct|[Vv]olume|[Pp]hase) I\b|\b"#, DAY, r"\b|\b(?:Mrs?|Ms|Dr|Prof|St|vs|etc)\b"))
}

/// `text` with every number, sign and short form written out. `day_first`: how to read 09/10 when the text itself does not show it.
pub fn speak_numbers(text: &str, day_first: bool) -> String {
    let mut t = replace(text, rx!(r#"(?<=[^\W\d])(["'”’)]?)\s+[-–−]{1,2}\s+(?=[^\W\d]|["'“‘(])"#), |m| format!("{} — ", m.get(1))); // a dash between words is a pause
    if !needs_work(&t) {
        return t;
    }
    if !t.is_ascii() {
        t = t.chars().map(|c| if c.is_ascii() { c } else { decimal(c).and_then(|n| char::from_digit(n, 10)).unwrap_or(c) }).collect();
    }
    if finds(&t, rx!(r"(?:^|\s)−\d")) && !finds(&t, rx!(r"\d\s−\s?\d")) {
        t = t.replace('−', "-");
    }
    let spoken = by_rule(&t, day_first);
    if proven(&t, &spoken) {
        return spoken;
    }
    // Something got lost. Keep the sentences that are proven, and look at the others piece by piece.
    let (mut sentences, mut last) = (Vec::new(), 0);
    for m in rx!(r"(?<=[.!?])\s+(?=\S)").find_iter(&t).map_while(Result::ok) {
        sentences.push(&t[last..m.start()]);
        last = m.end();
    }
    sentences.push(&t[last..]);
    if sentences.len() > 1 {
        return sentences.into_iter().map(|s| speak_numbers(s, day_first)).collect::<Vec<_>>().join(" ");
    }
    t.split_whitespace().map(|piece| {
        if !finds(piece, rx!(r#"[^A-Za-z\s,;:!?'"().]"#)) {
            return piece.to_owned();
        }
        let spoken = by_rule(piece, day_first);
        if proven(piece, &spoken) { spoken } else { plainly(piece) }
    }).collect::<Vec<_>>().join(" ")
}

/// Numbers, dates, money and codes as words, ready for the dictionary. What the user has marked, like [word](/sounds/), stays as it is.
pub fn speakable(text: &str, day_first: bool) -> String {
    let marked = rx!(r"\[[^\[\]]*\]\([^()]*\)");
    let part = |text: &str| {
        let inner = text.trim();
        if inner.is_empty() { text.to_owned() } else { text.replacen(inner, &speak_numbers(inner, day_first), 1) }
    };
    if !finds(text, marked) {
        return letter_a(text, &speak_numbers(text, day_first));
    }
    let (mut out, mut last) = (String::new(), 0);
    for m in marked.find_iter(text).map_while(Result::ok) {
        out += &part(&text[last..m.start()]);
        out += m.as_str();
        last = m.end();
    }
    out + &part(&text[last..])
}

/// Marks an A that belongs to a code, so that it is not read like the word in "a cat".
fn letter_a(written: &str, said: &str) -> String {
    if !finds(written, rx!(r"[A-Z\d]A|A[A-Z\d]|[a-z]\.[a-z]|\d ?a(?:m\b|\b)")) {
        return said.to_owned();
    }
    let marked = |_: &Found| "[A](/ˈA/)".to_owned();
    if finds(written, rx!(r"\bA\b")) {
        replace(said, rx!(r"\bA\b(?= [A-Z]\b)|(?<=\b[A-Z] )A\b|(?<=[a-z] )A\b(?![ ]\w)"), marked) // then only between other letters, or at the end of a part
    } else {
        replace(said, rx!(r"\bA\b(?! (?:half|quarter|third|hundred|thousand|million)\b)"), marked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_listener_decides_about_the_day_unless_the_text_does() {
        assert_eq!(speak_numbers("Due on 09/10/2026.", true), "Due on October ninth twenty twenty six.");
        assert_eq!(speak_numbers("Due on 09/10/2026.", false), "Due on September tenth twenty twenty six.");
        assert!(speak_numbers("From 28/02/2026 to 02/10/2026.", false).contains("October second"));
    }

    #[test]
    fn a_lost_number_is_noticed() {
        assert!(proven("Room 14 at 09:05", "Room fourteen at nine oh five"));
        assert!(!proven("Room 14 at 09:05", "Room at nine oh five"));
        assert!(!proven("It is -12 now", "It is twelve now"));
        assert_eq!(plainly("A-7x!"), "A seven x!");
        assert_eq!(speak_numbers("٣ cats", true), "three cats");
    }

    #[test]
    fn plain_text_and_marked_words_stay_as_they_are() {
        assert_eq!(speakable("Nothing to do here, is there?", true), "Nothing to do here, is there?");
        assert_eq!(speakable("[4](/fˈɔɹ/) of 5", true), "[4](/fˈɔɹ/) of five");
        assert_eq!(speakable("5 cats\nand a dog", true), "five cats and a dog");
    }
}
