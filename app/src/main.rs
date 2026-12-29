//! SVARANVA — Standalone Single-File Offline Windows Voice Desk (Apache-2.0).
//!
//! All 5 neural voices, English + CMU dictionaries, neural word guesser, and ONNX Runtime are
//! embedded inside this single `.exe`. Zero installation, zero Python, zero internet required.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod director;
mod embedded;
mod synth;

use std::env;
use std::fs;
use std::sync::{mpsc, Arc, Mutex};
use std::thread;

use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoop};
use tao::window::{Icon, WindowBuilder};
use wry::http::{header, Request, Response, StatusCode};
use wry::{WebContext, WebViewBuilder};

use crate::synth::{format_srt, CueInput, StudioEngine, SynthRequest, VOICES};

const UI_HTML: &str = include_str!("ui.html");

#[derive(Deserialize)]
struct ExportReq {
    take_id: Option<u64>,
    suggested_name: Option<String>,
}

#[derive(Deserialize)]
struct EnhanceReq {
    text: String,
}

#[derive(Deserialize, Serialize)]
struct ProjectFile {
    mode: String,
    text: String,
    voice: String,
    style: String,
    speed: f32,
    controls: [f32; 4],
    day_first: bool,
    cues: Vec<CueInput>,
}

enum WorkerCmd {
    Info(mpsc::Sender<Result<serde_json::Value, String>>),
    Synth(SynthRequest, mpsc::Sender<Result<serde_json::Value, String>>),
    GetWav(u64, mpsc::Sender<Option<Vec<u8>>>),
    ExportWav(Option<u64>, Option<String>, mpsc::Sender<Result<serde_json::Value, String>>),
    ExportSrt(Option<u64>, Option<String>, mpsc::Sender<Result<serde_json::Value, String>>),
}

fn spawn_worker() -> mpsc::Sender<WorkerCmd> {
    let (tx, rx) = mpsc::channel::<WorkerCmd>();
    thread::spawn(move || {
        let mut engine_state: Result<StudioEngine, String> = StudioEngine::init().map_err(|e| format!("{e:#}"));
        while let Ok(cmd) = rx.recv() {
            match cmd {
                WorkerCmd::Info(reply) => {
                    let res = match &engine_state {
                        Ok(eng) => Ok(json!({
                            "ready": true,
                            "version": env!("CARGO_PKG_VERSION"),
                            "default_day_first": eng.default_day_first(),
                            "voices": VOICES.iter().map(|&(id, label, desc, _)| json!({
                                "id": id,
                                "label": label,
                                "desc": desc,
                            })).collect::<Vec<_>>(),
                        })),
                        Err(e) => Err(e.clone()),
                    };
                    let _ = reply.send(res);
                }
                WorkerCmd::Synth(req, reply) => {
                    let res = match &mut engine_state {
                        Ok(eng) => eng
                            .synthesize(&req)
                            .and_then(|r| Ok(serde_json::to_value(r)?))
                            .map_err(|e| format!("{e:#}")),
                        Err(e) => Err(e.clone()),
                    };
                    let _ = reply.send(res);
                }
                WorkerCmd::GetWav(id, reply) => {
                    let wav = engine_state
                        .as_ref()
                        .ok()
                        .and_then(|eng| eng.get_take(id).map(|t| t.wav.clone()));
                    let _ = reply.send(wav);
                }
                WorkerCmd::ExportWav(take_id, suggested, reply) => {
                    let wav = engine_state.as_ref().ok().and_then(|eng| {
                        take_id
                            .and_then(|id| eng.get_take(id))
                            .or_else(|| eng.latest_take())
                            .map(|t| t.wav.clone())
                    });
                    let res = match wav {
                        None => Err("Generate speech first before exporting WAV.".into()),
                        Some(bytes) => {
                            let name = suggested.unwrap_or_else(|| "svaranva-speech.wav".into());
                            match rfd::FileDialog::new()
                                .set_title("Export 24 kHz Studio WAV")
                                .set_file_name(&name)
                                .add_filter("WAV Audio (24 kHz PCM)", &["wav"])
                                .save_file()
                            {
                                Some(path) => fs::write(&path, &bytes)
                                    .map(|_| json!({ "saved": true, "path": path.display().to_string(), "bytes": bytes.len() }))
                                    .map_err(|e| format!("Failed to write WAV: {e}")),
                                None => Ok(json!({ "saved": false })),
                            }
                        }
                    };
                    let _ = reply.send(res);
                }
                WorkerCmd::ExportSrt(take_id, suggested, reply) => {
                    let words = engine_state.as_ref().ok().and_then(|eng| {
                        take_id
                            .and_then(|id| eng.get_take(id))
                            .or_else(|| eng.latest_take())
                            .map(|t| t.words.clone())
                    });
                    let res = match words {
                        None => Err("Generate speech first before exporting captions.".into()),
                        Some(w) => {
                            let srt = format_srt(&w);
                            let name = suggested.unwrap_or_else(|| "svaranva-captions.srt".into());
                            match rfd::FileDialog::new()
                                .set_title("Export Synced SRT Captions")
                                .set_file_name(&name)
                                .add_filter("SubRip Subtitles", &["srt"])
                                .save_file()
                            {
                                Some(path) => fs::write(&path, srt.as_bytes())
                                    .map(|_| json!({ "saved": true, "path": path.display().to_string() }))
                                    .map_err(|e| format!("Failed to write SRT: {e}")),
                                None => Ok(json!({ "saved": false })),
                            }
                        }
                    };
                    let _ = reply.send(res);
                }
            }
        }
    });
    tx
}

