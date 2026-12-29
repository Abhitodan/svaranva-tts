//! svaranva speak VOICE OUT.wav TEXT           write speech into a file
//! svaranva read VOICE                         turn every line of standard input into phonemes
//! svaranva words                              write out the numbers in every line of standard input
//! svaranva serve VOICE [THREADS]              answer requests from standard input until it ends
//! svaranva interrupt VOICE PHONEMES           measure how quickly speech stops

use std::io::{self, BufRead, Write};
use std::path::Path;
use std::time::{Duration, Instant};
use std::{env, fs, thread};

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use svaranva::folder::Folder;
use svaranva::numbers::speakable;
use svaranva::pieces::{opening, FAMILIAR};
use svaranva::player::player;
use svaranva::reader::{day_first, Reader};
use svaranva::sound::RATE;
use svaranva::voice::{engine, Speech, Voice};

fn main() -> Result<()> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["speak", voice, file, text] => speak(voice, file, text),
        ["read", voice] => read(voice),
        ["words"] => words(),
        ["serve", voice] => serve(voice, 1),
        ["serve", voice, threads] => serve(voice, threads.parse()?),
        ["interrupt", voice, phonemes] => interrupt(voice, phonemes),
        _ => bail!("use: svaranva speak VOICE OUT.wav TEXT | read VOICE | words | serve VOICE [THREADS] | interrupt VOICE PHONEMES"),
    }
}

fn speak(folder: &str, file: &str, text: &str) -> Result<()> {
    let engine = engine()?;
    let started = Instant::now();
    let folder = Folder::open(Path::new(folder))?;
    let (mut voice, mut reader) = (Voice::load(&folder, &engine, 1)?, Reader::load(&folder, &engine)?);
    reader.day_first = day_first();
    let (loaded, mut first, mut audio) = (started.elapsed(), None, Vec::new());
    let reading = reader.read(text)?;
    for (i, piece) in opening(&reading.phonemes, FAMILIAR).iter().enumerate() {
        let ids = voice.encode(piece)?;
        voice.tell(&ids, [0.0; 4], 1.0, i == 0, None, |sound| {
            first.get_or_insert_with(|| started.elapsed());
            audio.extend_from_slice(sound);
            Ok(())
        })?;
    }
    fs::write(file, wav(&audio))?;
    println!("{:.1} s of speech | voice loaded after {:.0} ms, first sound after {:.0} ms, everything after {:.0} ms | {:.2} MB", audio.len() as f32 / RATE as f32,
             milliseconds(loaded), milliseconds(first.unwrap_or_default()), milliseconds(started.elapsed()), voice.bytes as f32 / 1e6);
    if !reading.guessed.is_empty() {
        println!("in no dictionary, so the pronunciation is a guess: {}", reading.guessed.join(", "));
    }
    Ok(())
}

/// One JSON object for every line: its phonemes and the words that had to be guessed, or the reason why it cannot be read.
fn read(folder: &str) -> Result<()> {
    let (mut reader, mut out) = (Reader::load(&Folder::open(Path::new(folder))?, &engine()?)?, io::stdout().lock());
    for line in io::stdin().lock().lines() {
        writeln!(out, "{}", match reader.read(&line?) {
            Ok(reading) => json!({"phonemes": reading.phonemes, "guessed": reading.guessed}),
            Err(reason) => json!({"phonemes": "", "guessed": [], "problem": reason.to_string()}),
        })?;
    }
    Ok(())
}

/// Every line with its numbers, dates, money and codes as words.
fn words() -> Result<()> {
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        writeln!(out, "{}", speakable(&line?, true))?;
    }
    Ok(())
}

