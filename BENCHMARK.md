# Text-to-speech benchmark, 28 December 2026

2,241 sentences from the five English sets of the [Open TTS Leaderboard](https://huggingface.co/spaces/hf-audio/open_tts_leaderboard). We ran our main voice and the published recordings of the top three through the same judges. These are our own measurements, not a leaderboard submission, so they differ slightly from the published numbers.

| | SVARANVA-1 | NeuTTS mini | tiny-voca | micro-voca | Real people* |
|---|---:|---:|---:|---:|---:|
| Word error rate, Qwen3-ASR | 1.19 % | **1.09 %** | 1.13 % | 1.16 % | 1.05 % |
| Word error rate, Whisper large-v3-turbo | 1.52 % | 1.50 % | 1.34 % | **1.33 %** | 1.15 % |
| Naturalness, UTMOS (1 to 5) | 4.50 | 4.40 | **4.54** | 4.53 | 4.30 |
| Sound quality, DNSMOS (1 to 5), 153 sentences | **3.47** | 3.28 | 3.23 | 3.23 | 3.23 |
| Speed on one core, times real time | 42 | not run | 43 | **54** | |

*100 recordings.

## What this shows

- **Words:** the top three are slightly ahead. With Qwen3-ASR the gap is within the margin of error. With Whisper only micro-voca's lead (0.19 points) is outside it.
- **Sound:** both sound judges put SVARANVA-1 above NeuTTS mini. Against tiny-voca and micro-voca they disagree.
- **Limits of the judges:** both rate recordings of real people below our voice, so a higher score does not mean "more human". Only listeners can judge that.
- **Size:** 2.59 MB against 79, 21 and 12 MB.

## The four extra voices

150 new sentences each, next to Kokoro-82M, the model that taught them. The words were checked with Whisper base, a smaller recogniser, so these word numbers cannot be compared with the table above.

| Voice | Naturalness, ours / Kokoro | Words wrong, ours / Kokoro |
|---|---:|---:|
| American woman | 4.50 / 4.51 | 5.8 / 5.9 % |
| American man | 4.46 / 4.47 | 6.1 / 5.8 % |
| Indian woman | 4.42 / 4.43 | 6.9 / 6.9 % |
| Indian man | 4.33 / 4.37 | 7.6 / 7.9 % |

Speed was measured on a Colab server and will differ on your computer.
