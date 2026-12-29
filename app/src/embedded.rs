//! Embedded neural models, dictionaries, and ONNX Runtime library baked directly into Svaranva.exe.

use std::env;
use std::fs;
use std::io::Read;
use std::path::PathBuf;

use anyhow::{Context, Result};
use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};

pub const PROSODY_MAIN_GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/prosody.onnx.gz"));
pub const DECODER_MAIN_GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/decoder.onnx.gz"));
pub const PROSODY_FOUR_GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/four_prosody.onnx.gz"));
pub const DECODER_FOUR_GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/four_decoder.onnx.gz"));
pub const GUESS_ONNX_GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/guess.onnx.gz"));
pub const ONNXRUNTIME_DLL_GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/onnxruntime.dll.gz"));

pub const ENGLISH_TSV_GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/english.tsv.gz"));
pub const MORE_WORDS_TSV_GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/more_words.tsv.gz"));
pub const GUESS_JSON: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/guess.json"));
pub const PHONEMES_JSON: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/phonemes.json"));

pub fn gunzip(bytes: &[u8]) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(bytes.len() * 2);
    GzDecoder::new(bytes).read_to_end(&mut out).context("failed to decompress embedded asset")?;
    Ok(out)
}

/// Extract embedded `onnxruntime.dll` once into `%LOCALAPPDATA%\SVARANVA\runtime\` keyed by SHA-256.
/// All ONNX models and dictionaries stay purely in RAM — zero model files written to disk.
pub fn ensure_onnxruntime_dll() -> Result<PathBuf> {
    let hash = Sha256::digest(ONNXRUNTIME_DLL_GZ);
    let tag: String = hash[..6].iter().map(|b| format!("{b:02x}")).collect();
    let base = env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir);
    let dir = base.join("SVARANVA").join("runtime").join(&tag);
    let dll_path = dir.join("onnxruntime.dll");
    if dll_path.exists() && fs::metadata(&dll_path).map(|m| m.len() > 1_000_000).unwrap_or(false) {
        return Ok(dll_path);
    }
    fs::create_dir_all(&dir).with_context(|| format!("cannot create {}", dir.display()))?;
    let raw = gunzip(ONNXRUNTIME_DLL_GZ)?;
    let tmp = dir.join("onnxruntime.dll.tmp");
    fs::write(&tmp, &raw).with_context(|| format!("cannot write {}", tmp.display()))?;
    if !dll_path.exists() {
        let _ = fs::rename(&tmp, &dll_path);
    } else {
        let _ = fs::remove_file(&tmp);
    }
    Ok(dll_path)
}
