<h1 align="center">SVARANVA-1: tiny offline text-to-speech</h1>

<p align="center"><strong>Small model. Mighty voice.</strong></p>

<p align="center">
<a href="LICENSE"><img src="https://img.shields.io/badge/License-Apache_2.0-E32135" alt="Licence: Apache 2.0"></a>
<a href="https://github.com/Abhitodan/svaranva-tts/releases/latest"><img src="https://img.shields.io/badge/Windows_App-18.3_MB_Single_EXE-E32135" alt="Download Windows App"></a>
<img src="https://img.shields.io/badge/Rust-Native_App-111113" alt="Pure Rust Windows App">
<img src="https://img.shields.io/badge/Python-3.10_to_3.12-111113" alt="Python 3.10 to 3.12">
<a href="https://huggingface.co/Abhitodan/svaranva-1-voice"><img src="https://img.shields.io/badge/Hugging_Face-Model-111113" alt="Model on Hugging Face"></a>
</p>

SVARANVA-1 is an open-source text-to-speech (TTS) model that turns English text into natural speech on an ordinary CPU. It needs no GPU, no cloud service and no internet, so your text stays on your computer.

| Model size | Word error rate | Speed | English voices |
|:---:|:---:|:---:|:---:|
| **2.59 MB** | **1.19 %** | **40×–140× real time** | **5** |

*One hour of speech takes about 90 seconds on one Colab CPU core, and under 30 seconds in the native Rust app on a laptop CPU.*

https://github.com/user-attachments/assets/6aded613-fc86-49ca-a9d7-81d784eccd4b

<p align="center">
<a href="#free-windows-app-just-download-and-run">Free Windows app</a> ·
<a href="#inline-tags-and-enhance-text">Enhance &amp; tags</a> ·
<a href="#quick-start-python">Python quick start</a> ·
<a href="#architecture">Architecture</a> ·
<a href="#benchmark">Benchmark</a> ·
<a href="https://huggingface.co/Abhitodan/svaranva-1-voice#listen-to-the-five-voices">Voice samples</a>
</p>

## Free Windows app (just download and run)

**You do not need an LLM, Python, a graphics card, an account, or any setup.** Just download one free file, double-click it, write what you want to hear, and save your audio.

<p align="center">
<a href="https://github.com/Abhitodan/svaranva-tts/releases/latest/download/Svaranva.exe"><img src="https://img.shields.io/badge/Download_Svaranva.exe-18.3_MB_·_Free_for_Windows_10%2F11-E32135?style=for-the-badge" alt="Download Svaranva.exe (18.3 MB, Free)"></a>
&nbsp;
<a href="https://github.com/Abhitodan/svaranva-tts/releases/download/v0.1.0/svaranva-app-showcase-1080p.mp4"><img src="https://img.shields.io/badge/Watch_1080p_App_Demo-With_Real_5--Voice_Audio-111113?style=for-the-badge" alt="Watch 1080p App Demo with Sound"></a>
</p>

<a href="https://github.com/Abhitodan/svaranva-tts/releases/download/v0.1.0/svaranva-app-showcase-1080p.mp4"><img src="docs/media/windows-app-demo.gif" width="860" alt="Animated overview of the SVARANVA Windows app: Enhance Text, inline whisper and stress tags, 4-voice Dialogue Script mode, live waveform Read-Along, and Dark Mode"></a>

<sub>Click the preview above to watch the full 1080p showcase film with real 5-voice audio (every voice in the film is generated offline by <code>Svaranva.exe</code> itself).</sub>

### Application overview

- **Download and double-click — nothing to install:** all 5 voices, dictionaries, number reader and ONNX Runtime are baked inside the single `18.3 MB` `Svaranva.exe`. No LLM download, no API key, no subscription, no internet.
- **5 built-in voices on your CPU:** Svaranva (main), Clara (US woman), Daniel (US man), Kavya (Indian woman) and Arjun (Indian man) — **126×–165× real time** (`~55 ms` for a 7.5-second sentence).
- **Multi-voice Dialogue Script mode:** write a back-and-forth conversation, assign a different voice, style and pause to every line, and render the whole dialogue into one audio track.
- **One-click Enhance Text & inline tags:** automatically cleans Markdown/chat text and adds editable delivery tags (`[lively]`, `[calm]`, `[whisper]`, `[firm]`, `((stress))`, `[pause:0.4]`).
- **Interactive waveform, Read-Along & export:** scrub the waveform, click any word to jump playback, toggle **Light / Dark mode** (`#FFFFFF` / `#E32135` / `#111113`), and save **24 kHz studio WAV** or word-synced **SRT subtitles**.

