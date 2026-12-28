"""Numbers, dates, money, codes and signs in English text as the words a person would say.

1. Our own rules for what dizione gets wrong, then dizione's rules (src/svaranva/dizione).
2. A proof: the spoken words are turned back into digits. A number that got lost on the way is read plainly instead,
   digit by digit. So a text never fails and a number is never dropped in silence.
"""

from __future__ import annotations

import re
from functools import lru_cache

from .dizione import rules as R

SPELL, END = R._SPELL, R._END
CURRENCY = r"[$€£¥₹]"
DAYS = R._DAY_NAMES | {"tues": "Tuesday", "thur": "Thursday", "thurs": "Thursday"}
DAY = r"(Mon|Tues?|Wed|Thu(?:rs?)?|Fri|Sat|Sun)"
RULERS = frozenset("""henry elizabeth george charles louis paul william edward richard james philip alexander napoleon catherine nicholas
francis leo pius benedict john gregory clement innocent urban frederick wilhelm ivan peter juan carlos felipe harald olav gustav
christian margrethe mary ramesses ptolemy darius xerxes otto rudolf""".split())
ROMAN = re.compile(r"\b([A-Za-z]+) (?=[IVXL]{2,}\b)(L?X{0,3}(?:IX|IV|V?I{0,3}))\b(?!['’-])")
NOT_ROMAN = frozenset(("XL", "XXL", "XXXL", "LL", "LI"))
SIGNS = {"%": "percent", "&": "and", "+": "plus", "=": "equals", "@": "at", "#": "number", "$": "dollars", "€": "euros", "£": "pounds",
         "¥": "yen", "₹": "rupees", "°": "degrees", "/": "slash", "*": "star", "_": "underscore", "^": "to the power of", "~": "about",
         "\\": "backslash", "|": "", "<": "less than", ">": "greater than", "×": "times", "÷": "divided by", "¢": "cents"}
FILES = {"jpg", "jpeg", "png", "gif", "txt", "pdf", "csv", "html", "css", "js", "py", "md", "mp", "wav", "xlsx", "docx", "pptx", "xml", "svg", "exe", "dll"}

PLACE = "apartment|apt\\.?|flat|unit|suite|room|gate|seat|row|block|building|platform|bay|door|exit|terminal|stand|desk|no\\."
LETTERED = r"\b(\d{1,4})([A-Z])\b"                       # 3B behind a place is a letter, not three billion


def _roman(m: re.Match) -> str:
    before, letters = m[1], m[2]
    if not letters or letters in NOT_ROMAN or before.isupper() and len(before) > 1:
        return m[0]
    values = [{"I": 1, "V": 5, "X": 10, "L": 50}[c] for c in letters]
    n = sum(-v if v < max(values[i:]) else v for i, v in enumerate(values))
    if before.lower() in RULERS:
        return f"{before} the {R.ordinal(n)}"
    if before[0].isupper() or before.lower() in R._CARDINAL_AFTER or before.lower() in R._LABELLED:
        return f"{before} {R.cardinal(n)}"
    return m[0]


def _size(m: re.Match) -> str:
    return " by ".join(R.cardinal(int(n)) for n in (m[1], m[2]))


def _seconds(m: re.Match) -> str:
    before = re.findall(r"[a-z]+", m.string[:m.start()].lower())[-1:]
    if before and before[0] in ("the", "early", "late", "mid", "his", "her", "their", "my", "your", "our", "in"):
        return m[0]                                       # the 90s, in her 30s
    return f"{R.cardinal(int(m[1]))} seconds"


def _season(m: re.Match) -> str:
    first, second = int(m[1]), int(m[2])
    return f"{R.year(first)} to {R.cardinal(second)}" if second == (first + 1) % 100 else m[0]


def _scale(m: re.Match) -> str:
    return f"{m[1]} {R._SCALE_LETTER[m[2].lower()]}"


def _decade(m: re.Match) -> str:
    last = re.search(r"(\d\d)?\d0s$", m[0])[0][:-1]
    return R._plural_of(R.year(int(last)) if len(last) == 4 else R.cardinal(int(last)))


def _mixed_unit(m: re.Match) -> str:
    top, bottom = map(int, m[2].split("/"))
    unit = {"lb": "pounds", "lbs": "pounds", "kg": "kilograms", "in": "inches", "inch": "inches", "ft": "feet", "mi": "miles", "oz": "ounces",
            "hour": "hours", "cup": "cups"}.get(m[3], m[3])
    return f"{R.cardinal(int(m[1]))} and {R._fraction_words(top, bottom, article=True)} {unit}"


