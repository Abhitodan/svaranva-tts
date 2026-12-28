"""SVARANVA-1 Voice: a small English voice for the CPU. Made by tools/build_hf_release.py from the project's source.

    from svaranva_voice import Voice
    voice = Voice("path/to/this/folder")
    voice.save("hello.wav", "It is 14:30, and the ticket costs $4.50.")

Text to phonemes: misaki (Apache-2.0), installed separately. Numbers and dates: numbers.py, with rules from dizione (Apache-2.0).
"""

from __future__ import annotations

import gzip
import json
import re
import unicodedata
import wave
from collections.abc import Callable, Iterator, Sequence
from pathlib import Path
from typing import Any

import numpy as np
import onnxruntime as ort

from .numbers import speak_numbers

__all__ = ["RATE", "STYLES", "VOICES", "Voice"]


def read_json(path: str | Path) -> Any:
    return json.loads(Path(path).read_text(encoding="utf-8"))


def session(model: str | Path, threads: int = 1) -> ort.InferenceSession:
    options = ort.SessionOptions()
    options.intra_op_num_threads, options.inter_op_num_threads, options.log_severity_level = threads, 1, 3
    return ort.InferenceSession(str(model), options, providers=["CPUExecutionProvider"])


LETTERS = "^abcdefghijklmnopqrstuvwxyz'"


ROOM = 3


_SPECIAL = {"ß": "ss", "æ": "ae", "œ": "oe", "ø": "o", "đ": "d", "ð": "th", "þ": "th", "ł": "l", "ı": "i", "ħ": "h"}


_latin = (chr(n) for n in (*range(0xDF, 0x250), *range(0x1E00, 0x1F00)))


PLAIN = {c: plain for c in _latin if c == c.lower() and (plain := _SPECIAL.get(c) or "".join(x for x in unicodedata.normalize("NFKD", c) if x in LETTERS[1:]))}


def letters(word: str) -> list[int]:
    """The word in numbers from 1, without accents. Empty if it has letters of another script."""
    low = "".join(PLAIN.get(c, c) for c in word.replace("’", "'").lower())
    known = [1 + LETTERS.index(c) for c in low if c in LETTERS[1:]]
    if not known or any(c.isalpha() and c not in LETTERS for c in low):
        return []
    return [1, *known] if word[0].isupper() else known


def phonemes(places: Sequence[int], sounds: str) -> str:
    """What the network has written. 0 is an empty place, and the same phoneme in neighbouring places is only one."""
    return "".join(sounds[place - 1] for before, place in zip([0, *places], places) if place and place != before)


class Guess:
    """The exported network. A word goes in, its probable phonemes come out, or None if there is nothing to go by."""

    def __init__(self, folder: str | Path):
        self.graph, self.sounds = session(Path(folder) / "guess.onnx"), read_json(Path(folder) / "guess.json")["sounds"]

    def __call__(self, word: str) -> str | None:
        if not (ids := letters(word)):
            return None
        return phonemes(self.graph.run(None, {"letters": np.array([ids])})[0][0].tolist(), self.sounds) or None


FILE = "more_words.tsv.gz"


def load(folder: str | Path) -> dict[str, str]:
    file = Path(folder) / FILE
    return dict(line.split("\t") for line in gzip.decompress(file.read_bytes()).decode().splitlines()) if file.exists() else {}


FRAME, RATE = 300, 24000


ONSET = 10


CONTEXT, FADE = 4, 240


