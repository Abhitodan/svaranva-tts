//! SVARANVA Nano: the finished voice without Python.
//!
//! `folder` is what notebook 09 exports. `reader` turns English into phonemes, with the rules in `numbers` and `text` and a small
//! network for unknown words. `voice` turns phonemes into sound: networks decide what every frame sounds like, and `sound` calculates the
//! samples. `pieces` cuts long texts, so that sound can start before a text is finished. `player` plays, stops within
//! milliseconds, and knows what the listener has heard.

pub mod folder;
pub mod numbers;
pub mod pieces;
pub mod player;
pub mod reader;
pub mod rules;
pub mod sound;
pub mod text;
pub mod voice;