MONTH = r"(jan(?:uary)?|feb(?:ruary)?|mar(?:ch)?|apr(?:il)?|may|june?|july?|aug(?:ust)?|sept?(?:ember)?|oct(?:ober)?|nov(?:ember)?|dec(?:ember)?)"
PER = {"mo": "month", "month": "month", "yr": "year", "year": "year", "y": "year", "wk": "week", "week": "week", "d": "day", "day": "day",
       "h": "hour", "hr": "hour", "hour": "hour", "min": "minute", "s": "second", "sec": "second", "kg": "kilogram", "lb": "pound", "g": "gram",
       "l": "liter", "km": "kilometer", "mi": "mile", "person": "person", "night": "night", "unit": "unit", "user": "user"}


def _month(m: re.Match) -> str:
    """january, JAN -> January, next to a day. "may" and "mar" only with a year or a capital."""
    return re.sub(MONTH, lambda k: k[0].capitalize(), m[0], flags=re.I)


def _dashed_date(m: re.Match) -> str:
    a, b = int(m[1]), int(m[2])
    return f"{m[1]}/{m[2]}/{m[3]}" if 1 <= a <= 31 and 1 <= b <= 31 and min(a, b) <= 12 else m[0]


OURS = [
    (re.compile(rf"(?<![\w.,/-])\d{{1,2}}(?:st|nd|rd|th)?\s+(?!may\b(?! \d{{4}}))(?!mar\b){MONTH}\b(?!\s*\d{{1,2}}\b)", re.I), _month),
    (re.compile(rf"\b(?!may\b(?!\s\d{{1,2}},? \d{{4}}))(?!mar\b(?!\.)){MONTH}\b\.?[\s-]\d{{1,2}}(?:st|nd|rd|th)?\b(?!:)", re.I), _month),
    (re.compile(rf"\b{MONTH}-(\d{{1,2}})(?:-(\d{{4}}))?\b", re.I), lambda m: f"{m[1]} {m[2]}" + (f", {m[3]}" if m[3] else "")),
    (re.compile(r"(?<![\w-])(\d{1,2})-(\d{1,2})-(\d{4})(?![\w-])"), _dashed_date),
    (re.compile(r"\b((?:ending|ends) (?:in|with)) (\d{3,4})\b"), lambda m: f"{m[1]} {R.digits(m[2])}"),
    (re.compile(rf"(?<=\d)/({'|'.join(sorted(PER, key=len, reverse=True))})\b"), lambda m: f" per {PER[m[1]]}"),
    (re.compile(r"\b(\d+(?:\.\d+)? (?:thousand|million|billion|trillion)) (kg|km|lbs?|tons?)\b"),
     lambda m: f"{m[1]} { {'kg': 'kilograms', 'km': 'kilometers', 'lb': 'pounds', 'lbs': 'pounds'}.get(m[2], m[2])}"),
    (re.compile(r"(?<=[$€£])\.(?=\d)"), "0."),
    (re.compile(r"\b(\d+ (?:[A-Z][a-z]+ ){1,3})St\b\.?(?=\s+[A-Z]|\s*$)"), r"\1Street."), (re.compile(r"\b(\d+ (?:[A-Z][a-z]+ ){1,3})St\b\.?"), r"\1Street"),
    (re.compile(r"(?<![\w.,])\d{1,3}(?:,\d{3})+(?=(?:st|nd|rd|th)\b)"), lambda m: m[0].replace(",", "")),
    (re.compile(r"\b((?:1[5-9]|20)\d0)s\s?[-–]\s?(?:(?:1[5-9]|20)?(\d0))s\b"), lambda m: f"{R._plural_of(R.year(int(m[1])))} to {_decade(m)}"),
    (re.compile(r"\b(1[1-9]\d\d)[-–](\d\d)\b(?![-–/\w])"), lambda m: f"{R.year(int(m[1]))} to {R.cardinal(int(m[2]))}" if int(m[2]) > int(m[1][2:]) else m[0]),
    (re.compile(r"\b(\d+) (1/2|1/4|3/4|1/3|2/3|1/8|3/8|5/8|7/8) ?(lbs?|kg|in|inch(?:es)?|ft|feet|mi|miles|hours?|cups?|oz)\b"), _mixed_unit),
    (re.compile(r"\b([3-8])['’′]\s?(\d{1,2})(?:[\"”″]|'')"), lambda m: f"{R.cardinal(int(m[1]))} foot {R.cardinal(int(m[2]))}"),
    (re.compile(r"\((\d{3})\)(?=\d{3}-\d{4})"), r"(\1) "),
    (re.compile(r"(?<![\w.])(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})(?![\w]|\.\d)"),
     lambda m: " dot ".join(R.digits(n) if len(n) > 1 else R.cardinal(int(n)) for n in m.groups())),
    (re.compile(r"\bUS(?=\$)"), ""), (re.compile(r"\bUSD(?=\$)"), ""),
    (re.compile(r"\b(A|C)\$\s?(?=\d)"), lambda m: {"A": "AUD ", "C": "CAD "}[m[1]]),
    (re.compile(r"(?<![\w.,-])(\d+\.\d+)\s?[-–]\s?(?=\d+\.\d+(?![\w.]*\s?=))"), r"\1 to "),
    (re.compile(rf"({CURRENCY}\d[\d.,]*)\s?[-–]\s?(?={CURRENCY}\d)"), r"\1 to "),
    (re.compile(rf"\b([Aa]n?) ([$€£])(\d[\d,]*) (?=[a-z]+\b)(?!(?:to|or|and|for|per|in|on|at|is|was|a|each)\b)"),
     lambda m: f"{m[1]} {R.number_words(m[3])} {R._CURRENCY[m[2]][0]} "),
    (re.compile(r"(?<![\w.])(\d+)\s?[-–]\s?(?=\d+(?:\.\d+)?\s?%)"), r"\1 to "),
    (re.compile(r"\b(\d+)\s?h(?:rs?)?\s?(\d+)\s?m(?:in)?\b"),
     lambda m: " ".join(f"{R.cardinal(int(n))} {unit if int(n) == 1 else unit + 's'}" for n, unit in ((m[1], "hour"), (m[2], "minute")))),
    (re.compile(r"(?<![\w.'’])([1-9]0)s\b"), _seconds),
    (re.compile(rf"\b{DAY}\b\.?(?=,?\s+\d)"), lambda m: DAYS[m[1].lower()]),
    (re.compile(rf"\b{DAY}\b\.? (to|and|until|through|or) {DAY}\b"), lambda m: f"{DAYS[m[1].lower()]} {m[2]} {DAYS[m[3].lower()]}"),
    (re.compile(r"\b([Ii]n|[Ss]ince|[Uu]ntil|[Aa]round|[Cc]irca) (10\d\d)\b(?!\s+[a-z]+s\b|[.,]\d)"), lambda m: f"{m[1]} {R.year(int(m[2]))}"),
    (re.compile(r"(?<![\w-])((?:19|20)\d\d)[-–/](\d\d)(?![\w-]|/)"), _season),
    (re.compile(r"(?<![\w.])(\d{1,5})\s?[x×]\s?(\d{1,5})(?!\w|\.\d|\s?=)"), lambda m: _size(m) if "x" in m[0] else m[0]),
    (re.compile(rf"\b(?i:{PLACE})s?\b(?<!number)(?: is| are)?(?i: number| no\.?)?[\s#]+(?:{LETTERED}(?!\s\d)(?:, | and | or | to |[-–])?)+"), lambda m: re.sub(LETTERED, r"\1 \2", m[0])),
    (re.compile(rf"(?<![\w.,$€£¥₹])(\d+\.\d+|\d+)(M|B|bn)\b"), _scale),
    (re.compile(r"(?<![\w.,$€£¥₹])(\d+(?:\.\d+)?)([kK])(?= (?:people|[a-z]+s)\b)"), _scale),
    (re.compile(r"(?<!\w)\+(?=\d{1,3}[\s-]?\(?\d{2})"), " plus "),
    (re.compile(r"\bMr\.? and (?=Mrs\b)"), "Mister and "), (re.compile(r"\bMrs\b\.?"), "Missus"),
    (ROMAN, _roman),
    (re.compile(r"\bWorld War I\b"), "World War one"), (re.compile(r"\b([Cc]hapter|[Pp]art|[Aa]ct|[Vv]olume|[Pp]hase) I\b(?=\s*(?:[.,;:!?)]|$|of\b|and\b))"), r"\1 one"),
]