def stream_sound(render: Callable[..., np.ndarray], filters: np.ndarray, bursts: np.ndarray, f0: np.ndarray, noise: np.ndarray, *, first: int = 24, then: int = 160, start: int = 0) -> Iterator[np.ndarray]:
    """The sound of a planned sentence, from frame `start` on, in pieces of `first` and then `then` frames of 12.5 ms, the same as in one go.

    Every piece is made with CONTEXT frames more on both sides, which are thrown away. sound.onnx counts the phase of the
    pitch from its first frame, so that frame, which is never heard, gets the pitch that leads to the phase the whole
    sentence has there. Only the short bursts of noise are drawn anew in every piece; FADE samples hide the change.
    """
    n, a, tail = f0.shape[1], start, None
    phase = np.cumsum(f0[0].astype(np.float64) * FRAME / RATE)
    while a < n:
        b = min(n, a + (first if tail is None else then))
        left, right = max(0, a - CONTEXT), min(n, b + CONTEXT)
        pitch = f0[:, left:right].copy()
        if left:
            pitch[0, 0] = phase[left] % 1 * RATE / FRAME
        sound = render(filters[:, left:right], bursts[:, left:right], pitch, noise[:, left * FRAME:right * FRAME])[0]
        piece = sound[(a - left) * FRAME:(b - left) * FRAME].copy()
        if tail is not None:
            piece[:FADE] += (tail - piece[:FADE]) * np.linspace(1, 0, FADE, dtype=np.float32)
        tail = sound[(b - left) * FRAME:][:FADE].copy()
        yield piece
        a = b


FAMILIAR = 200


SHORTEST = 30


PAUSE = 0.25


WORD = re.compile(r"[^\W\d_]+(?:['’][^\W\d_]+)*")


MARKED = re.compile(r"(\[[^\[\]]*\]\([^()]*\))")


LAST_LETTER = re.compile(r"(?<=\s)([A-Z]|\[A\]\(/ˈA/\))\.(?=\s*$)")


TWO_WORDS = re.compile(r"[A-Z][a-z]{2,}")


LETTER_A = re.compile(r"\bA\b(?! (?:half|quarter|third|hundred|thousand|million)\b)")


def letter_a(written: str, said: str) -> str:
    """Marks an A that belongs to a code, so that it is not read like the word in "a cat"."""
    if not re.search(r"[A-Z\d]A|A[A-Z\d]|[a-z]\.[a-z]|\d ?a(?:m\b|\b)", written) or MARKED.search(said):
        return said
    word = re.search(r"\bA\b", written)                      # then only between other letters, or behind a number at the end of a part
    near = re.compile(r"\bA\b(?= [A-Z]\b)|(?<=\b[A-Z] )A\b|(?<=[a-z] )A\b(?![ ]\w)")
    return (near if word else LETTER_A).sub("[A](/ˈA/)", said)


def speakable(text: str, *, day_first: bool = True) -> str:
    """Numbers, dates, money and codes as words, see numbers.py. What the user has marked stays as it is."""
    parts = MARKED.split(text)
    if len(parts) == 1:
        return speak_numbers(text, day_first=day_first)
    out = []
    for i, part in enumerate(parts):
        lead, tail = re.match(r"\s*", part)[0], re.search(r"\s*$", part)[0]
        out.append(part if i % 2 or not part.strip() else lead + speak_numbers(part.strip(), day_first=day_first) + tail)
    return "".join(out)