<details>
<summary><strong>Static full-resolution app screenshot</strong></summary>

<img src="docs/media/windows-app.png" width="860" alt="SVARANVA standalone Rust Windows app showing the five embedded voices, Enhance Text, inline performance tags, interactive waveform, and acoustic controls">

</details>

### Inline tags and Enhance Text

Click **Enhance Text** inside the app to clean Markdown/chat formatting and automatically insert editable performance directions, or insert any tag inline:

| Tag | Effect (physical source-filter & prosody shaping) |
|---|---|
| `[lively]`, `[calm]`, `[slow]`, `[brisk]`, `[normal]` | Shifts speaking pace, pitch melody and energy mid-script |
| `[whisper]` | Suppresses vocal-cord harmonics and lifts filtered breath for a real breathy whisper |
| `[warm]`, `[firm]`, `[sad]`, `[fearful]` | Reshapes harmonic slope, breathiness and subtle `5.8 Hz` vocal tremor |
| `((word))` / `(((word)))` | Stresses a specific word (`+2.6` to `+3.8` semitones, `+3` to `+4.2 dB`) |
| `[pause:0.4]` | Inserts an exact silence between phrases (`0.05` to `4.0 s`) |
| `[Svaranva](/svɑɹˈɑnvə/)` | Overrides pronunciation with exact IPA |

*Honest note:* non-speech vocalizations (`[laugh]`, `[sigh]`, `[gasp]`, `[sob]`) cannot be synthesized by this duration-aligned `2.59 MB` model yet; the app never reads them aloud as literal words, replacing them with a brief pause and noting it in the status bar.

<details>
<summary><strong>Build the Rust Windows app from source</strong></summary>

Requires Rust 1.92+ and `onnxruntime.dll` (set `SVARANVA_ONNXRUNTIME` or place `onnxruntime.dll` in the repository root):

```bash
cargo build --release --manifest-path app/Cargo.toml
```

The single portable executable is written to `app/target/release/Svaranva.exe`.

</details>

## Quick start (Python)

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

- Offline desktop voice tools and script narration (`Svaranva.exe`)
- Offline voice assistants and air-gapped enterprise workflows
- Screen readers and accessible apps
- E-book, article and documentation readers
- Learning tools, games (with word-level timings) and edge devices

## Questions and answers

<details>
<summary><strong>How big is the whole download?</strong></summary>

| Part | Size |
|---|---:|
| Main voice | 2.59 MB |
| Dictionaries | 2.35 MB |
| Four extra voices | 2.92 MB |
| **Models + dictionaries together** | **7.86 MB** |
| **Standalone Windows app (`Svaranva.exe`, includes ONNX Runtime)** | **18.3 MB** |

</details>

<details>
<summary><strong>Can it laugh, cry or whisper?</strong></summary>

It can **whisper** (`[whisper]`), stress individual words (`((word))`), insert exact pauses (`[pause:0.4]`), and shift delivery (`[calm]`, `[lively]`, `[slow]`, `[warm]`, `[firm]`, `[sad]`) in the Rust app by physically shaping the source-filter harmonics and breath channel. True non-speech sounds such as laughter, crying, or gasps are not supported yet on this `2.59 MB` model. Rare names can be overridden directly with `[Name](/ipa/)`.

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
| [ort](https://github.com/pykeio/ort), [tao](https://github.com/tauri-apps/tao), [wry](https://github.com/tauri-apps/wry), [rfd](https://github.com/PolyMeilex/rfd) | Native Rust runtime & Windows desktop app (Apache-2.0 / MIT) |

Every source is listed in [NOTICE](NOTICE). SVARANVA-1 is free under the [Apache-2.0 licence](LICENSE).

Please tell listeners that the speech is made by a computer.