/// One JSON object per line: ids, and optionally controls, speed and noise. The answer is a line with the number of samples,
/// followed by that many 32-bit floats, lowest byte first.
fn serve(folder: &str, threads: usize) -> Result<()> {
    let engine = engine()?;
    let mut voice = Voice::load(&Folder::open(Path::new(folder))?, &engine, threads)?;
    let mut out = io::stdout().lock();
    writeln!(out, "{}", json!({"bytes": voice.bytes}))?;
    out.flush()?;
    for line in io::stdin().lock().lines() {
        let request: Value = serde_json::from_str(&line?)?;
        let floats = |key: &str| request[key].as_array().map(|a| a.iter().map(|x| x.as_f64().unwrap_or(f64::NAN) as f32).collect::<Vec<_>>());
        let ids: Vec<i64> = request["ids"].as_array().context("a request needs ids")?.iter().filter_map(Value::as_i64).collect();
        let controls = floats("controls").map_or(Ok([0.0; 4]), |c| c.try_into().map_err(|_| anyhow::anyhow!("there are four controls")))?;
        let started = Instant::now();
        let speed = request["speed"].as_f64().unwrap_or(1.0) as f32;
        let mut first = None;
        let speech = if request["stream"] == true {
            let mut audio = Vec::new();
            let ends = voice.tell(&ids, controls, speed, request["early"] == true, floats("noise"), |sound| {
                first.get_or_insert_with(|| milliseconds(started.elapsed()));
                audio.extend_from_slice(sound);
                Ok(())
            })?;
            Speech { audio, ends }
        } else {
            voice.say(&ids, controls, speed, floats("noise"))?
        };
        writeln!(out, "{}", json!({"samples": speech.audio.len(), "ends": speech.ends, "first": first, "milliseconds": milliseconds(started.elapsed())}))?;
        out.write_all(&speech.audio.iter().flat_map(|s| s.to_le_bytes()).collect::<Vec<_>>())?;
        out.flush()?;
    }
    Ok(())
}

/// Speech is played to a device that takes 10 ms at a time, on time, but makes no sound. It is stopped at 200 moments.
/// Measured is the time from the stop to the first silent sample; what a real device still holds comes on top.
fn interrupt(folder: &str, phonemes: &str) -> Result<()> {
    const TICK: Duration = Duration::from_millis(10);
    let engine = engine()?;
    let mut voice = Voice::load(&Folder::open(Path::new(folder))?, &engine, 1)?;
    let speech = voice.say(&voice.encode(phonemes)?, [0.0; 4], 1.0, None)?.audio;
    let (mut writer, mut reader, control) = player(0.2);
    let (report, silences) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let (mut buffer, mut sounding, mut due) = (vec![0.0; RATE / 100], false, Instant::now());
        loop {
            reader.fill(&mut buffer);
            let end = buffer.iter().rposition(|&s| s != 0.0).map_or(0, |i| i + 1);
            if sounding && end < buffer.len() && report.send(due + TICK.mul_f64(end as f64 / buffer.len() as f64)).is_err() {
                return;
            }
            sounding = end == buffer.len();
            due += TICK;
            thread::sleep(due.saturating_duration_since(Instant::now()));
        }
    });
    let mut waits = Vec::new();
    for round in 0..200u64 {
        writer.begin();
        let stop = control.clone();
        let stopper = thread::spawn(move || {
            thread::sleep(Duration::from_micros(150_000 + round * 7_919 % 100_000));
            stop.stop();
            Instant::now()
        });
        while writer.play(&speech).is_ok() {}
        let stopped = stopper.join().expect("the stopping thread does not panic");
        let silent = silences.iter().find(|&at| at >= stopped).context("the device has gone")?;
        waits.push(milliseconds(silent - stopped));
    }
    waits.sort_by(f64::total_cmp);
    println!("{}", json!({"stops": waits.len(), "median_ms": waits[waits.len() / 2], "p95_ms": waits[waits.len() * 95 / 100], "longest_ms": waits[waits.len() - 1], "underruns": control.underruns()}));
    Ok(())
}

fn milliseconds(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

/// 16 bits, one channel.
fn wav(audio: &[f32]) -> Vec<u8> {
    let (size, rate) = (audio.len() as u32 * 2, RATE as u32);
    let mut file = [b"RIFF".as_slice(), &(size + 36).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &1u16.to_le_bytes(), &1u16.to_le_bytes(), &rate.to_le_bytes(),
                    &(rate * 2).to_le_bytes(), &2u16.to_le_bytes(), &16u16.to_le_bytes(), b"data", &size.to_le_bytes()].concat();
    file.extend(audio.iter().flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes()));
    file
}