fn json_response(status: StatusCode, body: &serde_json::Value) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "application/json; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-store")
        .body(serde_json::to_vec(body).unwrap_or_default())
        .unwrap()
}

fn serve_wav_range(wav: Vec<u8>, range_header: Option<&str>) -> Response<Vec<u8>> {
    let total = wav.len();
    if let Some(range) = range_header.and_then(|r| r.strip_prefix("bytes=")) {
        if let Some((start_s, end_s)) = range.split_once('-') {
            if let Ok(start) = start_s.trim().parse::<usize>() {
                if start < total {
                    let end = end_s
                        .trim()
                        .parse::<usize>()
                        .ok()
                        .unwrap_or(total - 1)
                        .min(total - 1);
                    if end >= start {
                        let slice = wav[start..=end].to_vec();
                        return Response::builder()
                            .status(StatusCode::PARTIAL_CONTENT)
                            .header(header::CONTENT_TYPE, "audio/wav")
                            .header(header::ACCEPT_RANGES, "bytes")
                            .header(header::CONTENT_LENGTH, slice.len().to_string())
                            .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{total}"))
                            .header(header::CACHE_CONTROL, "no-store")
                            .body(slice)
                            .unwrap();
                    }
                }
            }
        }
    }
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "audio/wav")
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_LENGTH, total.to_string())
        .header(header::CACHE_CONTROL, "no-store")
        .body(wav)
        .unwrap()
}