# A digit, a sign, a short form with a full stop, capitals that may be a Roman number, a short day or month.
NEEDS_WORK = re.compile(rf"[^A-Za-z\s,;:!?'’\"“”().…—–-]|\b[A-Za-z]{{1,6}}\.(?=\s*\S)|\b[IVXL]{{2,}}\b|\b(?:War|[Cc]hapter|[Pp]art|[Aa]ct|[Vv]olume|[Pp]hase) I\b|\b{DAY}\b|\b(?:Mrs?|Ms|Dr|Prof|St|vs|etc)\b")

WORDS = {**{w: str(i) for i, w in enumerate(R._ONES)}, "oh": "0", "o": "0", **{w: str(20 + 10 * i) for i, w in enumerate(R._TENS)}}
SCALE = {name: 1000 ** (i + 1) for i, name in enumerate(R._SCALES)}
SINGLE = {**{R.ordinal(n): str(n) for n in [*range(1, 21), *range(30, 100, 10), 100, 1000]}, "half": "2", "halves": "2", "quarter": "4", "quarters": "4",
          **{m.lower(): str(i + 1) for i, m in enumerate(R._MONTHS)}, "midnight": "0"}


def heard_digits(words: str) -> str:
    """The digits a listener would write down, number after number, as |12|2026|."""
    out, tokens, i = [], re.findall(r"[a-z]+", words.lower()), 0
    tokens = [t for w in tokens for t in ((w[:-2] if w.endswith("dth") else w[:-3] if w.endswith("dths") else w[:-2] if w.endswith("nth") and w[:-2] in SCALE else w),)]
    tokens = [w[:-1] if w[:-1] in SCALE else w for w in tokens]      # hundredth, thousands: the number inside
    while i < len(tokens):
        w = tokens[i]
        for ending in ("ies", "es", "s", ""):              # eighties, sixes, thirds
            stem = w[:-len(ending)] + ("y" if ending == "ies" else "") if ending else w
            if ending and w.endswith(ending) and (stem in WORDS or stem in SINGLE):
                w = stem
                break
        if w in SINGLE:
            out.append(SINGLE[w])
            i += 1
            continue
        if w not in WORDS:
            i += 1
            continue
        total, part, last = 0, int(WORDS[w]), int(WORDS[w])
        i += 1
        while i < len(tokens):
            w = tokens[i]
            if w in ("hundred", "hundreds") and 0 < part < 100:
                part, last = part * 100, 100
            elif w in SCALE and part:
                total, part, last = total + part * SCALE[w], 0, 1000
            elif w == "and" and last in (100, 1000) and i + 1 < len(tokens) and tokens[i + 1] in WORDS:
                pass
            elif w in WORDS and WORDS[w] != "0" and ((last >= 100) or (20 <= last < 100 and last % 10 == 0 and int(WORDS[w]) < 10)):
                part, last = part + int(WORDS[w]), int(WORDS[w])
            elif w in SINGLE and SINGLE[w].isdigit() and w not in ("half", "quarter") and w[-1] in "htd" and last >= 20 and last % 10 == 0:
                part, last = part + int(SINGLE[w]), 1
            else:
                break
            i += 1
        out.append(str(total + part))
    return "|" + "|".join(out) + "|"


