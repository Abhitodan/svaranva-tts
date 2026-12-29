//! Playback that can change its mind, the real-time version of `svaranva/reflex.py`.
//!
//! Speech belongs to a turn, and only one turn may be heard. Three handles share a bounded queue and that number:
//! `Writer` makes speech and waits while the queue is full, `Reader` serves the audio device and never allocates, locks or
//! waits, `Control` stops speech from any thread and knows how much the listener has heard.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::{Acquire, Release}};
use std::sync::Arc;
use std::{fmt, thread, time::Duration};

use rtrb::{Consumer, Producer, PushError, RingBuffer};

use crate::sound::RATE;

/// Samples that travel together: 10 ms.
const BLOCK: usize = RATE / 100;
/// Samples from full loudness to silence after a stop: 12 ms. A sudden end would click.
pub const FADE: usize = RATE * 12 / 1000;

#[derive(Clone, Copy)]
struct Block {
    turn: u32,
    last: bool,
    length: usize,
    samples: [f32; BLOCK],
}

const NOTHING: Block = Block { turn: 0, last: true, length: 0, samples: [0.0; BLOCK] };

#[derive(Default)]
struct Shared {
    /// The only turn that may be heard. Stopping and beginning both raise it, so everything older is outdated at once.
    turn: AtomicU32,
    /// The turn in the upper half, how many of its samples were handed to the device in the lower half.
    heard: AtomicU64,
    underruns: AtomicU32,
}

/// This turn is over: the listener or a newer turn has ended it.
#[derive(Debug, PartialEq, Eq)]
pub struct Stopped;

impl fmt::Display for Stopped {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("this turn has been stopped")
    }
}

impl std::error::Error for Stopped {}

/// `seconds`: how much speech may wait in the queue.
pub fn player(seconds: f32) -> (Writer, Reader, Control) {
    let (into, from) = RingBuffer::new(((seconds * RATE as f32) as usize / BLOCK).max(1));
    let shared = Arc::new(Shared::default());
    let reader = Reader { queue: from, shared: shared.clone(), block: NOTHING, used: 0, turn: 0, heard: 0, fade: 0, finished: true };
    (Writer { queue: into, shared: shared.clone(), turn: 0 }, reader, Control(shared))
}

pub struct Writer {
    queue: Producer<Block>,
    shared: Arc<Shared>,
    turn: u32,
}

impl Writer {
    /// Start a new turn and return its number. Whatever is still queued will not be heard.
    pub fn begin(&mut self) -> u32 {
        self.turn = self.shared.turn.fetch_add(1, Release) + 1;
        self.turn
    }

    /// Queue speech for this turn, waiting for room.
    pub fn play(&mut self, audio: &[f32]) -> Result<(), Stopped> {
        audio.chunks(BLOCK).try_for_each(|part| {
            let mut block = Block { turn: self.turn, last: false, length: part.len(), ..NOTHING };
            block.samples[..part.len()].copy_from_slice(part);
            self.push(block)
        })
    }

    /// Nothing more follows in this turn, so silence after it is not a failure.
    pub fn finish(&mut self) -> Result<(), Stopped> {
        self.push(Block { turn: self.turn, ..NOTHING })
    }

    fn push(&mut self, mut block: Block) -> Result<(), Stopped> {
        loop {
            if self.shared.turn.load(Acquire) != self.turn {
                return Err(Stopped);
            }
            match self.queue.push(block) {
                Ok(()) => return Ok(()),
                Err(PushError::Full(refused)) => block = refused,
            }
            thread::sleep(Duration::from_millis(2));
        }
    }
}

pub struct Reader {
    queue: Consumer<Block>,
    shared: Arc<Shared>,
    block: Block,
    used: usize,
    turn: u32,
    heard: u32,
    fade: usize,
    finished: bool,
}

impl Reader {
    /// The audio callback: always fills all of `out`, with silence if there is nothing to say.
    pub fn fill(&mut self, out: &mut [f32]) {
        let wanted = self.shared.turn.load(Acquire);
        let mut dry = false;
        for sample in out {
            *sample = self.next(wanted).unwrap_or_else(|| {
                dry |= self.turn == wanted && self.heard > 0 && !self.finished;
                0.0
            });
        }
        if dry {
            self.shared.underruns.fetch_add(1, Release);
        }
        self.shared.heard.store((self.turn as u64) << 32 | self.heard as u64, Release);
    }

    fn next(&mut self, wanted: u32) -> Option<f32> {
        loop {
            if self.used == self.block.length {
                self.block = self.queue.pop().ok()?;
                self.used = 0;
                if self.block.turn == wanted && self.turn != wanted {
                    (self.turn, self.heard, self.fade, self.finished) = (wanted, 0, FADE, false);
                }
                self.finished |= self.block.last && self.block.turn == self.turn;
                continue;
            }
            let value = self.block.samples[self.used];
            if self.block.turn == wanted {
                self.used += 1;
                self.heard += 1;
                return Some(value);
            }
            if self.block.turn == self.turn && self.fade > 0 {
                self.used += 1;
                self.fade -= 1;
                return Some(value * self.fade as f32 / FADE as f32);
            }
            self.used = self.block.length;          // outdated: drop it unheard
        }
    }
}