fn run_self_test(report_path: Option<String>) -> Result<()> {
    let mut eng = StudioEngine::init()?;
    let mut lines = Vec::new();
    for &(id, label, _, _) in VOICES {
        let req = SynthRequest {
            cues: vec![CueInput {
                text: "The train leaves at 14:30 from platform 3B, and a ticket costs $4.50.".into(),
                voice: id.into(),
                controls: [-0.35, 0.0, 0.0, 0.0],
                speed: 1.0,
                pause_s: 0.25,
            }],
            day_first: Some(true),
        };
        let res = eng.synthesize(&req)?;
        let wav = eng.get_take(res.take_id).expect("stored take").wav.len();
        assert!(res.duration_s > 2.0, "{id} too short: {}", res.duration_s);
        assert!(wav > 44_000, "{id} wav too small: {wav}");
        assert!(!res.words.is_empty(), "{id} missing word timings");
        let srt = format_srt(&res.words);
        assert!(srt.contains("-->"), "{id} invalid srt");
        let line = format!(
            "PASS  {:15} ({:8})  dur={:.2}s  synth={:.0}ms  rtfx={:.1}x  wav={}B  words={}",
            id,
            label,
            res.duration_s,
            res.synth_ms,
            res.rtfx,
            wav,
            res.words.len()
        );
        println!("{line}");
        lines.push(line);
    }

    // Verify Auto-Enhancer + sculpted tags ([lively], [calm], [whisper], ((stress)), [pause], honest [laugh] handling)
    let enh = director::enhance_text("We won the $5M grant!! I can hardly believe it... However, call code 800-555-0199 right NOW.");
    assert!(enh.marked.contains("[lively]") && enh.marked.contains("((hardly))") && enh.marked.contains("(((now)))"), "enhance_text missing expected tags: {}", enh.marked);
    lines.push(format!("PASS  enhance_text    -> {}", enh.marked));

    let tag_test = |eng: &mut StudioEngine, label: &str, text: &str| -> Result<(f32, f32, Vec<String>, Vec<String>)> {
        let r = eng.synthesize(&SynthRequest {
            cues: vec![CueInput { text: text.into(), voice: "svaranva".into(), controls: [-0.35, 0.0, 0.0, 0.0], speed: 1.0, pause_s: 0.25 }],
            day_first: Some(true),
        })?;
        let wav = &eng.get_take(r.take_id).unwrap().wav[44..];
        let mut sq = 0.0_f64;
        for c in wav.chunks_exact(2) {
            let v = i16::from_le_bytes([c[0], c[1]]) as f64 / 32768.0;
            sq += v * v;
        }
        let rms = (sq / (wav.len() / 2).max(1) as f64).sqrt() as f32;
        let db = 20.0 * rms.max(1e-6).log10();
        let line = format!("PASS  tag:{:10}  dur={:.2}s  rms={:.1}dB  active={:?}  unsupported={:?}", label, r.duration_s, db, r.active_tags, r.unsupported_tags);
        println!("{line}");
        Ok((r.duration_s, db, r.active_tags, r.unsupported_tags))
    };
    let (dur_plain, db_lively, _, _) = tag_test(&mut eng, "lively", "[lively] Keep your voice up, we ((finally)) shipped it!")?;
    let (_, db_whisp, act_w, _) = tag_test(&mut eng, "whisper", "[whisper] Keep your voice down, nobody knows yet.")?;
    let (dur_pause, _, act_p, unsup) = tag_test(&mut eng, "pause+hon", "Wait [pause:0.8] [laugh] hold on.")?;
    assert!(db_lively > db_whisp + 3.0, "whisper should be quieter than lively ({db_whisp:.1} vs {db_lively:.1} dB)");
    assert!(act_w.iter().any(|t| t == "[whisper]"), "whisper tag not reported");
    assert!(act_p.iter().any(|t| t == "[pause]") && dur_pause > 1.3, "pause tag did not add silence ({dur_pause:.2}s)");
    assert!(unsup.iter().any(|t| t == "laugh"), "unsupported [laugh] not reported honestly");
    lines.push(format!("PASS  tag_acoustics   lively={:.1}dB vs whisper={:.1}dB (delta={:.1}dB) | plain={:.2}s pause_clip={:.2}s | honest_unsupported={:?}", db_lively, db_whisp, db_lively - db_whisp, dur_plain, dur_pause, unsup));

    if let Some(p) = report_path {
        fs::write(p, lines.join("\n") + "\n")?;
    }
    Ok(())
}