class Reader:
    """misaki's dictionary and rules for American English, from text to phonemes. Words it does not know are looked up in `more`, see more_words.py.
    What is not there either goes to `guess`, and is then listed in `guessed`.
    `tokens` are the pieces of the last text with their phonemes."""

    day_first = True                                       # 09/10 is the ninth of October, unless the text shows otherwise

    def __init__(self, guess: Callable[[str], str | None] | None = None, *, lang: str = "en", more: dict[str, str] | None = None):
        from misaki import en
        self.guess, self.guessed, self.lang, self.more = guess, [], lang, more or {}
        self.convert = en.G2P(trf=False, british=False, fallback=self._unknown if guess or more else None)

    _PREFIXES = (("un", "ʌn"), ("re", "ɹi"), ("non", "nɑn"), ("pre", "pɹi"), ("sub", "sʌb"), ("anti", "ænti"))
    _SUFFIXES = (("ness", "nəs"), ("ment", "mənt"), ("able", "əbəl"), ("less", "ləs"), ("ful", "fʊl"), ("ly", "li"), ("ing", "ɪŋ"), ("ed", "d"))

    def _unknown(self, token: Any) -> tuple[str, int]:
        parts = WORD.findall(token.text)
        if len(parts) > 1:                                    # only one of them may be unknown
            return "".join(self.convert(p)[0] for p in parts), 1
        name = parts[0].removesuffix("'s").removesuffix("’s") if parts else ""
        if not name:
            return self.convert.unk, 1
        if said := self.more.get(name.lower().replace("’", "'")):
            return said if name == parts[0] else self.convert.lexicon._s(said), 1
        if len(both := TWO_WORDS.findall(name)) > 1 and "".join(both) == name:      # TogiNet, but not McDonald
            return "".join(self.convert(p)[0] for p in both) if name == parts[0] else self.convert.lexicon._s("".join(self.convert(p)[0] for p in both)), 1
        # Morphological affix fallback against misaki's known dictionary before neural Guess
        low = name.lower()
        for pre, pre_ipa in self._PREFIXES:
            if low.startswith(pre) and len(low) - len(pre) >= 3:
                stem_ipa, _ = self.convert(low[len(pre):])
                if stem_ipa and self.convert.unk not in stem_ipa:
                    out = pre_ipa + stem_ipa
                    return out if name == parts[0] else self.convert.lexicon._s(out), 1
        for suf, suf_ipa in self._SUFFIXES:
            if low.endswith(suf) and len(low) - len(suf) >= 3:
                stem = low[:-len(suf)]
                if stem.endswith("i"):                          # "queried" comes from "query", "happiness" from "happy"
                    stem = stem[:-1] + "y"
                stem_ipa = self.more.get(stem) or self.convert(stem)[0]
                if stem_ipa and self.convert.unk not in stem_ipa:
                    out = self.convert.lexicon._ed(stem_ipa) if suf == "ed" else stem_ipa + suf_ipa
                    return out if name == parts[0] else self.convert.lexicon._s(out), 1
        if self.guess is None or (said := self.guess(name)) is None:
            return self.convert.unk, 1
        self.guessed.append(name)
        return said if name == parts[0] else self.convert.lexicon._s(said), 1

    def __call__(self, text: str) -> str:
        self.guessed.clear()
        said, self.tokens = self.convert(LAST_LETTER.sub(r"\1 .", letter_a(text, speakable(text, day_first=self.day_first))))
        if unknown := [w.text for w in self.tokens if (w.phonemes is None or self.convert.unk in w.phonemes) and any(c.isalnum() for c in w.text)]:
            raise ValueError(f"not in the dictionary: {', '.join(unknown)}. Add the pronunciation like this: [Svaranva](/svɑɹˈɑnvə/)")
        return said.removesuffix(" .") + "." if said.endswith(" .") else said


