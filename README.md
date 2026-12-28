<h1 align="center">SVARANVA-1: tiny offline text-to-speech</h1>

<p align="center"><strong>Small model. Mighty voice.</strong></p>

<p align="center">
<a href="LICENSE"><img src="https://img.shields.io/badge/License-Apache_2.0-E32135" alt="Licence: Apache 2.0"></a>
<img src="https://img.shields.io/badge/Python-3.10_to_3.12-111113" alt="Python 3.10 to 3.12">
<img src="https://img.shields.io/badge/Runtime-ONNX-111113" alt="Runs with ONNX Runtime">
<a href="https://huggingface.co/Abhitodan/svaranva-1-voice"><img src="https://img.shields.io/badge/Hugging_Face-Model-111113" alt="Model on Hugging Face"></a>
</p>

SVARANVA-1 is an open-source text-to-speech (TTS) model that turns English text into natural speech on an ordinary CPU. It needs no GPU, no cloud service and no internet, so your text stays on your computer.

| Model size | Word error rate | Speed | English voices |
|:---:|:---:|:---:|:---:|
| **2.59 MB** | **1.19 %** | **about 40× real time** | **5** |

*One hour of speech takes about 90 seconds on one Colab CPU core.*

<a href="https://huggingface.co/Abhitodan/svaranva-1-voice/resolve/main/assets/launch.mp4"><img src="docs/media/launch.gif" width="100%" alt="Film about SVARANVA-1, a 2.59 MB offline text-to-speech model: its size next to other models, how it reads times and prices, and its American and Indian English voices"></a>

<p align="center">
<a href="https://huggingface.co/Abhitodan/svaranva-1-voice/resolve/main/assets/launch.mp4"><b>▶ Play with sound</b></a> ·
<a href="#quick-start">Quick start</a> ·
<a href="#architecture">Architecture</a> ·
<a href="#benchmark">Benchmark</a> ·
<a href="https://huggingface.co/Abhitodan/svaranva-1-voice#listen-to-the-five-voices">Voice samples</a>
</p>

## Quick start

You need Python 3.10, 3.11 or 3.12. You do not need PyTorch.

```bash
git clone https://github.com/Abhitodan/svaranva-tts
cd svaranva-tts
pip install -r requirements.txt
python say.py "It is 14:30, and the ticket costs $4.50." --voice indian_woman
```

This writes `speech.wav`. All five voices are already in the repository.

### Text-to-speech in Python

```python
from svaranva_voice import Voice

voice = Voice()

# Save speech to a file
voice.save("hello.wav", "Good morning! Your order is ready.")

# Change the speaking style
voice.save("calm.wav", "Take a deep breath.", controls="calm")

# Use another voice
voice.save("man.wav", "Thanks for waiting.", voice="american_man")

# Play each piece while the next one is made
for piece in voice.stream("A longer text."):
    ...
```

### Voices and controls

| You want | Write |
|---|---|
| Another voice | `voice="american_woman"`, `"american_man"`, `"indian_woman"` or `"indian_man"` |
| A ready-made style | `controls="calm"`, `"lively"` or `"brisk"` |
| Your own style | `controls=(rate, pitch, range, energy)`, each from -1 to 1 |
| Faster or slower speech | `speed=1.2` |
| Your own pronunciation | `[Svaranva](/svɑɹˈɑnvə/)` in the text |
| American dates | `voice.read.day_first = False` reads 09/10 as September tenth |

<details>
<summary><strong>My Python is newer than 3.12</strong></summary>

[uv](https://docs.astral.sh/uv/) can get the right version for you. Run this, activate the environment, then install as above.

```bash
uv venv --python 3.12 --seed
```

</details>

## Architecture

<img src="docs/media/how-text-to-speech-works.png" width="860" alt="Diagram of the text-to-speech pipeline: text, reader, melody, voice colour and sound">

SVARANVA-1 learned to speak from a bigger model, Kokoro-82M (knowledge distillation). Most of its weights take 2 bits instead of 32 (quantization).

**[Read how it was built →](ARCHITECTURE.md)** Design, algorithms, training, and what did not work.

## Benchmark

<img src="docs/media/tts-benchmark-size-word-errors.png" width="860" alt="Chart comparing small text-to-speech models by file size and word error rate: SVARANVA-1 has 2.59 MB and 1.19 percent, next to Paradee 8M, micro-voca, tiny-voca, NeuTTS mini, Phonon 31M and Kokoro-82M">

We measured SVARANVA-1 ourselves with the sentences and method of the [Open TTS Leaderboard](https://huggingface.co/spaces/hf-audio/open_tts_leaderboard). It is not an official entry. The other numbers are the published ones.

**[See all results and the method →](BENCHMARK.md)**

## What can I build with it?

- Offline voice assistants
- Screen readers and accessible apps
- E-book and article readers
- Learning tools and games
- Small and edge devices, where every megabyte counts

## Questions and answers

<details>
<summary><strong>How big is the whole download?</strong></summary>

| Part | Size |
|---|---:|
| Main voice | 2.59 MB |
| Dictionaries | 2.35 MB |
| Four extra voices | 2.92 MB |
| **Together** | **7.86 MB** |

The Python packages it needs are extra.

</details>

<details>
<summary><strong>Can it laugh, cry or whisper?</strong></summary>

Not yet. The styles change pace, pitch, melody and loudness. Rare names can also be mispronounced; you can write the pronunciation yourself.

</details>

<details>
<summary><strong>Is it a smaller alternative to Kokoro?</strong></summary>

For English, yes. It is 126 times smaller and gets nearly the same automated naturalness score (4.50 and 4.51). That is a computer's estimate, not a rating by listeners.

</details>

<details>
<summary><strong>Can I use it in a commercial product?</strong></summary>

Yes, under the Apache-2.0 licence. Keep the [LICENSE](LICENSE) and [NOTICE](NOTICE) files with it.

</details>

## Credits and licence

| Project | What it gave us |
|---|---|
| [Paradee-8M](https://huggingface.co/sahilmahendrakar/Paradee-8M-v1.3) | The starting weights |
| [Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M) | The teacher |
| [misaki](https://github.com/hexgrad/misaki) | How words are pronounced |
| [dizione](https://github.com/n4ze3m/dizione) | Rules for reading numbers |
| CMU Pronouncing Dictionary | More pronunciations |

Every source is listed in [NOTICE](NOTICE). SVARANVA-1 is free under the [Apache-2.0 licence](LICENSE).

Please tell listeners that the speech is made by a computer.