fn handle_request(
    req: Request<Vec<u8>>,
    worker: &Arc<Mutex<mpsc::Sender<WorkerCmd>>>,
) -> Response<Vec<u8>> {
    let path = req.uri().path().to_owned();
    let method = req.method().as_str().to_owned();

    if method == "GET" && (path == "/" || path == "/index.html") {
        return Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
            .body(UI_HTML.as_bytes().to_vec())
            .unwrap();
    }

    if method == "GET" && path.starts_with("/audio/") && path.ends_with(".wav") {
        let id_str = &path[7..path.len() - 4];
        if let Ok(id) = id_str.parse::<u64>() {
            let (rtx, rrx) = mpsc::channel();
            if let Ok(tx) = worker.lock() {
                let _ = tx.send(WorkerCmd::GetWav(id, rtx));
            }
            if let Ok(Some(wav)) = rrx.recv() {
                let range = req.headers().get(header::RANGE).and_then(|v| v.to_str().ok());
                return serve_wav_range(wav, range);
            }
        }
        return Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(b"Audio take not found".to_vec())
            .unwrap();
    }

    if method == "GET" && path == "/api/info" {
        let (rtx, rrx) = mpsc::channel();
        if let Ok(tx) = worker.lock() {
            let _ = tx.send(WorkerCmd::Info(rtx));
        }
        return match rrx.recv() {
            Ok(Ok(v)) => json_response(StatusCode::OK, &v),
            Ok(Err(e)) => json_response(StatusCode::INTERNAL_SERVER_ERROR, &json!({ "error": e })),
            Err(_) => json_response(StatusCode::INTERNAL_SERVER_ERROR, &json!({ "error": "Worker disconnected" })),
        };
    }

    if method == "POST" && path == "/api/enhance" {
        return match serde_json::from_slice::<EnhanceReq>(req.body()) {
            Err(e) => json_response(StatusCode::BAD_REQUEST, &json!({ "error": format!("Invalid request: {e}") })),
            Ok(er) => {
                let res = director::enhance_text(&er.text);
                json_response(StatusCode::OK, &serde_json::to_value(res).unwrap_or_default())
            }
        };
    }

    if method == "POST" && path == "/api/synth" {
        let parsed: Result<SynthRequest, _> = serde_json::from_slice(req.body());
        return match parsed {
            Err(e) => json_response(StatusCode::BAD_REQUEST, &json!({ "error": format!("Invalid request: {e}") })),
            Ok(sreq) => {
                let (rtx, rrx) = mpsc::channel();
                if let Ok(tx) = worker.lock() {
                    let _ = tx.send(WorkerCmd::Synth(sreq, rtx));
                }
                match rrx.recv() {
                    Ok(Ok(v)) => json_response(StatusCode::OK, &v),
                    Ok(Err(e)) => json_response(StatusCode::BAD_REQUEST, &json!({ "error": e })),
                    Err(_) => json_response(StatusCode::INTERNAL_SERVER_ERROR, &json!({ "error": "Synthesizer stopped" })),
                }
            }
        };
    }

    if method == "POST" && path == "/api/export_wav" {
        let er: ExportReq = serde_json::from_slice(req.body()).unwrap_or(ExportReq {
            take_id: None,
            suggested_name: None,
        });
        let (rtx, rrx) = mpsc::channel();
        if let Ok(tx) = worker.lock() {
            let _ = tx.send(WorkerCmd::ExportWav(er.take_id, er.suggested_name, rtx));
        }
        return match rrx.recv() {
            Ok(Ok(v)) => json_response(StatusCode::OK, &v),
            Ok(Err(e)) => json_response(StatusCode::BAD_REQUEST, &json!({ "error": e })),
            Err(_) => json_response(StatusCode::INTERNAL_SERVER_ERROR, &json!({ "error": "Worker stopped" })),
        };
    }

    if method == "POST" && path == "/api/export_srt" {
        let er: ExportReq = serde_json::from_slice(req.body()).unwrap_or(ExportReq {
            take_id: None,
            suggested_name: None,
        });
        let (rtx, rrx) = mpsc::channel();
        if let Ok(tx) = worker.lock() {
            let _ = tx.send(WorkerCmd::ExportSrt(er.take_id, er.suggested_name, rtx));
        }
        return match rrx.recv() {
            Ok(Ok(v)) => json_response(StatusCode::OK, &v),
            Ok(Err(e)) => json_response(StatusCode::BAD_REQUEST, &json!({ "error": e })),
            Err(_) => json_response(StatusCode::INTERNAL_SERVER_ERROR, &json!({ "error": "Worker stopped" })),
        };
    }

    if method == "POST" && path == "/api/open_text" {
        return match rfd::FileDialog::new()
            .set_title("Open Text or Markdown Script")
            .add_filter("Text / Markdown", &["txt", "md"])
            .pick_file()
        {
            Some(p) => match fs::read_to_string(&p) {
                Ok(text) => json_response(
                    StatusCode::OK,
                    &json!({
                        "opened": true,
                        "text": text,
                        "name": p.file_name().and_then(|s| s.to_str()).unwrap_or("script.txt")
                    }),
                ),
                Err(e) => json_response(StatusCode::BAD_REQUEST, &json!({ "error": format!("Cannot read file: {e}") })),
            },
            None => json_response(StatusCode::OK, &json!({ "opened": false })),
        };
    }

    if method == "POST" && path == "/api/save_project" {
        let parsed: Result<ProjectFile, _> = serde_json::from_slice(req.body());
        return match parsed {
            Err(e) => json_response(StatusCode::BAD_REQUEST, &json!({ "error": format!("Invalid project: {e}") })),
            Ok(proj) => match rfd::FileDialog::new()
                .set_title("Save SVARANVA Script Project")
                .set_file_name("script.svaranva.json")
                .add_filter("SVARANVA Project", &["json"])
                .save_file()
            {
                Some(p) => match serde_json::to_vec_pretty(&proj).and_then(|b| Ok(fs::write(&p, b))) {
                    Ok(Ok(())) => json_response(StatusCode::OK, &json!({ "saved": true, "path": p.display().to_string() })),
                    Ok(Err(e)) => json_response(StatusCode::BAD_REQUEST, &json!({ "error": format!("Write failed: {e}") })),
                    Err(e) => json_response(StatusCode::BAD_REQUEST, &json!({ "error": format!("Serialize failed: {e}") })),
                },
                None => json_response(StatusCode::OK, &json!({ "saved": false })),
            },
        };
    }

    if method == "POST" && path == "/api/open_project" {
        return match rfd::FileDialog::new()
            .set_title("Open SVARANVA Script Project")
            .add_filter("SVARANVA Project", &["json"])
            .pick_file()
        {
            Some(p) => match fs::read(&p)
                .map_err(|e| format!("Read failed: {e}"))
                .and_then(|b| serde_json::from_slice::<ProjectFile>(&b).map_err(|e| format!("Invalid project JSON: {e}")))
            {
                Ok(proj) => json_response(StatusCode::OK, &json!({ "opened": true, "project": proj })),
                Err(e) => json_response(StatusCode::BAD_REQUEST, &json!({ "error": e })),
            },
            None => json_response(StatusCode::OK, &json!({ "opened": false })),
        };
    }

    Response::builder()
        .status(StatusCode::NOT_FOUND)
        .body(b"Not Found".to_vec())
        .unwrap()
}

