//! Numbers, dates, money, codes, signs and short forms as words. After dizione by Muhammed Nazeem, Apache-2.0
//! (https://github.com/n4ze3m/dizione, commit 8cd889e), by way of src/svaranva/dizione/rules.py. Changed for SVARANVA:
//! written in Rust, and only what turns text into words. Both versions have to say the same, see tests/spoken.rs.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use fancy_regex::{Captures, Regex};
use unicode_normalization::{char::canonical_combining_class, UnicodeNormalization};

/// Letters to be named sit between these two.
pub const SPELL: char = '\u{E000}';
pub const END: char = '\u{E001}';
/// A dollar sign that closes a formula.
const FORMULA: &str = "\u{E004}";
/// Stands after the first value of a comparison: "67 > 66" is "sixty seven is greater than sixty six".
const IS: &str = "\u{E006}";
/// Stands for an angle bracket that encloses something. One byte, like the bracket, so that all places stay the same.
const ANGLE: &str = "\u{1}";

pub const ONES: [&str; 20] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen",
                              "sixteen", "seventeen", "eighteen", "nineteen"];
pub const TENS: [&str; 8] = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
pub const SCALES: [&str; 6] = ["thousand", "million", "billion", "trillion", "quadrillion", "quintillion"];
pub const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const MONTH: &str = "January|February|March|April|May|June|July|August|September|October|November|December|Jan|Feb|Mar|Apr|Jun|Jul|Aug|Sept|Sep|Oct|Nov|Dec";
const DAY: &str = "Monday|Tuesday|Wednesday|Thursday|Friday|Saturday|Sunday|Thurs|Thur|Tues|Mon|Tue|Wed|Thu|Fri|Sat|Sun";
const CODES: &str = "USD|EUR|GBP|JPY|INR|CHF|CAD|AUD|CNY";
const ZONES: &str = "ET|CT|MT|PT|EST|EDT|CST|CDT|MST|MDT|PST|PDT|GMT|UTC|BST|CET|CEST|IST|AEST|AEDT|JST";
const SIZES: &str = "XXXL|XXL|XXS|XL|XS|S|M|L";
const LENGTHS: &str = "mm|cm|km|m|ft|in|inch|inches|feet|foot|metres?|meters?|yards?|yd|px|pixels?";
const VERSIONED: &str = "version|ver|release|firmware|patch|kernel|build|python|node|nodejs|ios|ipados|macos|watchos|tvos|android|chrome|firefox|safari|java|php|ruby|rust|swift|kotlin|golang|django|rails|react|angular|vue|docker|kubernetes|ubuntu|debian|fedora|windows|linux|postgres|postgresql|mysql|redis|numpy|pytorch|tensorflow|cuda|xcode|gcc|clang|unity|minecraft|typescript|bluetooth|usb|hdmi|opengl|vulkan|directx|upgrade[ds]?|update[ds]?|downgrade[ds]?";
const HALF_DAY: &str = r"(?:\s?([AaPp])\.[Mm]\.?|\s?([AaPp])[Mm]\b)";
const CLOCK: &str = r"\d{1,2}:[0-5]\d(?:\s?[AaPp]\.?[Mm]\.?)?|\b\d{1,2}\s?[AaPp]\.?[Mm]\.?";
const SIGN: &str = r"[<>+*/^≤≥≠≈×÷±]";
const SPACED_SIGN: &str = r" [<>+*≤≥≠≈×÷±] ";
const NO_PHRASE: &str = r"(?![\w'’-]|\s+(?!(?:and|or|then|if|when|where|while|for|is|are|was|but|so|in|to)\b)[A-Za-z])";

const CLAUSE_OPENERS: &str = "if elif while when whenever where whether that because since as and or but so then think thinks thought know knows say says said suppose assume means implies hence thus therefore although though unless until once else also clearly obviously indeed here now again first next finally similarly otherwise however moreover";
const STARTERS: &str = "the he she it i we they this that there but and in on at a an if when what why how who my our you then so now after before however";
const YEAR_CONTEXT: &str = "in since by from until till before after during around circa of year early late mid summer winter spring fall autumn class";
pub const CARDINAL_AFTER: &str = "war chapter part book volume act scene section phase type class level stage title article appendix world";
pub const LABELLED: &str = "plan vitamin grade type option class section part team group exhibit appendix point model series hepatitis level";
const PHONE_WORDS: &str = "call dial ring phone telephone tel mobile cell fax hotline text sms whatsapp";
const PHONE_LINKS: &str = "to on at or us me him her them back";
const PIN_WORDS: &str = "code pin extension ext passcode password zip postcode cvv cvc otp";
const STRONG_WORDS: &str = "number id reference ref serial account tracking booking confirmation";
const WEAK_WORDS: &str = "order ticket invoice case claim policy receipt transaction parcel shipment container payment reservation membership customer batch lot item job issue bug request";
const LINK_WORDS: &str = "is was are were ends ending in with starts starting begins beginning";
const NOT_COUNTED: &str = "is was has does goes ships arrives departs leaves shows needs blocks remains includes contains says reads starts ends closes opens runs takes comes this his its us as yes plus minus less";
const NUMBERED: &str = "ref reference serial account order invoice tracking part model phone tel fax id room flight case ticket policy licence license booking customer vat tax reg registration";
const DATE_BEFORE: &str = "on dated due until till by since from before after for shipped delivered arriving arrives arrive arrived expires expired ends ending starts starting begins beginning monday tuesday wednesday thursday friday saturday sunday mon tue tues wed thu thur thurs fri sat sun";
const RATIO_WORDS: &str = "ratio ratios scale odds aspect mix split proportion";
const DURATION_WORDS: &str = "lasted took duration runtime recording video clip track lap pace length long";
const CLOCK_WORDS: &str = "window slot open opens opening hours shift session served service available booked appointment delivery arrive arrives arriving";
const CAPITAL_WORDS: &str = "IN ON AT TO OF BY OR IS AS IF NO SO WE HE MY ME DO GO UP AN AM PM BE IT US THE AND FOR BUT NOT ALL";
const SHORT_WORDS: &str = "my to in on of go up no do me we us it is at by be so or an as if he hi ok";

pub fn among(word: &str, list: &str) -> bool {
    !word.is_empty() && list.split(' ').any(|w| w == word)
}

/// A pattern that is prepared when it is first needed.
macro_rules! rx {
    ($($part:expr),+ $(,)?) => {{
        static PATTERN: std::sync::LazyLock<fancy_regex::Regex> = std::sync::LazyLock::new(|| crate::rules::pattern(&[$(&$part as &str),+].concat()));
        &*PATTERN
    }};
}
pub(crate) use rx;

pub fn pattern(text: &str) -> Regex {
    Regex::new(text).unwrap_or_else(|problem| panic!("{problem}: {text}"))
}

/// One place that a pattern has found.
pub struct Found<'a, 't> {
    pub text: &'t str,
    captures: &'a Captures<'t, str>,
}

impl<'t> Found<'_, 't> {
    pub fn get(&self, group: usize) -> &'t str {
        self.captures.get(group).map_or("", |m| m.as_str())
    }
    pub fn has(&self, group: usize) -> bool {
        self.captures.get(group).is_some()
    }
    pub fn name(&self, group: &str) -> &'t str {
        self.captures.name(group).map_or("", |m| m.as_str())
    }
    fn named(&self, group: &str) -> bool {
        self.captures.name(group).is_some()
    }
    pub fn all(&self) -> &'t str {
        self.get(0)
    }
    pub fn start(&self) -> usize {
        self.captures.get(0).map_or(0, |m| m.start())
    }
    pub fn end(&self) -> usize {
        self.captures.get(0).map_or(0, |m| m.end())
    }
    pub fn before(&self) -> &'t str {
        &self.text[..self.start()]
    }
    pub fn after(&self) -> &'t str {
        &self.text[self.end()..]
    }
}

pub fn replace(text: &str, pattern: &Regex, mut change: impl FnMut(&Found) -> String) -> String {
    let (mut out, mut last) = (String::with_capacity(text.len() + 16), 0);
    for captures in pattern.captures_iter(text).map_while(Result::ok) {
        let found = Found { text, captures: &captures };
        out.push_str(&text[last..found.start()]);
        out.push_str(&change(&found));
        last = found.end();
    }
    out.push_str(&text[last..]);
    out
}

pub fn finds(text: &str, pattern: &Regex) -> bool {
    pattern.is_match(text).unwrap_or(false)
}

fn all<'t>(text: &'t str, pattern: &Regex) -> Vec<&'t str> {
    pattern.find_iter(text).map_while(Result::ok).map(|m| m.as_str()).collect()
}

/// The last `count` characters.
fn tail(text: &str, count: usize) -> &str {
    &text[text.char_indices().rev().nth(count.max(1) - 1).map_or(0, |(i, _)| i)..]
}

/// The ASCII letters at the start of `text`, after white space.
fn first_word(text: &str) -> &str {
    let text = text.trim_start();
    &text[..text.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(text.len())]
}

/// Does a new sentence start here?
fn opens_sentence(text: &str) -> bool {
    let text = text.trim_start();
    let word = &text[..text.find(|c: char| !c.is_ascii_alphabetic() && c != '\'').unwrap_or(text.len())];
    text.starts_with(char::is_uppercase) && among(&word.to_lowercase(), STARTERS)
}

// --- numbers as words ----------------------------------------------------------------------------------------------------

