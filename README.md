# SVARANVA-1: tiny offline text-to-speech (TTS) in 2.59 MB

<a href="docs/media/launch.mp4"><img src="docs/media/svaranva-1-tiny-text-to-speech.png" alt="SVARANVA-1 poster with a red feather: a 2.59 MB open-source text-to-speech model with 5 English voices, no internet and no graphics card needed" width="100%"></a>

<p align="center">
<a href="docs/media/launch.mp4"><b>▶ Watch the film</b></a> ·
<a href="#listen-to-the-five-voices">Voices</a> ·
<a href="#quick-start-text-to-speech-in-python">Quick start</a> ·
<a href="#how-does-text-to-speech-fit-into-259-mb">How it works</a> ·
<a href="#benchmark-small-tts-models-compared">Benchmark</a> ·
<a href="https://huggingface.co/Abhitodan/svaranva-1-voice">Hugging Face</a>
</p>

SVARANVA-1 is an open-source text-to-speech model that turns English text into natural speech. It runs on an ordinary CPU, works offline and needs no graphics card. The main voice is 2.59 MB, about the size of one phone photo.

- **Tiny:** 126 times smaller than Kokoro-82M (327 MB)
- **Fast:** one hour of speech in about 90 seconds, on one Colab CPU core
- **Private:** your text stays on your computer
- **Clear:** 1.19 % word error rate, the share of words a computer mishears
- **Free:** Apache-2.0, commercial use allowed

<img src="docs/media/offline-cpu-text-to-speech-features.png" width="100%" alt="SVARANVA-1 features: five English voices, fast on a CPU, private because it works offline, no graphics card needed">

## Watch the demo

<a href="docs/media/launch.mp4"><img src="docs/media/launch.gif" width="800" alt="Demo of SVARANVA-1 text-to-speech: file size, reading times and prices, and four English voices"></a>

Click the picture to watch it with sound. SVARANVA-1 speaks every word.

## Listen to the five voices

<a href="docs/media/voice_svaranva.mp4"><img src="docs/media/voice_svaranva.png" width="720" alt="Play the main text-to-speech voice, an American woman"></a><br>
<a href="docs/media/voice_american_woman.mp4"><img src="docs/media/voice_american_woman.png" width="720" alt="Play the American English female voice"></a><br>
<a href="docs/media/voice_american_man.mp4"><img src="docs/media/voice_american_man.png" width="720" alt="Play the American English male voice"></a><br>
<a href="docs/media/voice_indian_woman.mp4"><img src="docs/media/voice_indian_woman.png" width="720" alt="Play the Indian English female voice"></a><br>
<a href="docs/media/voice_indian_man.mp4"><img src="docs/media/voice_indian_man.png" width="720" alt="Play the Indian English male voice"></a><br>
<a href="docs/media/voice_numbers.mp4"><img src="docs/media/voice_numbers.png" width="720" alt="Play a sentence with a time, a price and a percentage"></a>

The last one reads: *"The train leaves at 14:30 from platform 3B. A ticket costs $4.50, and 25% of the seats are still free."*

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

## How does text-to-speech fit into 2.59 MB?

<img src="docs/media/how-text-to-speech-works.png" width="860" alt="Diagram of the text-to-speech pipeline: text, reader, melody, voice colour and sound">

A voice is a buzz from the vocal cords, some breath, and a mouth that shapes both. SVARANVA-1 calculates the buzz and the breath with plain maths. Its neural network only learns the melody and the shapes, so it can be small.

**It learned from a bigger model.** Kokoro-82M read 6,368 sentences, and our small model practised until it sounded nearly the same. This is called knowledge distillation.

<img src="docs/media/how-the-model-learned.png" width="860" alt="Diagram of knowledge distillation: a small text-to-speech model learns from a bigger teacher in five steps">

**Its weights are stored in very few bits.** A model is a long list of numbers, which normally take 32 bits each. Most of ours take 2, and the model learned to speak well with them.

<img src="docs/media/model-size-2-bit-weights.png" width="860" alt="Chart: the text-to-speech model shrinks from 31.25 MB to 2.59 MB with 2-bit weights">

**[Read the full story of how it was built →](ARCHITECTURE.md)** Design, algorithms, training, and what did not work.

## Benchmark: small TTS models compared

<img src="docs/media/tts-benchmark-size-word-errors.png" width="860" alt="Chart comparing small text-to-speech models by file size and word error rate: SVARANVA-1 is the smallest at 2.59 MB with 1.19 percent">

Among the 57 entries of the [Open TTS Leaderboard](https://huggingface.co/spaces/hf-audio/open_tts_leaderboard) on 28 December 2026, no other voice with fewer than 2 % word errors has a file this small.

| Model | File size | Word error rate ↓ | Naturalness ↑ |
|---|---:|---:|---:|
| **SVARANVA-1** | **2.59 MB** | 1.19 % | 4.50 |
| Paradee 8M, our starting point | 8 MB | 1.93 % | 4.38 |
| micro-voca | 12 MB | 1.11 % | 4.53 |
| tiny-voca | 21 MB | 1.10 % | **4.55** |
| NeuTTS mini | 79 MB | **1.07 %** | 4.40 |
| Phonon 31M | 103 MB | 1.66 % | 4.45 |
| Kokoro-82M | 327 MB | 1.84 % | 4.51 |

We measured SVARANVA-1 ourselves with the leaderboard's sentences and method. It is not an official entry. The other numbers are the published ones. Naturalness is a computer's estimate from 1 to 5, not a listener's rating. [All results and the method](BENCHMARK.md).

## What can I build with it?

- Apps that read aloud: articles, e-books, messages
- Voice assistants that work without the internet
- Screen readers and learning tools
- Games and small devices, where every megabyte counts

## Questions and answers

**Does it work offline?** Yes. After the installation it needs no internet.

**Do I need a GPU?** No. It runs on the CPU with ONNX Runtime.

**Can I use it in a commercial product?** Yes. The Apache-2.0 licence allows it. Keep the [LICENSE](LICENSE) and [NOTICE](NOTICE) files with it.

**How big is the whole download?** The main voice is 2.59 MB, its dictionaries 2.35 MB, and the four extra voices 2.92 MB together. The Python packages it needs are extra.

**Which languages does it speak?** English, with American and Indian voices.

**Can it laugh, cry or whisper?** Not yet. The styles change pace, pitch and melody. Rare names can also be mispronounced; you can write the pronunciation yourself.

**Is it a smaller alternative to Kokoro?** For English, yes. It learned from Kokoro, is 126 times smaller, and gets nearly the same automated naturalness score (4.50 and 4.51).

<img src="docs/media/svaranva-pattern.png" width="100%" alt="SVARANVA brand pattern of feathers and sound waves">

## Credits and licence

SVARANVA-1 is free under the [Apache-2.0 licence](LICENSE). It builds on [Paradee-8M](https://huggingface.co/sahilmahendrakar/Paradee-8M-v1.3), the starting weights, and [Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M), the teacher. [misaki](https://github.com/hexgrad/misaki), [dizione](https://github.com/n4ze3m/dizione) and the CMU Pronouncing Dictionary help it read. Every source is listed in [NOTICE](NOTICE).

Please tell listeners that the speech is made by a computer.
