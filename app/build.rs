use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use flate2::{write::GzEncoder, Compression};

fn compress_if_needed(src: &Path, dst: &Path) {
    println!("cargo:rerun-if-changed={}", src.display());
    let src_meta = fs::metadata(src).unwrap_or_else(|e| panic!("missing asset {}: {e}", src.display()));
    if let Ok(dst_meta) = fs::metadata(dst) {
        if let (Ok(st), Ok(dt)) = (src_meta.modified(), dst_meta.modified()) {
            if dt >= st && dst_meta.len() > 0 {
                return;
            }
        }
    }
    let raw = fs::read(src).unwrap_or_else(|e| panic!("cannot read {}: {e}", src.display()));
    let mut enc = GzEncoder::new(Vec::with_capacity(raw.len() / 2), Compression::best());
    enc.write_all(&raw).expect("gzip write failed");
    let compressed = enc.finish().expect("gzip finish failed");
    fs::write(dst, compressed).unwrap_or_else(|e| panic!("cannot write {}: {e}", dst.display()));
}

fn copy_if_needed(src: &Path, dst: &Path) {
    println!("cargo:rerun-if-changed={}", src.display());
    let src_meta = fs::metadata(src).unwrap_or_else(|e| panic!("missing asset {}: {e}", src.display()));
    if let Ok(dst_meta) = fs::metadata(dst) {
        if let (Ok(st), Ok(dt)) = (src_meta.modified(), dst_meta.modified()) {
            if dt >= st && dst_meta.len() == src_meta.len() {
                return;
            }
        }
    }
    fs::copy(src, dst).unwrap_or_else(|e| panic!("cannot copy {} -> {}: {e}", src.display(), dst.display()));
}

fn find_models_dir(root: &Path) -> PathBuf {
    let candidates = [
        root.to_path_buf(),
        root.join("dist").join("github").join("svaranva-tts"),
        root.join("dist").join("github").join("svaranva"),
    ];
    for c in candidates {
        if c.join("prosody.onnx").exists() && c.join("four_voices").join("prosody.onnx").exists() {
            return c;
        }
    }
    panic!("cannot locate prosody.onnx and four_voices/prosody.onnx under {}", root.display());
}

fn find_onnxruntime_dll(root: &Path) -> PathBuf {
    println!("cargo:rerun-if-env-changed=SVARANVA_ONNXRUNTIME");
    if let Some(p) = env::var_os("SVARANVA_ONNXRUNTIME") {
        let pb = PathBuf::from(p);
        if pb.exists() {
            return pb;
        }
    }
    let candidates = [
        root.join("onnxruntime.dll"),
        root.join("app").join("onnxruntime.dll"),
        root.join("dist").join("windows_voice").join("onnxruntime.dll"),
    ];
    for c in candidates {
        if c.exists() {
            return c;
        }
    }
    panic!(
        "cannot locate onnxruntime.dll; place onnxruntime.dll in the repo root or set SVARANVA_ONNXRUNTIME"
    );
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let root = manifest_dir.parent().expect("workspace root");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    let release_dir = find_models_dir(root);
    let ort_dll = find_onnxruntime_dll(root);

    compress_if_needed(&release_dir.join("prosody.onnx"), &out_dir.join("prosody.onnx.gz"));
    compress_if_needed(&release_dir.join("decoder.onnx"), &out_dir.join("decoder.onnx.gz"));
    compress_if_needed(
        &release_dir.join("four_voices").join("prosody.onnx"),
        &out_dir.join("four_prosody.onnx.gz"),
    );
    compress_if_needed(
        &release_dir.join("four_voices").join("decoder.onnx"),
        &out_dir.join("four_decoder.onnx.gz"),
    );
    compress_if_needed(&release_dir.join("guess.onnx"), &out_dir.join("guess.onnx.gz"));
    compress_if_needed(&ort_dll, &out_dir.join("onnxruntime.dll.gz"));

    copy_if_needed(&release_dir.join("english.tsv.gz"), &out_dir.join("english.tsv.gz"));
    copy_if_needed(&release_dir.join("more_words.tsv.gz"), &out_dir.join("more_words.tsv.gz"));
    copy_if_needed(&release_dir.join("guess.json"), &out_dir.join("guess.json"));
    copy_if_needed(&release_dir.join("phonemes.json"), &out_dir.join("phonemes.json"));
}