def proven(written: str, spoken: str) -> bool:
    """Is every digit and every minus sign of the text still there in the words?"""
    heard = heard_digits(spoken)
    run = heard.replace("|", "")
    for m in re.finditer(r"(?<![\d.,])\d+(?:,\d{3})*(?!\d)|\d+", written):
        n = m[0].replace(",", "")
        before = written[m.start() - 1] if m.start() else ""
        after = written[m.end():m.end() + 1]
        forms = {n, n.lstrip("0")} if len(n) == 2 and (before + after).strip(" ") else {n}      # 09/10, 07:05; but 007 keeps its zeros
        if n == "1" and after == "/" and re.search(r"\b(?:an?|one) (?:half|quarter|\w+(?:th|rd))\b", spoken):
            continue                                       # half a, two and a half: the 1 is not said
        if before == "/" and n[0] != "0" and re.search(r"\b(?:hal(?:f|ves)|quarters?|\w+(?:ths?|rds?|nds?|sts?))\b", spoken):
            continue
        if not n.strip("0"):
            if after == "." or before and before in ".:,":           # $0.99, 5.00, 10:00
                continue
            forms.add("0")
        if before and before in ".,:":
            forms |= {n.rstrip("0"), n + "0"}
        if any(f in run for f in forms if f):
            continue
        return False
    if re.search(rf"(?:(?<=\s)|(?<=^)|(?<=\())[-−]\s?{CURRENCY}?\d", written) and not re.search(r"\b(minus|negative|to)\b", spoken):
        return re.search(r"\w\s[-−]\s\d", written) is not None       # "Monday - 9 people": a dash, not a sign
    return True