pub fn int(text: &str) -> u128 {
    text.bytes().filter(u8::is_ascii_digit).fold(0u128, |n, d| n.saturating_mul(10).saturating_add((d - b'0').into()))
}

pub fn cardinal(n: u128) -> String {
    let small = |n: u128| ONES[n as usize].to_owned();
    match n {
        0..20 => small(n),
        20..100 if n % 10 == 0 => TENS[n as usize / 10 - 2].to_owned(),
        20..100 => format!("{} {}", TENS[n as usize / 10 - 2], small(n % 10)),
        100..1000 if n % 100 == 0 => format!("{} hundred", small(n / 100)),
        100..1000 => format!("{} hundred {}", small(n / 100), cardinal(n % 100)),
        _ if n >= 1000u128.pow(7) => digits(&n.to_string()),
        _ => {
            let (mut parts, mut rest) = (Vec::new(), n);
            for power in (1..=SCALES.len()).rev() {
                let size = 1000u128.pow(power as u32);
                if rest >= size {
                    parts.push(format!("{} {}", cardinal(rest / size), SCALES[power - 1]));
                    rest %= size;
                }
            }
            if rest > 0 {
                parts.push(cardinal(rest));
            }
            parts.join(" ")
        }
    }
}

/// A row of digits as one number. A very long one is read digit by digit.
pub fn count(text: &str) -> String {
    let text = text.trim_start_matches('0');
    if text.len() > 21 { digits(text) } else { cardinal(int(text)) }
}

pub fn ordinal(n: u128) -> String {
    let words = cardinal(n);
    let (head, last) = words.rsplit_once(' ').map_or(("", words.as_str()), |(h, l)| (h, l));
    let last = match last {
        "one" => "first".to_owned(),
        "two" => "second".to_owned(),
        "three" => "third".to_owned(),
        "five" => "fifth".to_owned(),
        "eight" => "eighth".to_owned(),
        "nine" => "ninth".to_owned(),
        "twelve" => "twelfth".to_owned(),
        _ => last.strip_suffix('y').map_or(format!("{last}th"), |l| format!("{l}ieth")),
    };
    if head.is_empty() { last } else { format!("{head} {last}") }
}

pub fn digits(text: &str) -> String {
    digits_with(text, "zero")
}

fn digits_with(text: &str, zero: &str) -> String {
    text.bytes().filter(u8::is_ascii_digit).map(|d| if d == b'0' { zero } else { ONES[(d - b'0') as usize] }).collect::<Vec<_>>().join(" ")
}

/// 1984, 1905, 1900, 2005, 2026.
pub fn year(n: u128) -> String {
    let (high, low) = (n / 100, n % 100);
    match low {
        _ if !(1000..=2999).contains(&n) => cardinal(n),
        0 if high % 10 == 0 => cardinal(n),
        0 => format!("{} hundred", cardinal(high)),
        1..10 if high == 20 => format!("two thousand {}", cardinal(low)),
        1..10 => format!("{} oh {}", cardinal(high), cardinal(low)),
        _ => format!("{} {}", cardinal(high), cardinal(low)),
    }
}

/// Two digits at a time, as in model numbers: 4070, 9001, 720.
fn pairs(n: u128) -> String {
    let (high, low) = (n / 100, n % 100);
    match low {
        _ if !(100..=9999).contains(&n) => cardinal(n),
        0 if high < 10 || high % 10 == 0 => cardinal(n),
        0 => format!("{} hundred", cardinal(high)),
        1..10 => format!("{} oh {}", cardinal(high), cardinal(low)),
        _ => format!("{} {}", cardinal(high), cardinal(low)),
    }
}

/// An unsigned number as written: 1,234 or 3.14 or 007.
pub fn number_words(text: &str) -> String {
    let text = text.replace(',', "");
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    if !fraction.is_empty() {
        format!("{} point {}", if whole.is_empty() { String::new() } else { count(whole) }, digits(fraction))
    } else if whole.len() > 1 && whole.starts_with('0') || whole.len() > 18 {
        digits(whole)
    } else {
        count(whole)
    }
}

fn duration(parts: [u128; 3]) -> String {
    let said: Vec<String> = parts.into_iter().zip(["hour", "minute", "second"]).filter(|p| p.0 > 0).map(|(n, name)| format!("{} {name}{}", cardinal(n), if n == 1 { "" } else { "s" })).collect();
    match said.split_last() {
        None => "zero seconds".to_owned(),
        Some((last, [])) => last.clone(),
        Some((last, head)) => format!("{} and {last}", head.join(", ")),
    }
}

/// "nineteen ninety" -> "nineteen nineties"
pub fn plural(words: &str) -> String {
    words.strip_suffix('y').map_or(format!("{words}s"), |w| format!("{w}ies"))
}

