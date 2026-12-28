# SVARANVA-1: tiny offline text-to-speech (TTS) in 2.59 MB

SVARANVA-1 is an open-source text-to-speech model that turns English text into natural speech on an ordinary CPU.

<a href="https://huggingface.co/Abhitodan/svaranva-1-voice/resolve/main/assets/launch.mp4"><img src="docs/media/launch.gif" width="100%" alt="Film about SVARANVA-1, a 2.59 MB offline text-to-speech model: its size next to other models, how it reads times and prices, and its American and Indian English voices"></a>

<p align="center">
<a href="https://huggingface.co/Abhitodan/svaranva-1-voice/resolve/main/assets/launch.mp4"><b>▶ Play with sound</b></a> (28 seconds) ·
<a href="#quick-start-text-to-speech-in-python">Quick start</a> ·
<a href="#how-does-it-work">How it works</a> ·
<a href="#benchmark-small-tts-models-compared">Benchmark</a> ·
<a href="https://huggingface.co/Abhitodan/svaranva-1-voice#listen-to-the-five-voices">More samples</a>
</p>

- **Fast:** one hour of speech in about 90 seconds, on one Colab CPU core
- **Clear:** 1.19 % word error rate, the share of words a computer mishears
- **Private:** your text stays on your computer

## Quick start: text-to-speech in Python

You need Python 3.10, 3.11 or 3.12. You do not need PyTorch.

```bash
git clone https://github.com/Abhitodan/svaranva-tts
cd svaranva-tts
pip install -r requirements.txt
python say.py "It is 14:30, and the ticket costs $4.50." --voice indian_woman
```

This writes `speech.wav`. The voices are already in the repository.

In your own program:

```python
from svaranva_voice import Voice

voice = Voice()
voice.save("hello.wav", "Good morning! Your order is ready.")
voice.save("calm.wav", "Take a deep breath.", controls="calm")
voice.save("man.wav", "Thanks for waiting.", voice="american_man")

for piece in voice.stream("A longer text."):    # play each piece while the next one is made
    ...
```

| You want | Write |
|---|---|
| Another voice | `voice="american_woman"`, `"american_man"`, `"indian_woman"` or `"indian_man"` |
| A ready-made style | `controls="calm"`, `"lively"` or `"brisk"` |
| Your own style | `controls=(rate, pitch, range, energy)`, each from -1 to 1 |
| Faster or slower speech | `speed=1.2` |
| Your own pronunciation | `[Svaranva](/svɑɹˈɑnvə/)` in the text |
| American dates | `voice.read.day_first = False` reads 09/10 as September tenth |

<details>
<summary>My Python is newer than 3.12</summary>

[uv](https://docs.astral.sh/uv/) can get the right version for you: `uv venv --python 3.12 --seed`. Activate it, then install as above.

</details>

## How does it work?

<img src="docs/media/how-text-to-speech-works.png" width="860" alt="Diagram of the text-to-speech pipeline: text, reader, melody, voice colour and sound">

It learned to speak from a bigger model, Kokoro-82M (knowledge distillation), and most of its weights take only 2 bits instead of 32 (quantization).

**[Read how it was built →](ARCHITECTURE.md)** Design, algorithms, training, and what did not work.

## Benchmark: small TTS models compared

<img src="docs/media/tts-benchmark-size-word-errors.png" width="860" alt="Chart comparing small text-to-speech models by file size and word error rate: SVARANVA-1 has 2.59 MB and 1.19 percent, next to Paradee 8M, micro-voca, tiny-voca, NeuTTS mini, Phonon 31M and Kokoro-82M">

We measured SVARANVA-1 ourselves with the sentences and method of the [Open TTS Leaderboard](https://huggingface.co/spaces/hf-audio/open_tts_leaderboard). It is not an official entry. The other numbers are the published ones.

**[See all results and the method →](BENCHMARK.md)**

## What can I build with it?

- Apps that read aloud: articles, e-books, messages
- Voice assistants that work without the internet
- Screen readers and learning tools
- Games and small devices, where every megabyte counts

## Questions and answers

**How big is the whole download?** The main voice is 2.59 MB, its dictionaries 2.35 MB, and the four extra voices 2.92 MB together. The Python packages it needs are extra.

**Can it laugh, cry or whisper?** Not yet. The styles change pace, pitch and melody. Rare names can also be mispronounced; you can write the pronunciation yourself.

**Is it a smaller alternative to Kokoro?** For English, yes. It gets nearly the same automated naturalness score (4.50 and 4.51).

**Can I use it in a commercial product?** Yes. Keep the [LICENSE](LICENSE) and [NOTICE](NOTICE) files with it.

## Credits and licence

SVARANVA-1 is free under the [Apache-2.0 licence](LICENSE). It builds on [Paradee-8M](https://huggingface.co/sahilmahendrakar/Paradee-8M-v1.3), the starting weights, and [Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M), the teacher. [misaki](https://github.com/hexgrad/misaki), [dizione](https://github.com/n4ze3m/dizione) and the CMU Pronouncing Dictionary help it read. Every source is listed in [NOTICE](NOTICE).

Please tell listeners that the speech is made by a computer.