/// Procedural 32x32 SVARANVA Brand Identity icon (#111113 / #FFFFFF / #E32135).
fn make_window_icon() -> Option<Icon> {
    let (w, h) = (32u32, 32u32);
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    let bars: &[(u32, u32, bool)] = &[
        (6, 6, true),
        (10, 12, true),
        (14, 20, true),
        (18, 14, true),
        (22, 18, true),
        (26, 8, true),
    ];
    for y in 0..h {
        for x in 0..w {
            let idx = ((y * w + x) * 4) as usize;
            // Rounded square #111113 badge with crisp #E32135 centered waveform bars
            let dx = if x < 5 { 5 - x } else if x > 26 { x - 26 } else { 0 };
            let dy = if y < 5 { 5 - y } else if y > 26 { y - 26 } else { 0 };
            if dx * dx + dy * dy > 25 {
                rgba[idx..idx + 4].copy_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let mut col = [17, 17, 19, 255]; // #111113
            for &(bx, bh, is_red) in bars {
                let top = (h - bh) / 2;
                let bot = top + bh;
                if (x == bx || x == bx + 1) && y >= top && y < bot {
                    col = if is_red { [227, 33, 53, 255] } else { [255, 255, 255, 255] }; // #E32135
                }
            }
            rgba[idx..idx + 4].copy_from_slice(&col);
        }
    }
    Icon::from_rgba(rgba, w, h).ok()
}

fn run_render_json(in_path: &str, out_prefix: &str) -> Result<()> {
    let raw = fs::read(in_path)?;
    let req: SynthRequest = serde_json::from_slice(&raw)?;
    let mut eng = StudioEngine::init()?;
    let res = eng.synthesize(&req)?;
    let take = eng.get_take(res.take_id).expect("stored take");
    let wav_path = format!("{out_prefix}.wav");
    let json_path = format!("{out_prefix}.json");
    fs::write(&wav_path, &take.wav)?;
    fs::write(&json_path, serde_json::to_vec_pretty(&res)?)?;
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--self-test") {
        let out = args.get(pos + 1).cloned();
        return run_self_test(out);
    }
    if let Some(pos) = args.iter().position(|a| a == "--render-json") {
        if let (Some(inp), Some(out)) = (args.get(pos + 1), args.get(pos + 2)) {
            return run_render_json(inp, out);
        }
    }

    let worker = Arc::new(Mutex::new(spawn_worker()));
    let event_loop = EventLoop::new();
    let mut wb = WindowBuilder::new()
        .with_title("SVARANVA — Small model. Mighty voice.")
        .with_inner_size(LogicalSize::new(1140.0, 672.0))
        .with_min_inner_size(LogicalSize::new(880.0, 580.0));
    if let Some(icon) = make_window_icon() {
        wb = wb.with_window_icon(Some(icon));
    }
    let window = wb.build(&event_loop)?;

    // Keep WebView2 user-data in %LOCALAPPDATA%\SVARANVA\webview so Svaranva.exe stays 100% portable
    // and never creates a .WebView2 sidecar folder next to the executable.
    let wv_dir = env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(env::temp_dir)
        .join("SVARANVA")
        .join("webview");
    let _ = fs::create_dir_all(&wv_dir);
    let mut web_context = WebContext::new(Some(wv_dir));

    let worker_proto = worker.clone();
    let _webview = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_background_color((255, 255, 255, 255))
        .with_asynchronous_custom_protocol("svaranva".into(), move |_webview_id, req, responder| {
            let worker_bg = worker_proto.clone();
            thread::spawn(move || {
                let resp = handle_request(req, &worker_bg);
                responder.respond(resp);
            });
        })
        .with_url("http://svaranva.localhost/")
        .build(&window)?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        if let Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = event
        {
            *control_flow = ControlFlow::Exit;
        }
    });
}