/// "three quarters", "one half"; after a whole number "a half", "an eighth".
pub fn fraction_words(top: u128, bottom: u128, article: bool) -> String {
    let (one, many) = match bottom {
        2 => ("half".to_owned(), "halves".to_owned()),
        4 => ("quarter".to_owned(), "quarters".to_owned()),
        _ => (ordinal(bottom), ordinal(bottom) + "s"),
    };
    match (top, article) {
        (1, true) => format!("{} {one}", if one.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" }),
        (1, false) => format!("one {one}"),
        _ => format!("{} {many}", cardinal(top)),
    }
}

fn version_part(part: &str) -> String {
    if part.len() > 2 { digits(part) } else { number_words(part) }
}

fn minor(part: &str) -> String {
    if part.starts_with('0') { digits_with(part, "oh") } else { count(part) }
}

/// A number in a code that is said as a number: one or two digits, or a round one.
fn short_number(text: &str) -> bool {
    !text.starts_with('0') && (text.len() <= 2 || text[1..].bytes().all(|b| b == b'0'))
}

pub fn spelled(letters: &str) -> String {
    format!("{SPELL}{letters}{END}")
}

/// The last words before a place in the same clause, in lower case.
fn words_before(text: &str, count: usize) -> Vec<String> {
    let near = tail(text, 80);
    let end = rx!(r#"[.!?;…]\s|[()"]"#).find_iter(near).map_while(Result::ok).last().map_or(0, |m| m.end());
    let words: Vec<String> = near[end..].split(|c: char| !c.is_ascii_alphabetic()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect();
    words[words.len().saturating_sub(count)..].to_vec()
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Phone,
    Pin,
    Strong,
    Weak,
    Enter,
}

/// What the words before a number say it is.
fn identifier(text: &str) -> Option<Kind> {
    let words = words_before(text, 4);
    let last = words.last()?;
    let near = &words[words.len().saturating_sub(3)..words.len() - 1];
    if among(last, PHONE_WORDS) || among(last, PHONE_LINKS) && near.iter().any(|w| among(w, PHONE_WORDS)) {
        return Some(Kind::Phone);
    }
    let named = words.iter().skip(1).rev().find(|w| !among(w, LINK_WORDS)).unwrap_or(&words[0]);
    [(Kind::Phone, PHONE_WORDS), (Kind::Pin, PIN_WORDS), (Kind::Strong, STRONG_WORDS), (Kind::Weak, WEAK_WORDS)].into_iter().find(|(_, group)| among(named, group)).map(|k| k.0)
        .or((last == "enter").then_some(Kind::Enter))
}

/// "1,5" before a unit is one number, "1,250" is left as it is.
fn decimal_comma(text: &str) -> String {
    match text.split_once(',') {
        Some((a, b)) if !a.contains('.') && (1..=2).contains(&b.len()) && b.bytes().all(|c| c.is_ascii_digit()) => format!("{a}.{b}"),
        _ => text.to_owned(),
    }
}

fn address_digits(text: &str) -> String {
    match text.len() {
        1 => count(text),
        2 if !text.starts_with('0') => count(text),
        4 if (1900..=2099).contains(&int(text)) => year(int(text)),
        _ => digits(text),
    }
}

/// Names of a currency: one, many, one hundredth, many hundredths.
pub fn currency(sign: &str) -> [&'static str; 4] {
    match sign {
        "£" | "GBP" => ["pound", "pounds", "penny", "pence"],
        "€" | "EUR" => ["euro", "euros", "cent", "cents"],
        "¥" | "JPY" => ["yen", "yen", "", ""],
        "₹" | "INR" => ["rupee", "rupees", "paisa", "paise"],
        "CHF" => ["Swiss franc", "Swiss francs", "centime", "centimes"],
        "CAD" => ["Canadian dollar", "Canadian dollars", "cent", "cents"],
        "AUD" => ["Australian dollar", "Australian dollars", "cent", "cents"],
        "CNY" => ["yuan", "yuan", "", ""],
        _ => ["dollar", "dollars", "cent", "cents"],
    }
}

pub fn scale(letter: &str) -> String {
    match letter.to_lowercase().as_str() {
        "k" => "thousand",
        "m" => "million",
        "b" | "bn" => "billion",
        "t" => "trillion",
        other => return other.to_owned(),
    }.to_owned()
}

fn month_number(name: &str) -> usize {
    let short = name.to_lowercase();
    MONTHS.iter().position(|m| m.to_lowercase()[..3] == short[..3]).unwrap_or(0) + 1
}

fn amount(sign: &str, whole: &str, fraction: &str, size: &str) -> String {
    let [one, many, cent, cents] = currency(sign);
    let full = if fraction.is_empty() { whole.to_owned() } else { format!("{whole}.{fraction}") };
    if !size.is_empty() {
        return format!("{} {} {many}", number_words(&full), scale(size));
    }
    if !fraction.is_empty() && (fraction.len() > 2 || cent.is_empty()) {
        return format!("{} {many}", number_words(&full));
    }
    let change = int(&format!("{fraction:0<2}"));
    let mut parts = Vec::new();
    if int(whole) > 0 || change == 0 {
        parts.push(format!("{} {}", count(whole), if int(whole) == 1 { one } else { many }));
    }
    if change > 0 && !cent.is_empty() {
        parts.push(format!("{} {}", cardinal(change), if change == 1 { cent } else { cents }));
    }
    parts.join(" and ")
}

fn money(m: &Found) -> String {
    let whole = m.name("whole").replace([',', ' '], "");
    let minus = m.named("minus") || m.named("inner");
    format!(" {}{} ", if minus { "minus " } else { "" }, amount(m.name("symbol"), &whole, m.name("fraction"), m.name("scale")))
}

/// 1.299,50 -> 1,299.50. Four groups that could be an internet address are left alone.
fn continental(m: &Found) -> String {
    let groups: Vec<&str> = m.get(1).split('.').collect();
    if groups.len() == 4 && groups.iter().all(|g| int(g) <= 255) { m.all().to_owned() } else { format!("{}.{}", groups.join(","), m.get(2)) }
}

/// "AM" or "PM" as letters. The full stop of "p.m." only stays if a new sentence follows.
fn half_day(m: &Found, dotted: &str, plain: &str) -> String {
    if dotted.is_empty() && plain.is_empty() {
        return String::new();
    }
    let closes = !dotted.is_empty() && m.all().ends_with('.') && (m.after().trim_start().is_empty() || opens_sentence(m.after()));
    format!("{SPELL}{}M{END}{} ", format!("{dotted}{plain}").to_uppercase(), if closes { " ." } else { "" })
}

fn time(m: &Found) -> String {
    let (hour, minute) = (int(m.get(1)), int(m.get(2)));
    let half = m.has(4) || m.has(5);
    let before = words_before(m.before(), 3);
    if m.has(3) && !half && before.last().is_none_or(|w| w != "at") {
        return format!(" {} ", duration([hour, minute, int(m.get(3))]));
    }
    let oh = if minute < 10 { "oh " } else { "" };
    if hour > 24 && !m.has(3) && !half {
        if before.iter().any(|w| among(w, DURATION_WORDS)) || among(&first_word(m.after()).to_lowercase(), DURATION_WORDS) {
            return format!(" {} ", duration([0, hour, minute]));
        }
        return format!(" {} {oh}{} ", cardinal(hour), cardinal(minute));
    }
    if hour > 24 {
        return m.all().to_owned();
    }
    let mut words = cardinal(hour);
    if minute > 0 {
        words += &format!(" {oh}{}", cardinal(minute));
    } else if !half {
        match hour {
            0 => words = "midnight".to_owned(),
            1..=12 => words += " o'clock",
            _ => words += " hundred",
        }
    }
    if m.has(3) {
        let second = int(m.get(3));
        words += &format!(" and {} second{}", cardinal(second), if second == 1 { "" } else { "s" });
    }
    format!(" {words} {}", half_day(m, m.get(4), m.get(5)))
}

/// 16:9, 3:1. Two digits after the colon are a time unless the words say "ratio".
fn ratio(m: &Found) -> String {
    let (first, second) = (m.get(1), m.get(2));
    let clock = first.len() <= 2 && second.len() == 2 && second.as_bytes()[0] < b'6';
    if clock && !words_before(m.before(), 3).iter().any(|w| among(w, RATIO_WORDS)) && !among(&first_word(m.after()).to_lowercase(), RATIO_WORDS) {
        return m.all().to_owned();
    }
    format!(" {} to {} ", number_words(first), number_words(second))
}

fn date(month: u128, day: u128, year_text: &str, the: bool) -> Option<String> {
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let (name, day) = (MONTHS[month as usize - 1], ordinal(day));
    let mut words = if the { format!("the {day} of {name}") } else { format!("{name} {day}") };
    if !year_text.is_empty() {
        let n = int(year_text);
        words += &if year_text.len() == 4 { format!(" {}", year(n)) } else { format!(" {}{}", if n < 10 { "oh " } else { "" }, cardinal(n)) };
    }
    Some(format!(" {words} "))
}

fn iso_date(m: &Found) -> String {
    date(int(m.get(2)), int(m.get(3)), m.get(1), false).unwrap_or(m.all().to_owned())
}

/// Dates with full stops put the day first.
fn dot_date(m: &Found) -> String {
    let (mut day, mut month) = (int(m.get(1)), int(m.get(2)));
    if month > 12 && day <= 12 {
        (day, month) = (month, day);
    }
    date(month, day, m.get(3), false).unwrap_or(m.all().to_owned())
}

/// "22 February", "5 Jan. 2026"
fn day_month(m: &Found) -> String {
    match date(month_number(m.get(2)) as u128, int(m.get(1)), m.get(4), true) {
        Some(said) => said + if m.has(3) && MONTHS.contains(&m.get(2)) { ". " } else { "" },
        None => m.all().to_owned(),
    }
}

/// "3-17 November" and "November 3-17"
fn days_of_month(m: &Found) -> String {
    let month_first = m.get(1).starts_with(|c: char| c.is_alphabetic());
    let (month, first, second) = if month_first { (m.get(1), m.get(2), m.get(3)) } else { (m.get(3), m.get(1), m.get(2)) };
    let (first, second) = (int(first), int(second));
    if !(1..=31).contains(&first) || !(1..=31).contains(&second) {
        return m.all().to_owned();
    }
    let (name, first, second) = (MONTHS[month_number(month) - 1], ordinal(first), ordinal(second));
    let words = if month_first { format!("{name} {first} to {second}") } else { format!("the {first} to the {second} of {name}") };
    format!(" {words}{} ", if m.has(4) { format!(" {}", year(int(m.get(4)))) } else { String::new() })
}

fn mixed_fraction(m: &Found) -> String {
    let (top, bottom) = (int(m.get(2)), int(m.get(3)));
    if top == 0 || top >= bottom { m.all().to_owned() } else { format!(" {} and {} ", number_words(m.get(1)), fraction_words(top, bottom, true)) }
}

/// "½" and "1½"
fn vulgar(m: &Found) -> String {
    let plain: String = m.get(2).nfkc().collect();
    let (top, bottom) = plain.split_once('⁄').map_or((0, 0), |(a, b)| (int(a), int(b)));
    if m.has(1) { format!(" {} and {} ", count(m.get(1)), fraction_words(top, bottom, true)) } else { format!(" {top}/{bottom} ") }
}

fn phone(m: &Found, groups: usize) -> String {
    let said: Vec<String> = (1..=groups).map(|i| m.get(i)).filter(|g| !g.is_empty()).map(|g| if g == "800" { "eight hundred".to_owned() } else { digits_with(g, "oh") }).collect();
    format!(" {} ", said.join(", "))
}

/// True when a plural noun follows a number: then it is an amount, not a reference.
fn counted(after: &str) -> bool {
    let word = first_word(after).to_lowercase();
    ["people", "men", "women", "children", "feet", "miles"].contains(&word.as_str()) || word.len() > 3 && word.ends_with('s') && !word.ends_with("ss") && !among(&word, NOT_COUNTED)
}

fn number(m: &Found) -> String {
    let value = m.all();
    let whole = !value.contains(['.', ',']) && !value.starts_with('0');
    if whole && value.len() > 2 {
        let kind = identifier(m.before());
        let limit = match kind {
            Some(Kind::Phone | Kind::Pin) => 3,
            Some(Kind::Strong | Kind::Enter) => 4,
            Some(Kind::Weak) => 5,
            None => 7,
        };
        if value.len() >= limit && !(kind.is_none() && value.ends_with("000")) && !(kind == Some(Kind::Enter) && value.len() == 4 && (1900..=2099).contains(&int(value)))
            && !(matches!(kind, None | Some(Kind::Phone | Kind::Weak)) && counted(m.after())) {
            return format!(" {} ", digits_with(value, if kind == Some(Kind::Phone) { "oh" } else { "zero" }));
        }
    }
    if whole && value.len() == 4 {
        let n = int(value);
        let last = tail(m.before(), 24).split(|c: char| !c.is_ascii_alphabetic()).filter(|w| !w.is_empty()).next_back().unwrap_or("").to_lowercase();
        let next = first_word(m.after()).to_lowercase();
        let several = next.len() > 1 && next.ends_with('s') && !next.ends_with("ss") || ["people", "men", "women", "children", "feet", "miles"].iter().any(|w| next.ends_with(w));
        let dated = among(&last, YEAR_CONTEXT) || last.len() >= 3 && MONTHS.iter().any(|name| name.to_lowercase()[..3] == last[..3]);
        if let Ok(Some(model)) = rx!(r"(?<![A-Za-z])([A-Z]{2,5}) $").captures(tail(m.before(), 7)) {
            if !among(&model[1], CAPITAL_WORDS) && !several {
                return format!(" {} ", pairs(n));
            }
        }
        if (1100..=1999).contains(&n) || (2000..=2099).contains(&n) && (dated || !several) {
            return format!(" {} ", year(n));
        }
    }
    format!(" {} ", number_words(value))
}

// --- codes and reference numbers -------------------------------------------------------------------------------------------

/// Letters and digits in turn.
fn runs(text: &str) -> Vec<&str> {
    all(text, rx!(r"[A-Za-z]+|\d+"))
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

fn is_capitals(text: &str) -> bool {
    text.contains(|c: char| c.is_uppercase()) && !text.contains(|c: char| c.is_lowercase())
}

/// The letters are named, the digits read one by one.
fn letters_and_digits(group: &str, zero: &str) -> String {
    runs(group).into_iter().map(|r| if is_number(r) { digits_with(r, zero) } else { spelled(r) }).collect::<Vec<_>>().join(" ")
}

/// Groups of digits with a short break between them. Small numbers stay numbers: 9-1-1.
fn digit_groups(groups: &[&str], zero: &str) -> String {
    let small = groups.iter().all(|g| short_number(g) && g.len() <= 2);
    groups.iter().map(|g| if small { count(g) } else { digits_with(g, zero) }).collect::<Vec<_>>().join(" , ")
}

fn code_words(groups: &[&str], m: &Found) -> Option<String> {
    let token = groups.concat();
    if !token.contains(|c: char| c.is_ascii_digit()) {
        return None; // well-known, Wi-Fi
    }
    let kinds: Vec<char> = groups.iter().map(|g| if is_number(g) { 'd' } else if g.contains(|c: char| c.is_ascii_digit()) { 'm' } else if is_capitals(g) { 'u' } else { 'l' }).collect();
    if kinds.iter().all(|&k| k == 'd') {
        if groups.len() == 2 {
            let years = groups.iter().all(|g| g.len() == 4 && (1000..=2100).contains(&int(g)));
            let zero = groups.iter().any(|g| g.len() > 1 && g.starts_with('0'));
            let long = groups.iter().all(|g| g.len() >= 4) && !years;
            if !(m.has(1) || zero || long || matches!(identifier(m.before()), Some(Kind::Strong | Kind::Pin))) {
                return None; // 10-15 and 2019-2021 are ranges
            }
        }
        return Some(digit_groups(groups, "zero"));
    }
    if groups.len() == 2 && kinds[1] == 'd' && "ul".contains(kinds[0]) {
        let (letters, number) = (groups[0], groups[1]);
        if kinds[0] == 'l' && letters.len() > 1 || letters.len() > 2 {
            return None; // pre-2020, COVID-19, SAVE-20
        }
        return Some(if short_number(number) { format!("{} {}", spelled(letters), count(number)) } else { format!("{} , {}", spelled(letters), digits(number)) });
    }
    if groups.len() == 2 && kinds[0] == 'd' && (kinds[1] == 'l' || groups[1].len() == 1 || finds(groups[1], rx!(r"^\d+[A-Za-z]+$"))) {
        return None; // 5-year, 3-D, 5-10MB
    }
    if kinds.iter().zip(groups).any(|(&k, g)| k == 'l' && g.len() > 2 || k == 'm' && finds(g, rx!(r"^\d+(?:s|st|nd|rd|th)$"))) {
        return None; // 20-year-old, F-16s
    }
    if !token.contains(|c: char| c.is_ascii_uppercase()) && kinds.iter().any(|k| "lm".contains(*k)) {
        return None; // 3-in-1, 50s-60s
    }
    Some(kinds.iter().zip(groups).map(|(&k, g)| match k {
        'd' => digits(g),
        'm' => letters_and_digits(g, "zero"),
        _ if g.len() > 3 => (*g).to_owned(),
        _ => spelled(g),
    }).collect::<Vec<_>>().join(" , "))
}

/// AB-4471-Z, 91-220-0017, #A7-4419
fn code(m: &Found) -> String {
    let groups: Vec<&str> = m.get(2).split('-').collect();
    match code_words(&groups, m) {
        Some(words) => format!("{}{words} ", if m.has(1) { " number " } else { " " }),
        None => m.all().to_owned(),
    }
}

/// B12, 14C, X7K, PS5. A single letter is always named; it is never the article "a".
fn glued(m: &Found) -> String {
    let said: Vec<String> = runs(m.all()).into_iter().map(|r| if !is_number(r) { if r.len() < 3 { spelled(r) } else { r.to_owned() } } else if short_number(r) { count(r) } else { digits(r) }).collect();
    format!(" {} ", said.join(" "))
}

fn compared(m: &Found, words: &str) -> String {
    let marked = m.all().starts_with(IS) || m.before().trim_end_matches(' ').ends_with(IS);
    format!(" {}{words} ", if marked { "is " } else { "" })
}

/// `text` with the angle brackets that enclose something replaced by a mark, the inner ones first.
fn without_angles(text: &str) -> String {
    let angles = rx!(r"(?<![\w)\x{E001}\x{E006}])<[A-Za-z0-9/!?][^<>(){}+*;|\n]*>|(?<=[\w\x{E001}\x{E006}])<[^<>(){}+*;|\n]{1,80}>(?![\w$])|</?[A-Za-z][\w-]+/?>");
    let mut text = text.to_owned();
    while text.contains('<') && text.contains('>') {
        let marked = replace(&text, angles, |m| format!("{ANGLE}{}{ANGLE}", &m.all()[1..m.all().len() - 1]));
        if marked == text {
            break;
        }
        text = marked;
    }
    text
}

/// Mark the letters that stand for something, to be named: "a=10", "b>a", "(k)".
fn named_letters(text: &str) -> String {
    static PLACES: LazyLock<Vec<Regex>> = LazyLock::new(|| {
        let maybe = format!("{IS}?");
        [
            [r"(?<![\w'’.-])(?P<letter>[Aakur])(?=", &maybe, r"\s?[<>!=]?=)"].concat(),
            [r"[<>!=]?=\s?(?P<letter>[Aakur])", NO_PHRASE].concat(),
            [r"(?<![\w'’.-])(?P<letter>[Aakur])(?=", &maybe, SIGN, r"(?:[\w($]|\.\d))"].concat(),
            [r"(?<=[\w)", IS, "]", SIGN, r")(?<![Ww]/)(?P<letter>[Aakur])(?![\w'’-])"].concat(),
            [r"(?<![\w'’.-])(?P<letter>[Aakur])(?=", &maybe, SPACED_SIGN, r"(?:[A-Za-z]|\d[\d.,]*)(?![\w'’]))"].concat(),
            [r"(?<![\w'’.])(?:[A-Za-z]|\d[\d.,]*)", &maybe, SPACED_SIGN, r"(?P<letter>[Aakur])", NO_PHRASE].concat(),
            r"(?<=\()(?P<letter>[Aakur])(?=\)|, )".to_owned(),
            r"(?<=, )(?P<letter>[Aakur])(?=\))".to_owned(),
            r"(?:(?<=\s)|^)(?P<letter>[akur])(?=\)\s)".to_owned(),
        ].iter().map(|p| pattern(p)).collect()
    });
    if !text.contains(|c| "=<>+*/^()≤≥≠≈×÷±".contains(c)) {
        return text.to_owned();
    }
    let plain = without_angles(text);
    let places: HashSet<usize> = PLACES.iter().flat_map(|p| p.captures_iter(&plain).map_while(Result::ok).filter_map(|c| c.name("letter").map(|m| m.start())).collect::<Vec<_>>()).collect();
    text.char_indices().map(|(i, c)| if places.contains(&i) { spelled(&c.to_uppercase().to_string()) } else { c.to_string() }).collect()
}

/// Put the mark for "is" after the first value of each comparison between two values.
fn mark_comparisons(text: &str) -> String {
    let plain = without_angles(text);
    replace(text, rx!(r"(?P<gap>[ \t]?)(?P<sign>>=|<=|!=|[<>≥≤≠])(?P=gap)"), |m| {
        let same = m.all().to_owned();
        let (before, after) = (&plain[..m.start()], &plain[m.end()..]);
        let sign = m.name("sign");
        let value = rx!(r"(?:(?<![\w.,])\d[\d.,]*%?|(?<![\w'’.-])[A-Za-z]|[)\]])$").find(before).ok().flatten();
        let (Some(value), true) = (value, finds(after, rx!(r"^(?:[-+]?[$£€¥₹]?\d[\d.,]*%?(?!\w)|\.\d|[A-Za-z](?![\w'’])|[(\[])"))) else { return same };
        if !plain[m.start() + m.name("gap").len()..].starts_with(&sign[..sign.chars().next().map_or(0, char::len_utf8)]) {
            return same;
        }
        let mut start = value.start();
        if [")", "]"].contains(&value.as_str()) {
            let mut depth = 0;
            let opening = before.bytes().enumerate().take(start + 1).rev().find(|&(_, b)| {
                depth += i32::from(b")]".contains(&b)) - i32::from(b"([".contains(&b));
                depth == 0
            });
            start = opening.map_or(0, |o| before[..o.0].trim_end_matches(|c: char| c.is_alphanumeric() || c == '_' || c == '.').len());
        }
        let near = before[..start].trim_end();
        let word = &near[near.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '\'').len()..];
        if !word.is_empty() && !among(&word.to_lowercase(), CLAUSE_OPENERS) { same } else { format!("{IS}{same}") }
    })
}

/// "b>a", "x<5", "p<.05": the words for "<" and ">" written with no spaces.
fn joined_comparisons(text: &str) -> String {
    let plain = without_angles(text);
    replace(text, rx!(r"(?<=[\w)\x{E001}\x{E006}])[<>](?=[\w(\x{E000}]|\.\d| minus \d)"), |m| {
        let (before, after) = (m.before().trim_end_matches(IS), m.after());
        let bracket = !plain[m.start()..].starts_with(m.all());
        let figures = finds(before, rx!(r"(?<![\w.,])\d[\d.,]*%?$")) || finds(after, rx!(r"^(?:\d[\d.,]*%?(?!\w)|\.\d| minus \d)"));
        let letters = || finds(before, rx!(r"(?:(?<![\w'’.])[A-Za-z]|[)\x{E001}])$")) && finds(after, rx!(r"^(?:[A-Za-z](?![\w'’])|[(\x{E000}])"));
        if bracket || !(figures || letters()) { m.all().to_owned() } else { compared(m, if m.all() == "<" { "less than" } else { "greater than" }) }
    })
}

/// An accented Latin letter without its accent. Other characters are left alone.
fn plain_letter(c: char) -> String {
    let form = match c {
        'ß' => "ss",
        'æ' => "ae",
        'Æ' => "Ae",
        'œ' => "oe",
        'Œ' => "Oe",
        'ø' => "o",
        'Ø' => "O",
        'đ' => "d",
        'ł' => "l",
        'Ł' => "L",
        _ => "",
    };
    if c.is_ascii() || !c.is_alphabetic() {
        return c.to_string();
    }
    if !form.is_empty() {
        return form.to_owned();
    }
    let base: String = c.nfkd().filter(|&c| canonical_combining_class(c) == 0).collect();
    if !base.is_empty() && base.bytes().all(|b| b.is_ascii_alphabetic()) { base } else { c.to_string() }
}

/// Words whose accent is the only sign of how they are read keep it. The file of extra words knows them.
fn plain_letters(text: &str) -> String {
    let kept: Vec<(usize, usize)> = rx!(r"(?i)\b(?:résumé|resumé|exposé|rosé|pâté|maté|saké|lamé)s?\b").find_iter(text).map_while(Result::ok).map(|m| (m.start(), m.end())).collect();
    text.char_indices().map(|(i, c)| if kept.iter().any(|k| (k.0..k.1).contains(&i)) { c.to_string() } else { plain_letter(c) }).collect()
}

/// Which order of day and month the text itself shows.
#[derive(Clone, Copy)]
struct Order {
    day_first: bool,
    dated: bool,
}

pub struct Rules {
    /// When it applies, and the words.
    abbreviations: HashMap<String, (String, String)>,
    units: HashMap<String, (String, String)>,
    /// Written in one letter case only: "m" is a meter, "M" is not.
    exact_units: HashMap<String, (String, String)>,
    chat: HashMap<String, String>,
    endings: HashMap<String, String>,
    unit: Regex,
    unit_next: Regex,
    unit_or_share: Regex,
}

/// The tables that the Python version reads as well.
fn rows(table: &'static str) -> impl Iterator<Item = Vec<&'static str>> {
    table.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(|l| l.split(['\t']).flat_map(|c| c.split("  ")).map(str::trim).filter(|c| !c.is_empty()).collect())
}

impl Rules {
    pub fn new() -> Self {
        let (mut units, mut exact_units) = (HashMap::new(), HashMap::new());
        for row in rows(include_str!("../../src/svaranva/dizione/data/units.txt")) {
            let names = (row[1].to_owned(), row[2].to_owned());
            if row.get(3) == Some(&"exact") {
                exact_units.insert(row[0].to_owned(), names);
            } else {
                units.insert(row[0].to_lowercase(), names);
            }
        }
        let pairs = |table| rows(table).map(|row| (row[0].to_owned(), row.get(1).copied().unwrap_or("").to_owned())).collect::<HashMap<_, _>>();
        let mut names: Vec<&String> = units.keys().chain(exact_units.keys()).collect();
        names.sort_by_key(|n| (std::cmp::Reverse(n.chars().count()), n.as_str()));
        names.dedup();
        let names = names.iter().map(|n| fancy_regex::escape(n).into_owned()).collect::<Vec<_>>().join("|");
        let unit = pattern(&format!(r"(?i)(?<![\w.])(\d[\d,]*(?:\.\d+)?)(?:[-–](\d[\d,]*(?:\.\d+)?))?\s?({names})(?![A-Za-z])(\.(?=\s+(?-i:[a-z])))?"));
        let unit_next = pattern(&format!(r"(?i)^\s?(?:{names})(?![A-Za-z])"));
        let unit_or_share = pattern(&format!(r"(?i)^\s?(?:%|percent|million|billion|{names})(?![A-Za-z])"));
        let abbreviations = rows(include_str!("../../src/svaranva/dizione/data/abbreviations.txt")).map(|r| (r[0].to_owned(), (r[1].to_owned(), r[2].to_owned()))).collect();
        Self { abbreviations, units, exact_units, unit, unit_next, unit_or_share, chat: pairs(include_str!("../../src/svaranva/dizione/data/chat.txt")), endings: pairs(include_str!("../../src/svaranva/dizione/data/endings.txt")) }
    }

    /// "9.30 to 11.30" where the words before say it is a time of day.
    fn dot_times(&self, m: &Found) -> String {
        if int(m.get(1)) > 23 || int(m.get(4)) > 23 || !words_before(m.before(), 4).iter().any(|w| among(w, CLOCK_WORDS)) || finds(m.after(), &self.unit_or_share) {
            return m.all().to_owned();
        }
        format!("{}:{}{}{}:{}", m.get(1), m.get(2), m.get(3), m.get(4), m.get(5))
    }

    /// "Mon.-Fri.", "Jan-Mar"
    fn day_range(&self, m: &Found) -> String {
        let name = |short: &str| match short.to_lowercase().as_str() {
            key if self.abbreviations.contains_key(key) => self.abbreviations[key].1.clone(),
            "mon" => "Monday".to_owned(),
            "tue" => "Tuesday".to_owned(),
            "wed" => "Wednesday".to_owned(),
            "thu" => "Thursday".to_owned(),
            "fri" => "Friday".to_owned(),
            "sat" => "Saturday".to_owned(),
            "sun" => "Sunday".to_owned(),
            _ => short.to_owned(),
        };
        let ends = !m.get(4).is_empty() && (m.after().trim_start().is_empty() || opens_sentence(m.after()));
        format!("{} to {}{}", name(m.get(1)), name(m.get(3)), if ends { " ." } else { "" })
    }

    /// "14/03", "12/10" as a day of the year, or None when it is a fraction.
    fn short_date(&self, m: &Found, order: Order) -> Option<String> {
        let (a, b) = (m.get(1), m.get(2));
        if a.len() > 2 || b.len() > 2 {
            return None;
        }
        let (mut first, mut second) = (int(a), int(b));
        let before = words_before(m.before(), 4);
        if (1..=12).contains(&first) && (20..=49).contains(&second) && before.iter().any(|w| w == "card") {
            return Some(format!(" {} {} ", MONTHS[first as usize - 1], year(2000 + second)));
        }
        let last = before.last().map_or("", String::as_str);
        let classic = first < second && [2, 3, 4, 5, 6, 8, 10, 16, 32, 64, 100].contains(&second);
        let zero = [a, b].iter().any(|t| t.len() == 2 && t.starts_with('0'));
        let day = first > 12 && first <= 31 && second <= 12 && (first, second) != (24, 7);
        if !(zero || day || among(last, DATE_BEFORE) && (!classic || last == "on") || order.dated && !classic && first != second) {
            return None;
        }
        if first > 12 || order.day_first && second <= 12 {
            (first, second) = (second, first);
        }
        date(first, second, "", false)
    }

    fn fraction(&self, m: &Found, order: Order) -> String {
        if let Some(said) = self.short_date(m, order) {
            return said;
        }
        let (top, bottom) = (int(m.get(1)), int(m.get(2)));
        if (top, bottom) == (24, 7) || top == bottom {
            format!(" {} {} ", count(m.get(1)), count(m.get(2)))
        } else if !(1..100).contains(&top) || !(2..=100).contains(&bottom) {
            format!(" {} over {} ", count(m.get(1)), count(m.get(2)))
        } else {
            format!(" {} ", fraction_words(top, bottom, false))
        }
    }

    fn measure(&self, m: &Found) -> String {
        let unit = m.get(3);
        let Some((one, many)) = self.exact_units.get(unit).or_else(|| self.units.get(&unit.to_lowercase())) else { return m.all().to_owned() };
        let next = &m.text[m.end() - m.get(4).len()..];
        if unit.chars().count() == 1 && next.starts_with(['-', '\'', '/']) {
            return m.all().to_owned();
        }
        let value = decimal_comma(m.get(1));
        if m.has(2) {
            return format!(" {} to {} {many} ", number_words(&value), number_words(&decimal_comma(m.get(2))));
        }
        format!(" {} {} ", number_words(&value), if value == "1" || value == "1.0" { one } else { many })
    }

    /// "120 m²", "3 m3"
    fn square(&self, m: &Found) -> String {
        let unit = m.get(2);
        let inch = ("inch".to_owned(), "inches".to_owned());
        let Some((one, many)) = (if unit == "in" { Some(&inch) } else { self.exact_units.get(unit).or_else(|| self.units.get(unit)) }) else { return m.all().to_owned() };
        let value = decimal_comma(m.get(1));
        format!(" {} {} {} ", number_words(&value), if "²2".contains(m.get(3)) { "square" } else { "cubic" }, if value == "1" || value == "1.0" { one } else { many })
    }

    /// Digits written in groups with spaces: a telephone number, a card or tracking number, or a large number.
    fn grouped(&self, m: &Found) -> String {
        let core: Vec<&str> = m.name("core").split(' ').collect();
        let (mut lead, mut trail, plus) = (m.name("lead"), m.name("trail"), m.named("plus"));
        let (mut head, mut rest) = (String::new(), String::new());
        if among(lead, CAPITAL_WORDS) {
            head = format!("{lead} ");
            if !trail.is_empty() {
                rest = format!(" {trail}");
            }
            (lead, trail) = ("", "");
        }
        let kind = identifier(m.before());
        let pure = core.iter().all(|p| is_number(p));
        if pure && !plus && lead.is_empty() {
            let is_amount = counted(m.after()) || finds(m.after(), &self.unit_next);
            if kind.is_none() && !core[0].starts_with('0') && core[0].len() <= 3 && core[1..].iter().all(|p| p.len() == 3) && (core[core.len() - 1] == "000" || is_amount && core.len() > 2) {
                return format!("{head}{}{rest}", core.join(",")); // 1 000 000: the number rules read it
            }
            if !(kind.is_some() || core[0].len() > 1 && core[0].starts_with('0') || core.len() > 2 && core.iter().any(|p| p.len() > 2)) {
                return m.all().to_owned();
            }
        } else if !pure && lead.is_empty() && !plus && kind.is_none() {
            return m.all().to_owned();
        }
        let long = pure && core[0].starts_with('0') && core.iter().map(|p| p.len()).sum::<usize>() >= 10;
        let zero = if plus || kind == Some(Kind::Phone) || long { "oh" } else { "zero" };
        let mut said = if pure { digit_groups(&core, zero) } else { core.iter().map(|p| if is_number(p) { digits_with(p, zero) } else { letters_and_digits(p, zero) }).collect::<Vec<_>>().join(" , ") };
        if !lead.is_empty() {
            said = format!("{} , {said}", spelled(lead));
        }
        if !trail.is_empty() {
            said = format!("{said} , {}", spelled(trail));
        }
        format!("{head}{}{said} {rest}", if plus { " plus " } else { " " })
    }

    fn spoken_address(&self, core: &str) -> String {
        let pieces = all(core, rx!(r"[A-Za-z]+|\d+|."));
        let (mail, mut host) = (core.contains('@'), false);
        let mut out: Vec<String> = Vec::new();
        for (i, &piece) in pieces.iter().enumerate() {
            let following = pieces.get(i + 1).copied().unwrap_or("");
            host |= piece == "@";
            if is_number(piece) {
                out.push(address_digits(piece));
            } else if !piece.starts_with(|c: char| c.is_ascii_alphabetic()) {
                out.push(match piece {
                    "." => "dot",
                    "/" => "slash",
                    "@" => "at",
                    "-" => "dash",
                    "_" => "underscore",
                    ":" => "colon",
                    "=" => "equals",
                    "&" => "and",
                    "+" => "plus",
                    _ if piece.starts_with(char::is_alphabetic) => piece,
                    _ => "",
                }.to_owned());
            } else if i > 0 && pieces[i - 1] == "." && (host || !mail) && (["", "/", ":", "?", "#"].contains(&following) || piece.len() <= 3 && self.endings.contains_key(&piece.to_lowercase())) {
                let lower = piece.to_lowercase();
                out.push(if self.endings.get(&lower).is_some_and(|e| e == "word") { lower } else { spelled(piece) });
            } else {
                let mut letters = String::new();
                for part in all(piece, rx!(r"[A-Z]?[a-z]+|[A-Z]+(?![a-z])")) {
                    if part.len() > 2 || part.len() == 2 && among(&part.to_lowercase(), SHORT_WORDS) {
                        if !letters.is_empty() {
                            out.push(spelled(&std::mem::take(&mut letters)));
                        }
                        out.push(part.to_owned());
                    } else {
                        letters += part;
                    }
                }
                if !letters.is_empty() {
                    out.push(spelled(&letters));
                }
            }
        }
        out.retain(|o| !o.is_empty());
        out.join(" ")
    }

    /// Web and mail addresses, file names and paths: the dots, slashes, underscores and @ are spoken.
    fn address(&self, m: &Found) -> String {
        let whole = m.all();
        let text = whole.trim_end_matches(['.', ',', ';', ':', '!', '?', ')']);
        if m.named("file") && !self.endings.contains_key(&m.name("ending").to_lowercase()) {
            return whole.to_owned(); // "the end.Then": a missing space, not a file
        }
        let core = replace(text, rx!(r"^(?:https?://)?(?:www\.)?"), |_| String::new());
        format!(" {} {}", self.spoken_address(core.trim_end_matches('/')), &whole[text.len()..])
    }

    /// Chat spellings that contain a digit or a slash: gr8, b4, 2day.
    fn chat_form(&self, m: &Found) -> String {
        match self.chat.get(&m.all().to_lowercase()).map(String::as_str) {
            None => m.all().to_owned(),
            Some("-") => " ".to_owned(),
            Some(said) => format!(" {} ", said.split_whitespace().map(|p| p.strip_prefix('*').map_or(p.to_owned(), spelled)).collect::<Vec<_>>().join(" ")),
        }
    }

    /// U.S., e.g., p.m.
    fn dotted(&self, m: &Found) -> String {
        let letters = m.all().replace('.', "");
        let words = match letters.to_lowercase().as_str() {
            "eg" => "for example".to_owned(),
            "ie" => "that is".to_owned(),
            _ => spelled(&letters.to_uppercase()),
        };
        let ends = m.after().trim_start().is_empty() || opens_sentence(m.after());
        format!(" {words}{} ", if ends { " ." } else { "" })
    }

    fn abbreviation(&self, m: &Found) -> String {
        let (token, stop) = (m.get(1), !m.get(2).is_empty());
        let key = token.to_lowercase();
        let same = || m.all().to_owned();
        let upper = token.starts_with(|c: char| c.is_ascii_uppercase());
        let next = m.after().trim_start();
        let next = &next[..next.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(next.len()).max(usize::from(next.starts_with(|c: char| c.is_ascii_digit())))];
        let capital_next = next.starts_with(|c: char| c.is_ascii_uppercase());
        if (key == "st" || key == "dr") && upper {
            if capital_next && (stop || key == "dr") {
                return if key == "st" { " saint " } else { " doctor " }.to_owned();
            }
            if stop && finds(tail(m.before(), 80), rx!(r"[A-Z][a-z]+\s+$")) {
                return format!("{}{}", if key == "st" { " street" } else { " drive" }, if m.after().trim().is_empty() { " ." } else { " " });
            }
            return same();
        }
        let Some((when, words)) = self.abbreviations.get(&key) else { return same() };
        let mut words = words.as_str();
        let number_next = next.starts_with(|c: char| c.is_ascii_digit());
        if when == "title" {
            if !(upper && (capital_next || stop)) {
                return same();
            }
        } else if when == "number" {
            let numbered = || rx!(r"([A-Za-z]+)\.?\s+$").captures(tail(m.before(), 80)).ok().flatten().is_some_and(|c| among(&c[1].to_lowercase(), NUMBERED));
            if !(stop && (number_next || key == "no" && numbered())) {
                return same();
            }
        } else if !stop || when == "small" && is_capitals(token) {
            return same();
        } else if ["mar", "sun", "sat", "jan", "dec", "max", "min", "est", "no"].contains(&key.as_str()) && !upper && !number_next
            && !(["max", "min", "est"].contains(&key.as_str()) && next.starts_with(|c: char| c.is_ascii_lowercase())) {
            return same(); // "he sat." is a word, "max. load" is not
        }
        if key == "est" && !number_next {
            words = "estimated";
        }
        let ends = when != "title" && (m.after().trim().is_empty() || capital_next && among(&next.to_lowercase(), STARTERS));
        format!(" {words}{} ", if ends { " ." } else { "" })
    }

    /// The text with every non-word written out, marks included. `day_first`: how to read 09/10 when the text does not show it.
    pub fn rewrite(&self, text: &str, day_first: bool) -> String {
        let mut t = replace(text, rx!(r"(?<![\d.,/])(?:(\d+)\s?)?([½⅓⅔¼¾⅕⅖⅗⅘⅙⅚⅐⅛⅜⅝⅞⅑⅒])"), vulgar);
        t = replace(&t, rx!(r"(?<![\w.])(\d[\d,]*(?:\.\d+)?)\s?(km|cm|mm|m|ft|mi|yd|in)([²³])"), |m| self.square(m));
        t = t.replace('²', " squared ").replace('³', " cubed ").nfkc().collect::<String>().replace('⁄', "/").replace('−', " minus ");
        if !t.is_ascii() {
            t = plain_letters(&t);
        }
        t = replace(&t, rx!(r"(?<=\d)–(?=\d)"), |_| "-".to_owned());
        t = replace(&t, rx!(r"\b(", DAY, "|", MONTH, r")\b(\.?)\s?[-–]\s?(", DAY, "|", MONTH, r")\b(\.?)"), |m| self.day_range(m));
        t = t.chars().map(|c| match c {
            '‘' | '’' | '‚' | '‛' | '`' | '´' => '\'',
            '“' | '”' | '„' | '‟' | '«' | '»' => '"',
            '–' | '―' => '—',
            '[' | '{' => '(',
            ']' | '}' => ')',
            c => c,
        }).collect();
        t = replace(&t, rx!(r#"(?P<url>(?:https?://|www\.)[^\s<>"']+)"#, r"|(?P<mail>[\w.+-]+@[\w-]+(?:\.[\w-]+)+)",
            r#"|(?P<file>(?<![\w@./-])(?P<folder>/?(?:[\w~-]+/)+)?(?P<stem>[\w-]+(?:\.[\w-]+)*)\.(?P<ending>[A-Za-z][A-Za-z0-9]{0,9})(?![\w-])(?P<path>/[^\s<>"']*)?)"#), |m| self.address(m));
        t = t.replace('→', " to ");
        t = replace(&t, rx!(r"[\x{1F000}-\x{1FAFF}☀-➿\x{1F1E6}-\x{1F1FF}←-⇿⬀-⯿\x{FE0F}\x{200D}\x{20E3}]+"), |_| " ".to_owned());
        t = replace(&t, rx!(r"(?<![A-Za-z0-9])(?:[:;=]['^-]?[DPpOo3|/\\*\]\[}{><]+|[)(\]\[][-^']?[:;=]|<3+|</3|\^_?\^|-_-|[oO]_[oO]|>_<|T_T|\\o/|:'[()])(?![A-Za-z0-9])", r"|[:;]['^-]?[)(]+",
            r"|(?<![A-Za-z0-9)])=['^-]?[)(]+|=['^-]?[)(]+(?![A-Za-z0-9(.$-])", r"|(?<=[A-Za-z]{2})<3+(?![.,]?\d)"), |_| " ".to_owned());
        t = replace(&t, rx!(r"\.{3,}"), |_| "…".to_owned());
        t = replace(&t, rx!(r"(?<=\d)\s-\s(?=\d[\d.,]*\s?=)"), |_| " minus ".to_owned());
        t = replace(&t, rx!(r"(?<![\d.,/-])(\d[\d.,]*)-(?=\d[\d.,]*=)"), |m| format!("{} minus ", m.get(1)));
        t = replace(&t, rx!(r"-{2,}|\s-\s"), |_| "—".to_owned());
        t = replace(&t, rx!(r"(?i)\bw/o\b"), |_| " without ".to_owned());
        t = replace(&t, rx!(r"(?i)\bw/(?=\s|$)"), |_| " with ".to_owned());
        t = replace(&t, rx!(r"(?i)\bn/a\b"), |_| " not applicable ".to_owned());
        t = t.replace("'n'", " 'n ");
        if t.contains(['<', '>', '≥', '≤', '≠']) || t.contains("!=") {
            t = mark_comparisons(&t);
        }
        if t.contains(|c: char| c.is_ascii_digit()) {
            t = self.figures(&t, day_first);
        }
        self.signs(&t)
    }

    /// The passes that need a digit: money, times, dates, telephone numbers, versions, codes, units, fractions, ranges.
    fn figures(&self, text: &str, prefer_day_first: bool) -> String {
        const AFTER: &str = r"[$£€¥₹](?![\w$£€¥₹])|(?:";
        const AFTER_END: &str = r")(?![A-Za-z])";
        let same = |m: &Found| m.all().to_owned();
        let mut t = replace(text, rx!(r"(?<![\w$])(?<!\d\s)\$(?:(?=[^\s\d$.,;:!?)])[^$\n]{0,80}|(?=\d)[^$\n]{0,80}[=^_\\{}+*/<>][^$\n]{0,80}|(?=\s)[^$\n]{0,80}[=^_\\{}+*<>][^$\n]{0,80})\d\s?\$(?![\w$])"),
            |m| format!("{}{FORMULA}", &m.all()[..m.all().len() - 1]));
        t = replace(&t, rx!(r"(?<![\w.,])([1-9]\d{0,2}(?:\.\d{3})+),(\d{1,2})(?!\d|[.,]\d)"), continental);
        t = replace(&t, rx!(r"((?:[$£€¥₹]|(?<![A-Za-z])(?:", CODES, r"))\s?-?\d+),(\d{1,2})(?!\d|[.,]\d)"), |m| format!("{}.{}", m.get(1), m.get(2)));
        t = replace(&t, rx!(r"(?<![\w.,])(\d+),(\d{1,2})(?=\s?(?:%|", AFTER, CODES, AFTER_END, "))"), |m| format!("{}.{}", m.get(1), m.get(2)));
        t = replace(&t, rx!(r"(?:(?<![\w.])(?P<minus>-)\s?)?(?P<symbol>[$£€¥₹]|(?<![A-Za-z])(?:", CODES, r")(?![A-Za-z]))\s?(?P<inner>-)?(?P<whole>\d{1,3}(?:,\d{3})+|\d+)(?:\.(?P<fraction>\d+))?",
            r"(?:\s?(?P<scale>thousand|million|billion|trillion|bn|[kKmMbB])(?![A-Za-z]))?"), money);
        t = replace(&t, rx!(r"(?<![\w.,-])(\d[\d,]*(?:\.\d+)?)-(?=\d[\d,]*(?:\.\d+)?\s?(?:", AFTER, CODES, AFTER_END, "))"), |m| format!("{} to ", m.get(1)));
        t = replace(&t, rx!(r"(?:(?<![\w.])(?P<minus>-)\s?)?(?<![\w.,^])(?P<whole>\d{1,3}(?:,\d{3})+|[1-9]\d{0,2}(?: \d{3})+|\d+)(?:\.(?P<fraction>\d+))?\s?(?P<symbol>", AFTER, CODES, AFTER_END, ")"), money);
        t = replace(&t, rx!(r"(?<![\w.])(\d[\d,]*(?:\.\d+)?)\s?¢"), |m| format!(" {} {} ", number_words(m.get(1)), if m.get(1) == "1" { "cent" } else { "cents" }));

        // times of day, lengths of time, ratios
        t = replace(&t, rx!("(", CLOCK, r")\s(", ZONES, r")\b"), |m| format!("{} {}", m.get(1), spelled(m.get(2))));
        t = replace(&t, rx!(r"(?<![\d.,:])(\d{1,2})\.([0-5]\d)(?=\s?[AaPp]\.?[Mm]\b)"), |m| format!("{}:{}", m.get(1), m.get(2)));
        t = replace(&t, rx!(r"(?<![\d.,:])(\d{1,2})\.(00|15|30|45)(\s?(?:to|until|till|and|[-—])\s?)(\d{1,2})\.(00|15|30|45)(?!\d|\.\d)"), |m| self.dot_times(m));
        t = replace(&t, rx!("(", CLOCK, r")\s?[-—]\s?(?=\d{1,2}(?::[0-5]\d|\s?[AaPp]\.?[Mm]\b))"), |m| format!("{} to ", m.get(1)));
        t = replace(&t, rx!(r"(?<![\d:.,])(\d{1,3}):(\d{1,3}(?:,\d{3})+|\d+)(?![\d:]|[.,]\d)"), ratio);
        t = replace(&t, rx!(r"(?<![\d:])(\d{1,2}):([0-5]\d)(?::([0-5]\d))?", HALF_DAY, r"?(?![\d:])"), time);
        t = replace(&t, rx!(r"(?<![\d.:,])(\d{1,2})", HALF_DAY, "(?![A-Za-z])"), |m| format!(" {} {}", count(m.get(1)), half_day(m, m.get(2), m.get(3))));

        // dates
        let seen: Vec<(u128, u128)> = rx!(r"(?<![\d/.])(\d{1,2})/(\d{1,2})(?:/(?:\d{4}|\d{2}))?(?![\d/])").captures_iter(t.as_str()).map_while(Result::ok).map(|c| (int(&c[1]), int(&c[2]))).filter(|&p| p != (24, 7)).collect();
        let (day, month) = (seen.iter().any(|&(a, b)| a > 12 && b <= 12), seen.iter().any(|&(a, b)| b > 12 && a <= 12));
        let order = Order { day_first: if day != month { day } else { prefer_day_first }, dated: finds(&t, rx!(r"(?<![\d/])\d{1,2}/\d{1,2}/(?:\d{4}|\d{2})(?![\d/])")) };
        t = replace(&t, rx!(r"(?<![\d-])(\d{4})-(\d{1,2})-(\d{1,2})(?![\d-])"), iso_date);
        t = replace(&t, rx!(r"(?<![\d/])(\d{4})/(\d{1,2})/(\d{1,2})(?![\d/])"), iso_date);
        t = replace(&t, rx!(r"(?<![\d.])(\d{1,2})\.(\d{1,2})\.(\d{4})(?!\d|\.\d)"), dot_date);
        t = replace(&t, rx!(r"(?<![\d/])(\d{1,2})/(\d{1,2})/(\d{4}|\d{2})(?![\d/])"), |m| {
            let (a, b) = (int(m.get(1)), int(m.get(2)));
            let (a, b) = if a > 12 && b <= 12 || order.day_first && b <= 12 { (b, a) } else { (a, b) };
            date(a, b, m.get(3), false).unwrap_or(same(m))
        });
        t = replace(&t, rx!(r"\b(", MONTH, r")\.?\s+(\d{1,2})(?:st|nd|rd|th)?\s?[-—]\s?(\d{1,2})(?:st|nd|rd|th)?(?:,?\s+(\d{4}))?(?![\d:])"), days_of_month);
        t = replace(&t, rx!(r"(?<![\d.,/:-])(\d{1,2})(?:st|nd|rd|th)?\s?[-—]\s?(\d{1,2})(?:st|nd|rd|th)?\s+(", MONTH, r")\b(?:,?\s+(\d{4}))?"), days_of_month);
        t = replace(&t, rx!(r"\b(", MONTH, r")\.?\s+(\d{1,2})(?:st|nd|rd|th)?(?:,?\s+(\d{4}))?(?![\d:])"), |m| date(month_number(m.get(1)) as u128, int(m.get(2)), m.get(3), false).unwrap_or(same(m)));
        t = replace(&t, rx!(r"(?<![\d.,/:-])(\d{1,2})(?:st|nd|rd|th)?\s+(", MONTH, r")\b(\.(?=\s+[a-z\d]))?(?:,?\s+(\d{4}))?"), day_month);

        // telephone numbers, versions, codes
        t = replace(&t, rx!(r"(?<![\d-])(?:\+?(1)[-.\s])?\(?(\d{3})\)?[-.\s](\d{3})[-.\s](\d{4})(?![\d-])"), |m| phone(m, 4));
        t = replace(&t, rx!(r"(?<![\w.,-])(\d{3})-(\d{4})(?![\w-])"), |m| phone(m, 2));
        t = replace(&t, rx!(r"(?<![\w.])([vV])?(\d+(?:\.\d+){2,})(?:-(\d+)(?![\w-]|\.\d))?(?![\w])"), |m| {
            let v = if m.has(1) { spelled(m.get(1)) + " " } else { String::new() };
            let build = if m.has(3) { format!(" dash {}", number_words(m.get(3))) } else { String::new() };
            format!(" {v}{}{build} ", m.get(2).split('.').map(version_part).collect::<Vec<_>>().join(" point "))
        });
        t = replace(&t, rx!(r"(?<![\w.])([vV])(\d+)\.(\d{2,3})(?!\d|\.\d|\w)"), |m| format!(" {} {} point {} ", spelled(m.get(1)), count(m.get(2)), minor(m.get(3))));
        t = replace(&t, rx!(r"(?i)\b(", VERSIONED, r")(\.?\s(?:(?:from|to)\s)?)(\d+)\.(\d{2,3})(?:(\s(?:to|or|and)\s)(\d+)\.(\d{2,3}))?(?!\d|\.\d|\s?%|\s(?:percent|million|billion)\b)"), |m| {
            let second = if m.has(5) { format!("{}{} point {}", m.get(5), count(m.get(6)), minor(m.get(7))) } else { String::new() };
            format!("{}{}{} point {}{second} ", m.get(1), m.get(2), count(m.get(3)), minor(m.get(4)))
        });
        t = replace(&t, rx!(r"(?<![\w.,/-])(#)?([A-Za-z0-9]+(?:-[A-Za-z0-9]+)+)(?![\w-]|[.,]\d)"), code);
        t = replace(&t, rx!(r"(?<![\w.,/-])(\d+(?:/\d+){2,})(?![\w/]|[.,]\d)"), |m| format!(" {} ", digit_groups(&m.get(1).split('/').collect::<Vec<_>>(), "zero")));
        t = replace(&t, rx!(r"(?<![\w.,:/#+-])(?P<plus>\+)?(?:(?P<lead>[A-Z]{2}) )?(?P<core>[A-Z0-9]*\d[A-Z0-9]*(?: [A-Z0-9]*\d[A-Z0-9]*)+)(?(2)(?: (?P<trail>[A-Z]{2})(?![\w]))?)(?![\w]|[.,:/-]\d|\s?[%°])"), |m| self.grouped(m));

        t = replace(&t, rx!(r"(?<![\w.])-(?=\d)"), |_| " minus ".to_owned());
        t = replace(&t, rx!(r"(?:(?<=\d)\s?[xX×]|×)\s?(?=\d[\d.,]*\s?(?:", LENGTHS, r")\b)"), |_| " by ".to_owned());
        t = replace(&t, rx!(r"(?<=\d)\s[xX×]\s(?=\d)"), |_| " times ".to_owned());
        t = replace(&t, rx!(r"(?<![\w/'])[A-Za-z0-9/]*[0-9/][A-Za-z0-9/]*(?![\w/'])"), |m| self.chat_form(m));
        t = replace(&t, rx!(r"(?<![\w.])'?(\d{2}|\d{4})'?s\b"), |m| format!(" {} ", plural(&if m.get(1).len() == 4 { year(int(m.get(1))) } else { count(m.get(1)) })));
        t = replace(&t, rx!(r"(?<![\w.])(\d+)(?:st|nd|rd|th)\b"), |m| format!(" {} ", ordinal(int(m.get(1)))));
        t = replace(&t, rx!(r"(?<![\w.])(144|240|360|480|540|576|720|900|1080|1440|2160|4320)([pi])\b"), |m| format!(" {} {} ", pairs(int(m.get(1))), spelled(m.get(2))));
        t = replace(&t, rx!(r"(\d[\d,]*(?:\.\d+)?)\s?%"), |m| format!(" {} percent ", number_words(m.get(1))));
        t = replace(&t, rx!(r"(?<![\w.])(\d[\d,]*(?:\.\d+)?)\s?(km|cm|mm|m|ft)([23])(?![\w])"), |m| self.square(m));
        t = replace(&t, &self.unit, |m| self.measure(m));
        t = replace(&t, rx!(r"(?<![\d/.,-])(\d+) (\d)/(2|3|4|5|6|8|10|16)(?![\d/]|\.\d)"), mixed_fraction);
        t = replace(&t, rx!(r"(?<![\d/.])(\d+)/(\d+)(?![\d/]|\.\d)"), |m| self.fraction(m, order));
        t = replace(&t, rx!(r"(?<![\w.,-])(\d{4})[-–](\d{4})(?![\w.,-])"), |m| format!(" {} to {} ", year(int(m.get(1))), year(int(m.get(2)))));
        t = replace(&t, rx!(r"(?<![\w.,-])(\d+)[-–](\d+)(?![\w-]|[.,]\d)"), |m| format!(" {} to {} ", number_words(m.get(1)), number_words(m.get(2))));
        t = replace(&t, rx!(r"(?<![\w.])(\d+)x\b"), |m| format!(" {} times ", number_words(m.get(1))));
        replace(&t, rx!(r"(?<=\d)\^(?=\d)"), |_| " to the power of ".to_owned())
    }

    /// The passes that follow: signs, abbreviations, and the numbers that are left.
    fn signs(&self, text: &str) -> String {
        let mut t = named_letters(text);
        if t.contains(['<', '>']) {
            t = joined_comparisons(&t);
        }
        t = replace(&t, rx!(r"(?<![\w-])(", SIZES, ")-(", SIZES, r")(?![\w-])"), |m| format!(" {} to {} ", spelled(m.get(1)), spelled(m.get(2))));
        t = replace(&t, rx!(r"#(?=\d)|#(?=[A-Z]{1,4}-?\d)"), |_| " number ".to_owned());
        t = replace(&t, rx!(r"#(?=[A-Za-z])"), |_| " hashtag ".to_owned());
        t = replace(&t, rx!(r"~(?=\s?\d)"), |_| " about ".to_owned());
        t = replace(&t, rx!(r"(?<=[\w\s\x{E001}\x{E006}])(>=|<=|!=)(?=[\w\s\x{E000}])"), |m| compared(m, match m.get(1) {
            ">=" => "greater than or equal to",
            "<=" => "less than or equal to",
            _ => "not equal to",
        }));
        t = replace(&t, rx!(r"(?<=\d) Ti\b"), |_| format!(" {}", spelled("TI")));
        t = replace(&t, rx!(r"\b([Rr])ef\.\s?[Nn]o\.(?=\s)"), |m| format!("{}eference number", m.get(1)));
        if t.contains('.') {
            t = replace(&t, rx!(r"\b((?:[A-Za-z]\.){2,})"), |m| self.dotted(m));
        }
        t = replace(&t, rx!(r"\b([A-Za-z]{1,6})\b(\.?)(?![A-Za-z'’])"), |m| self.abbreviation(m));
        if t.contains(|c: char| c.is_ascii_digit()) {
            t = replace(&t, rx!(r"(?<![\w'.])(?=[A-Za-z0-9]*[A-Za-z])(?=[A-Za-z0-9]*\d)[A-Za-z0-9]+(?![\w']|\.\d)"), glued);
            t = replace(&t, rx!(r"(?<![\w.])\d{1,3}(?:,\d{3})+(?:\.\d+)?|\d+(?:\.\d+)?|(?<![\w.])\.\d+"), number);
        }
        t = replace(&t, rx!(r"(?<=[A-Za-z])/(?=[A-Za-z])"), |_| " ".to_owned());
        t = replace(&t, rx!(r"(?<=\d)\x{E006}?\s?[<>]\s?(?=\d)|(?<=\s)[<>](?=\s)"), |m| compared(m, if m.all().contains('<') { "less than" } else { "greater than" }));
        t = replace(&t, rx!(r"[&@+=%×÷±©§°≥≤≠≈∞√π]"), |m| match m.all() {
            "≥" => compared(m, "greater than or equal to"),
            "≤" => compared(m, "less than or equal to"),
            "≠" => compared(m, "not equal to"),
            sign => format!(" {} ", match sign {
                "&" => "and",
                "@" => "at",
                "+" => "plus",
                "=" => "equals",
                "%" => "percent",
                "×" => "times",
                "÷" => "divided by",
                "±" => "plus or minus",
                "©" => "copyright",
                "§" => "section",
                "°" => "degrees",
                "≈" => "approximately",
                "∞" => "infinity",
                "√" => "square root of",
                _ => "pi",
            }),
        });
        t.replace(IS, "")
    }
}
