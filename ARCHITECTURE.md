# How SVARANVA-1 works: a text-to-speech model in 2.59 MB

This page explains the design, the algorithms and the training of SVARANVA-1 in simple words. Technical terms are explained the first time they appear.

- [The idea](#the-idea)
- [From text to speech in five steps](#from-text-to-speech-in-five-steps)
- [How 7.8 million weights fit into 2.59 MB](#how-78-million-weights-fit-into-259-mb)
- [How the model was trained](#how-the-model-was-trained)
- [How it starts speaking quickly](#how-it-starts-speaking-quickly)
- [What we tried, and what we learned](#what-we-tried-and-what-we-learned)
- [Numbers for engineers](#numbers-for-engineers)

## The idea

Many neural text-to-speech models learn to draw every detail of the sound wave. That takes a big network.

A human voice is simpler than its sound wave. The vocal cords make a buzz, the breath adds noise, and the mouth shapes both. This is called a **source-filter model**. SVARANVA-1 calculates the buzz and the breath with plain maths, and uses its neural network only for the melody and the shapes. Less to learn means a smaller file.

## From text to speech in five steps

![Diagram of the text-to-speech pipeline: text, reader, melody, voice colour and sound](docs/media/how-text-to-speech-works.png)

The pitch line, the tone map and the sound bars in this picture come from the model itself, saying "The ticket costs $4.50."

### 1. Your text

Plain English. Nothing needs to be marked up.

### 2. The reader: from signs to sounds

- **Rules** turn signs into words. `14:30` becomes "fourteen thirty", `$4.50` becomes "four dollars and fifty cents", and `3B` becomes "three B".
- **Dictionaries** turn words into **phonemes**, the small sounds that make up speech.
- **A tiny network of 0.48 MB** guesses the sound of words that are in no dictionary, such as rare names.

### 3. The melody: how to say it

A small transformer and a recurrent network (LSTM) read all phonemes of the sentence and decide:

- how long each sound lasts, in steps of 25 milliseconds
- how high the voice is, 80 times a second
- how loud it is, 80 times a second

The styles *calm*, *lively* and *brisk* work here. They change pace, pitch, melody and loudness with only 128 extra weights.

### 4. The voice colour: the shape of each sound

A convolutional network (ConvNeXt blocks) draws the filters: curves over 80 tone bands, 160 times a second. They decide which tones are strong and which are weak. This is the difference between an "ah" and an "ee", and it is also what makes each voice recognisable.

### 5. The sound: plain maths

The last step has no learned weights. It mixes four things into 24 kHz audio:

1. a pulse that follows the planned pitch, like the vocal cords
2. steady noise, like the breath
3. noise that swells with each pulse, as in a real voice
4. very short bursts, for sounds like *t*, *k* and *p*

An inverse Fourier transform turns the result into the sound wave you hear.

## How 7.8 million weights fit into 2.59 MB

![Chart: the text-to-speech model shrinks from 31.25 MB to 2.59 MB with 2-bit weights](docs/media/model-size-2-bit-weights.png)

A neural network is a long list of numbers, called **weights**. They normally take 32 bits each. Ours mostly take 2.

- **Four levels.** A 2-bit weight can only be −1.5, −0.5, 0.5 or 1.5.
- **A shared volume knob.** Every 32 neighbouring weights share one scale, stored in one byte. It makes the four levels larger or smaller for that group.
- **More bits where they matter.** 83 % of the weights use 2 bits, 14 % use 3 bits, 2 % use 4 bits, and fewer than 1 % use more.
- **Learning with the small numbers.** Rounding a finished model this far loses detail. So the model is already rounded while it learns, and it learns to sound right that way. This is called **quantization-aware training**.

The automated naturalness score was 4.52 at 5.34 MB, and stayed at 4.52 at 2.59 MB.

## How the model was trained

![Diagram: a small text-to-speech model learns from a bigger teacher by knowledge distillation](docs/media/how-the-model-learned.png)

The method is called **knowledge distillation**: a small student learns from a bigger teacher.

| | Main voice | Four extra voices |
|---|---|---|
| Starting point | Paradee-8M v1.3 | Paradee-8M v1.3 |
| Teacher | Kokoro-82M | Kokoro-82M |
| Practice sentences | 6,368 | 3,000 for each voice |
| Training steps | 40,000 | 18,000 |
| Computer | one A100 GPU on Google Colab, about 4 hours | one L4 GPU on Google Colab |
| Result | 2.59 MB | 2.92 MB for all four |

No recordings of people were used to train the voices. The practice sentences come from English Wikipedia (WikiText-103), and the teacher read them aloud.

At each step the student says a short piece, and the difference to the teacher is measured in several ways:

- **Tone:** are the same frequencies strong?
- **Rhythm and pitch:** are length, melody and loudness the same?
- **Pulse:** is the buzz of the voice as clean?
- **A critic:** a second network tries to tell student and teacher apart. The student learns to fool it.
- **A listener:** HuBERT, a network trained on speech, hears both. The student is corrected until HuBERT hears nearly the same thing.

The listener made a clear difference. After 2,000 steps the naturalness score was 4.52 with it and 4.40 without it. The critic and HuBERT are only needed for training. They are not part of the download.

## How it starts speaking quickly

The melody of a sentence is planned as a whole, so it sounds like one thought. The sound is then made in small pieces, and the first piece plays while the next one is made. On one processor core, the typical time until the first sound leaves the model fell from 91 to 41 milliseconds.

## What we tried, and what we learned

| We tried | Result | Decision |
|---|---|---|
| Removing a third of the hidden neurons | Naturalness fell from 4.41 to 1.63 | Keep the neurons, use fewer bits |
| 1.4 million more weights for the sound | No reliable gain | Keep the smaller model |
| A new reader for times, prices and codes | Words misheard fell from 5.99 % to 1.23 % | Kept |
| A bigger dictionary for names and words | Words misheard fell to 1.19 % | Kept |
| Training the sound longer on strong feelings | A listener heard no difference | Not used |

The biggest gain in clear speech came from better reading, and it needed no training at all.

## Numbers for engineers

| Part | File | Size |
|---|---|---:|
| Melody | `prosody.onnx` | 1.46 MB |
| Voice colour | `decoder.onnx` | 1.09 MB |
| Sound, fixed maths | `sound.onnx` | 0.04 MB |
| Phoneme list | `phonemes.json` | under 0.01 MB |
| Dictionaries and word guesser | `english.tsv.gz`, `more_words.tsv.gz`, `guess.onnx`, `guess.json` | 2.35 MB |

- **Text model:** shared-weight transformer, 6 passes, 4 heads, width 256; bidirectional LSTM predictor, width 192
- **Voice model:** decoder width 480, depth 3; filter head with 4 ConvNeXt blocks, width 160
- **Weights:** 7,812,254 in the main voice
- **Harmonics:** all below 11 kHz, 64 at most
- **Runtime:** ONNX Runtime on the CPU, 24 kHz mono, no PyTorch
- **Training goals and their weights:** mel 3, spectrum 3, harmonicity 2, pulse 5, critic 1, feature matching 2, HuBERT 5, reading 1, content 2

The source-filter design comes from [Paradee](https://huggingface.co/sahilmahendrakar/Paradee-8M-v1.3), which builds on Kokoro and StyleTTS 2. Our work is the 2- to 5-bit training, the HuBERT listener, the style controls, the reader for real-life text (with rules from [dizione](https://github.com/n4ze3m/dizione)), the word guesser, the fast start and the four extra voices.