def pieces(phonemes: str, most: int = FAMILIAR) -> list[str]:
    """Whole sentences, together as long as they fit. A sentence that is too long is cut after a late comma, or else between two words."""
    parts: list[str] = []
    for sentence in re.split(r"(?<=[.!?…])\s+", phonemes.strip()):
        while len(sentence) > most:
            cut = max(sentence.rfind(mark, most // 3, most) for mark in ",;:—") + 1 or sentence.rfind(" ", 0, most) + 1 or most
            parts.append(sentence[:cut].strip())
            sentence = sentence[cut:].strip()
        if parts and len(parts[-1]) + 1 + len(sentence) <= most:
            parts[-1] += f" {sentence}"
        else:
            parts.append(sentence)
    return parts


def opening(phonemes: str) -> list[str]:
    """Like `pieces`, but the first sentence stands alone, so that it can be heard before the others are planned."""
    first, *rest = re.split(r"(?<=[.!?…])\s+", phonemes.strip())
    while rest and len(first) < SHORTEST:                                       # the voice does not know texts of one word
        first += f" {rest.pop(0)}"
    return pieces(first) + (pieces(" ".join(rest)) if rest else [])


STYLES = {"calm": (-0.6, -0.4, -0.4, -0.4), "lively": (0.3, 0.5, 0.9, 0.3), "brisk": (0.9, 0.1, 0, 0.2)}          # rate, pitch, range, energy
VOICES = ("svaranva", "american_woman", "american_man", "indian_woman", "indian_man")          # the first is the voice of the benchmark


class Voice:
    """Speaks English text. 24 kHz, one channel, numbers from -1 to 1."""

    def __init__(self, folder: str | Path = Path(__file__).resolve().parents[1], threads: int = 1, seed: int | None = None):
        folder = Path(folder)
        self._folder, self._threads, self._models, self._sound = folder, threads, {}, session(folder / "sound.onnx", threads)
        self._ids, self.read, self._random = read_json(folder / "phonemes.json"), Reader(Guess(folder), more=load(folder)), np.random.default_rng(seed)

    def __call__(self, text: str, speed: float = 1.0, controls: str | Sequence[float] = (0, 0, 0, 0), voice: str = "svaranva") -> np.ndarray:
        """speed: 0.7 to 1.4 sounds best. controls: calm, lively or brisk, or rate, pitch, range, energy; 0 leaves the voice as it is, 1 is a clear change. voice: one of VOICES."""
        pause, sounds = np.zeros(round(PAUSE * RATE), np.float32), []
        for piece in pieces(self._phonemes(text)):
            read, noise, filters, bursts = self._plan(piece, speed, controls, voice)
            sounds += [self._render(filters, bursts, read["f0"], noise)[0], pause]
        return np.concatenate(sounds[:-1])

    def stream(self, text: str, speed: float = 1.0, controls: str | Sequence[float] = (0, 0, 0, 0), voice: str = "svaranva") -> Iterator[np.ndarray]:
        """The same in pieces that can be played while the next ones are made."""
        for i, piece in enumerate(opening(self._phonemes(text))):
            if i:
                yield np.zeros(round(PAUSE * RATE), np.float32)
            read, noise, filters, bursts = self._plan(piece, speed, controls, voice)
            yield from stream_sound(self._render, filters, bursts, read["f0"], noise, start=0 if i else max(0, 2 * int(read["frames"][0, 0]) - ONSET))

    def save(self, file: str | Path, text: str, speed: float = 1.0, controls: str | Sequence[float] = (0, 0, 0, 0), voice: str = "svaranva") -> None:
        sound = (np.clip(self(text, speed, controls, voice), -1, 1) * 32767).astype("<i2")
        with wave.open(str(file), "wb") as out:
            out.setnchannels(1)
            out.setsampwidth(2)
            out.setframerate(RATE)
            out.writeframes(sound.tobytes())

    def _phonemes(self, text: str) -> str:
        if not text.strip():
            raise ValueError("there is no text to say")
        return self.read(text)

    def _pair(self, voice: str) -> tuple[ort.InferenceSession, ort.InferenceSession, dict]:
        """The two models that differ between voices, loaded when first used."""
        if voice not in VOICES:
            raise ValueError(f"voice must be one of {', '.join(VOICES)}")
        number = VOICES.index(voice) - 1
        folder = self._folder / "four_voices" if number >= 0 else self._folder
        if folder not in self._models:
            self._models[folder] = tuple(session(folder / f"{name}.onnx", self._threads) for name in ("prosody", "decoder"))
        return *self._models[folder], {"voice_id": np.array([number], np.int64)} if number >= 0 else {}

    def _plan(self, piece: str, speed: float, controls: str | Sequence[float], voice: str) -> tuple:
        prosody, decoder, who = self._pair(voice)
        controls = STYLES[controls] if isinstance(controls, str) else controls
        if unknown := sorted(set(piece) - self._ids.keys()):
            raise ValueError(f"not in the phoneme inventory: {' '.join(unknown)}")
        ids, names = np.array([[0, *(self._ids[p] for p in piece), 0]]), ["frames", "f0", "energy", "content"]
        read = dict(zip(names, prosody.run(names, {"ids": ids, "controls": np.array([controls], np.float32), "speed": np.array([speed], np.float32), **who})))
        noise = self._random.standard_normal((1, read["f0"].shape[1] * FRAME), np.float32)
        return read, noise, *decoder.run(["filters", "bursts"], {**{name: read[name] for name in ("content", "f0", "energy")}, **who})

    def _render(self, filters: np.ndarray, bursts: np.ndarray, f0: np.ndarray, noise: np.ndarray) -> np.ndarray:
        return self._sound.run(["audio"], {"filters": filters, "bursts": bursts, "f0": f0, "noise": noise})[0]