def plainly(piece: str) -> str:
    """The careful reading: every digit, letter group and sign by itself."""
    out = []
    for m in re.finditer(r"\d|[^\W\d_]+(?:['’][^\W\d_]+)*|\S", piece):
        c = m[0]
        if c.isdigit():
            out.append(R._ONES[int(c)] if c.isascii() else R._ONES[int(R.unicodedata.digit(c))])
        elif c[0].isalpha():
            out.append(c)
        elif c == "." and m.end() < len(piece) and piece[m.end()].isalnum():
            out.append("point" if piece[m.end()].isdigit() else "dot")
        elif c in "-−" and m.end() < len(piece) and piece[m.end()].isdigit() and not (m.start() and piece[m.start() - 1].isalnum()):
            out.append("minus")
        elif c in ".,;:!?":
            if m.end() == len(piece) and out:
                out[-1] += c
        else:
            out.append(SIGNS.get(c, ""))
    return " ".join(o for o in out if o)


def _tidy(text: str) -> str:
    text = re.sub(SPELL + r"([A-Za-z ]+)" + END, lambda m: " " + " ".join(m[1].replace(" ", "").upper()) + " ", text)
    text = re.sub(r"(?<![\w.])\d[\d,]*(?:\.\d+)?|\d+", lambda m: f" {R.number_words(m[0].rstrip(','))}{',' if m[0].endswith(',') else ''} ", text)
    text = re.sub(r"\b(dot|slash) ([a-z]{2,4})\b", lambda m: f"{m[1]} {' '.join(m[2].upper())}" if m[2] in FILES else m[0], text)
    text = re.sub(r"(?<=[a-z]{2})\.(?=[a-z]{2,}\b)", " dot ", text)                   # example.org
    text = re.sub(r"[*_^~\\|<>=+%°#$€£¥₹¢×÷]", lambda m: f" {SIGNS.get(m[0], '')} ", text)
    text = re.sub(r"(?<=\w)/(?=\w)", " ", text).replace("/", " ")
    text = "".join(" " if c.isspace() else c for c in text if (c.isprintable() or c.isspace()) and not 0xE000 <= ord(c) <= 0xF8FF)
    text = re.sub(r"\b([Tt]he)\s+the\b", r"\1", re.sub(r"\s+", " ", text))
    text = re.sub(r"\s+([.,;:!?…])", r"\1", text)
    text = re.sub(r"([.,;:!?])(?:\s*,)+", r"\1", text)
    return re.sub(r"([.!?])\.(?!\.)", r"\1", text).strip()


@lru_cache(maxsize=2)
def _rules(day_first: bool) -> R.Normalizer:
    return R.Normalizer(prefer_day_first=day_first)


def _by_rule(text: str, day_first: bool) -> str:
    for pattern, change in OURS:
        text = pattern.sub(change, text)
    return _tidy(_rules(day_first).rewrite(text))


def _careful(piece: str, day_first: bool) -> str:
    try:
        spoken = _by_rule(piece, day_first)
        if proven(piece, spoken):
            return spoken
    except Exception:                                      # a rule tripped over odd text: read it plainly
        pass
    return plainly(piece)


def speak_numbers(text: str, *, day_first: bool = True) -> str:
    """`text` with every number, sign and short form written out. `day_first`: how to read 09/10 when the text itself does not show it."""
    text = re.sub(r"(?<=[^\W\d])([\"'”’)]?)\s+[-–−]{1,2}\s+(?=[^\W\d]|[\"'“‘(])", r"\1 — ", text)     # a dash between words is a pause
    if not NEEDS_WORK.search(text):                        # nothing to do, and nothing to break
        return text
    text = re.sub(r"[^\x00-\x7f]", lambda m: str(R.unicodedata.digit(m[0])) if m[0].isdecimal() else m[0], text)      # digits of other scripts
    text = text.replace("−", "-") if re.search(r"(?:^|\s)−\d", text) and not re.search(r"\d\s−\s?\d", text) else text
    try:
        spoken = _by_rule(text, day_first)
        if proven(text, spoken):
            return spoken
    except Exception:
        pass
    # Something got lost. Keep the sentences that are proven, and look at the others piece by piece.
    sentences = re.split(r"(?<=[.!?])\s+(?=\S)", text)
    if len(sentences) > 1:
        return " ".join(speak_numbers(s, day_first=day_first) for s in sentences)
    return " ".join(_careful(p, day_first) if re.search(r"[^A-Za-z\s,;:!?'\"().]", p) else p for p in text.split())
