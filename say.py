"""Speak from the command line:  python say.py "Good morning!" --voice indian_man --style calm --out speech.wav"""
import argparse

from svaranva_voice import STYLES, VOICES, Voice

p = argparse.ArgumentParser(description="Turn English text into speech.")
p.add_argument("text")
p.add_argument("--voice", default=VOICES[0], choices=VOICES)
p.add_argument("--style", default="normal", choices=["normal", *STYLES])
p.add_argument("--speed", type=float, default=1.0)
p.add_argument("--out", default="speech.wav")
a = p.parse_args()
Voice().save(a.out, a.text, a.speed, (0, 0, 0, 0) if a.style == "normal" else a.style, a.voice)
print("saved", a.out)