#[derive(Clone)]
pub struct Control(Arc<Shared>);

impl Control {
    /// Stop now. After at most `FADE` more samples there is silence, and nothing that is queued will be heard.
    pub fn stop(&self) {
        self.0.turn.fetch_add(1, Release);
    }

    /// The turn heard last, and how many of its samples were handed to the device before any fade-out. After a stop this is
    /// final as soon as the device has asked for sound once more. What still waits inside the device is not known here.
    pub fn heard(&self) -> (u32, usize) {
        let both = self.0.heard.load(Acquire);
        ((both >> 32) as u32, both as u32 as usize)
    }

    /// How often the device ran dry in the middle of a turn.
    pub fn underruns(&self) -> u32 {
        self.0.underruns.load(Acquire)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill(reader: &mut Reader, samples: usize) -> Vec<f32> {
        let mut out = vec![9.0; samples];
        reader.fill(&mut out);
        out
    }

    #[test]
    fn sound_comes_out_exactly_as_it_went_in() {
        let (mut writer, mut reader, control) = player(1.0);
        let audio: Vec<f32> = (1..=1000).map(|i| i as f32).collect();
        let turn = writer.begin();
        writer.play(&audio).unwrap();
        writer.finish().unwrap();
        let out = [fill(&mut reader, 7), fill(&mut reader, 993), fill(&mut reader, 50)].concat();
        assert_eq!(out[..1000], audio);
        assert!(out[1000..].iter().all(|&s| s == 0.0));
        assert_eq!((control.heard(), control.underruns()), ((turn, 1000), 0));
    }

    #[test]
    fn after_a_stop_only_a_short_fade_remains() {
        let (mut writer, mut reader, control) = player(1.0);
        let turn = writer.begin();
        writer.play(&[1.0; 6000]).unwrap();
        fill(&mut reader, 1000);
        control.stop();
        let out = fill(&mut reader, 2000);
        assert!(out[..FADE].windows(2).all(|w| w[1] < w[0]) && out[0] < 1.0);
        assert!(out[FADE - 1..].iter().all(|&s| s == 0.0));
        assert_eq!(control.heard(), (turn, 1000));                  // the fade does not count as said
        assert_eq!(writer.play(&[1.0; 10]), Err(Stopped));
        assert_eq!(control.underruns(), 0);
    }

    #[test]
    fn running_dry_is_silence_and_is_counted() {
        let (mut writer, mut reader, control) = player(1.0);
        assert!(fill(&mut reader, 100).iter().all(|&s| s == 0.0));  // nothing has been said yet: no failure
        writer.begin();
        writer.play(&[1.0; 100]).unwrap();
        let out = fill(&mut reader, 300);
        assert_eq!((out[99], out[100], control.underruns()), (1.0, 0.0, 1));
    }

    #[test]
    fn a_full_queue_makes_the_writer_wait_until_a_stop_frees_it() {
        let (mut writer, reader, control) = player(0.05);
        writer.begin();
        let late = thread::spawn(move || {
            thread::sleep(Duration::from_millis(50));
            control.stop();
        });
        assert_eq!(writer.play(&[1.0; RATE]), Err(Stopped));
        late.join().unwrap();
        drop(reader);
    }

    /// Every sample carries its turn as its value. Whatever happens in whatever order, a turn that is over is never heard
    /// again except while it fades, and a new turn starts at its first sample.
    #[test]
    fn no_outdated_sample_is_ever_heard() {
        let mut dice = 1u32;
        let mut roll = |sides: u32| {
            dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (dice >> 16) % sides
        };
        for _ in 0..200 {
            let (mut writer, mut reader, control) = player(0.5);
            let (mut wanted, mut old, mut fading) = (0, 0, 0);
            for _ in 0..40 {
                match roll(4) {
                    0 => {
                        if wanted != 0 {
                            (old, fading) = (wanted, FADE);
                        }
                        wanted = writer.begin();
                    }
                    1 if wanted != 0 => {
                        control.stop();
                        (old, fading, wanted) = (wanted, FADE, 0);
                    }
                    2 if wanted != 0 && reader.queue.slots() < 20 => writer.play(&vec![wanted as f32; roll(2000) as usize]).unwrap(),
                    _ => {
                        for sample in fill(&mut reader, roll(700) as usize) {
                            if sample == wanted as f32 {
                                continue;                           // this turn, or silence if there is none
                            }
                            assert!(sample == 0.0 || (fading > 0 && sample < old as f32), "{sample} was heard in turn {wanted}");
                            fading = fading.saturating_sub(1);
                        }
                    }
                }
            }
        }
    }
}
