//! Render to file. Frames come from the same `Renderer` as the preview and sound from the same
//! `Mixer`; the output is checked with ffprobe before the export counts as finished.
use crate::audio::Mixer;
use crate::media::{command, last_lines, run, tool, FramePool, PcmStore};
use crate::model::*;
use crate::render::{Opts, Renderer};
use crate::time::{secs, to_samples, Ticks};
use anyhow::{anyhow, bail, ensure, Context, Result};
use serde::Serialize;
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::sync_channel;
use std::sync::{Arc, OnceLock};
use std::time::Instant;

#[derive(Clone, Debug, Serialize, Default)]
pub struct Progress {
    /// preparing | audio | rendering | finishing | verifying
    pub stage: String,
    pub frame: i64,
    pub total: i64,
    /// Rendered frames per second.
    pub speed: f64,
    pub eta: f64,
    pub bytes: u64,
    pub estimate: u64,
}
#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub path: String,
    pub bytes: u64,
    pub duration: f64,
    pub frames: i64,
    pub seconds: f64,
    pub encoder: String,
    pub warnings: Vec<String>,
    pub log: Vec<String>,
}
#[derive(Clone, Debug, Serialize)]
pub struct EncoderInfo {
    pub codec: &'static str,
    pub encoder: &'static str,
    pub ffmpeg: &'static str,
}
const ENCODERS: &[(&str, &str, &str)] = &[
    ("h264", "software", "libx264"),
    ("h264", "nvenc", "h264_nvenc"),
    ("h264", "qsv", "h264_qsv"),
    ("h264", "amf", "h264_amf"),
    ("h265", "software", "libx265"),
    ("h265", "nvenc", "hevc_nvenc"),
    ("h265", "qsv", "hevc_qsv"),
    ("h265", "amf", "hevc_amf"),
    ("av1", "software", "libsvtav1"),
    ("av1", "nvenc", "av1_nvenc"),
    ("av1", "qsv", "av1_qsv"),
    ("av1", "amf", "av1_amf"),
    ("vp9", "software", "libvpx-vp9"),
    ("prores", "software", "prores_ks"),
];

/// Encoders that really work on this machine, found by encoding a few frames with each.
pub fn encoders() -> &'static [EncoderInfo] {
    static E: OnceLock<Vec<EncoderInfo>> = OnceLock::new();
    E.get_or_init(|| {
        let hs: Vec<_> = ENCODERS
            .iter()
            .map(|&(codec, encoder, ff)| {
                std::thread::spawn(move || {
                    let pix = if ff == "prores_ks" { "yuv422p10le" } else { "yuv420p" };
                    let ok = run("ffmpeg", &["-v", "error", "-nostdin", "-f", "lavfi", "-i", "color=gray:s=640x360:r=30", "-frames:v", "4", "-pix_fmt", pix, "-c:v", ff, "-f", "null", "-"]).is_ok();
                    ok.then_some(EncoderInfo { codec, encoder, ffmpeg: ff })
                })
            })
            .collect();
        hs.into_iter().filter_map(|h| h.join().ok().flatten()).collect()
    })
}

pub fn audio_only(c: &str) -> bool {
    ["wav", "mp3", "m4a", "flac"].contains(&c)
}

/// Problems that would stop an export, in plain words.
pub fn check(s: &ExportSettings) -> Result<()> {
    if audio_only(&s.container) {
        return Ok(());
    }
    let ok: &[&str] = match s.container.as_str() {
        "mp4" => &["h264", "h265", "av1"],
        "mov" => &["h264", "h265", "prores"],
        "webm" => &["vp9", "av1"],
        c => bail!("unknown file type '{c}'"),
    };
    ensure!(ok.contains(&s.codec.as_str()), "{} files cannot hold {}; choose {}", s.container.to_uppercase(), s.codec, ok.join(", "));
    ensure!((16..=8192).contains(&s.width) && (16..=8192).contains(&s.height), "export size must be between 16 and 8192 pixels");
    ensure!(s.width % 2 == 0 && s.height % 2 == 0, "export width and height must be even numbers");
    ensure!((1.0..=240.0).contains(&s.fps.as_f64()), "export frame rate must be between 1 and 240");
    ensure!(encoders().iter().any(|e| e.codec == s.codec && e.encoder == s.encoder), "the {} {} encoder does not work on this computer; choose software encoding", s.encoder, s.codec);
    Ok(())
}

/// Rough output size in bytes, before encoding.
pub fn estimate(s: &ExportSettings, dur: Ticks) -> u64 {
    let d = secs(dur);
    let audio = match s.container.as_str() {
        "wav" => return (d * s.sample_rate as f64 * 6.0) as u64,
        "flac" => return (d * s.sample_rate as f64 * 3.5) as u64,
        _ => s.audio_kbps as f64 * 125.0,
    };
    if audio_only(&s.container) {
        return (d * audio) as u64;
    }
    let px = s.width as f64 * s.height as f64 * s.fps.as_f64();
    let v = if s.codec == "prores" {
        px * 2.6 / 8.0
    } else if s.rate_mode == "bitrate" {
        s.bitrate_kbps as f64 * 125.0
    } else {
        let k = match s.codec.as_str() { "h264" => 0.105, "h265" => 0.065, _ => 0.055 };
        px * k * 2f64.powf((s.quality as f64 - 75.0) / 14.0) / 8.0
    };
    (d * (v + audio)) as u64
}

fn video_args(s: &ExportSettings, ff: &str) -> Vec<String> {
    let q = s.quality.min(100) as f64;
    let mut a: Vec<String> = vec!["-c:v".into(), ff.into()];
    let mut add = |v: &[&str]| a.extend(v.iter().map(|x| x.to_string()));
    let rate = format!("{}k", s.bitrate_kbps.max(100));
    let buf = format!("{}k", s.bitrate_kbps.max(100) * 2);
    let by_rate = s.rate_mode == "bitrate";
    let preset = if ["ultrafast", "veryfast", "fast", "medium", "slow", "slower"].contains(&s.preset.as_str()) { s.preset.as_str() } else { "medium" };
    // 0..100 maps onto each encoder's own quality scale.
    let cq = |lo: f64, hi: f64| format!("{}", (lo + (hi - lo) * q / 100.0).round() as i32);
    match ff {
        "libx264" | "libx265" => {
            add(&["-preset", preset]);
            if by_rate { add(&["-b:v", &rate, "-maxrate", &rate, "-bufsize", &buf]) } else { add(&["-crf", &if ff == "libx264" { cq(36.0, 12.0) } else { cq(38.0, 14.0) }]) }
            if ff == "libx265" {
                add(&["-tag:v", "hvc1", "-x265-params", "log-level=error"]);
            }
        }
        "libsvtav1" => {
            add(&["-preset", match preset { "ultrafast" => "12", "veryfast" => "10", "fast" => "9", "medium" => "7", "slow" => "5", _ => "4" }]);
            if by_rate { add(&["-b:v", &rate]) } else { add(&["-crf", &cq(55.0, 18.0)]) }
        }
        "libvpx-vp9" => {
            add(&["-row-mt", "1", "-threads", "8", "-deadline", "good", "-cpu-used", match preset { "ultrafast" | "veryfast" => "5", "fast" => "4", "medium" => "3", _ => "1" }]);
            if by_rate { add(&["-b:v", &rate]) } else { add(&["-b:v", "0", "-crf", &cq(50.0, 15.0)]) }
        }
        "prores_ks" => add(&["-profile:v", if q >= 85.0 { "3" } else if q >= 50.0 { "2" } else { "1" }, "-vendor", "apl0"]),
        x if x.ends_with("_nvenc") => {
            add(&["-preset", match preset { "ultrafast" => "p1", "veryfast" => "p2", "fast" => "p3", "medium" => "p5", _ => "p7" }, "-tune", "hq"]);
            if by_rate { add(&["-rc", "vbr", "-b:v", &rate, "-maxrate", &rate, "-bufsize", &buf]) } else { add(&["-rc", "vbr", "-cq", &cq(38.0, 14.0), "-b:v", "0"]) }
        }
        x if x.ends_with("_qsv") => {
            add(&["-preset", if preset == "ultrafast" { "veryfast" } else { preset }]);
            if by_rate { add(&["-b:v", &rate, "-maxrate", &rate]) } else { add(&["-global_quality", &cq(38.0, 14.0)]) }
        }
        _ => {
            if by_rate { add(&["-b:v", &rate]) } else { let c = cq(38.0, 14.0); add(&["-rc", "cqp", "-qp_i", &c, "-qp_p", &c]) }
        }
    }
    if ff.starts_with("hevc_") {
        a.extend(["-tag:v".into(), "hvc1".into()]);
    }
    a
}
fn audio_args(s: &ExportSettings) -> Vec<String> {
    let br = format!("{}k", s.audio_kbps.clamp(32, 512));
    let mut a: Vec<String> = match s.container.as_str() {
        "wav" => vec!["-c:a", "pcm_s24le"],
        "flac" => vec!["-c:a", "flac"],
        "mp3" => vec!["-c:a", "libmp3lame", "-b:a", &br],
        "webm" => vec!["-c:a", "libopus", "-b:a", &br],
        _ if s.codec == "prores" && !audio_only(&s.container) => vec!["-c:a", "pcm_s24le"],
        _ => vec!["-c:a", "aac", "-b:a", &br],
    }
    .into_iter()
    .map(String::from)
    .collect();
    let rate = if s.container == "webm" { 48000 } else { s.sample_rate };
    a.extend(["-ar".into(), rate.to_string()]);
    a
}

fn has_sound(p: &Project, tracks: &[Track]) -> bool {
    tracks.iter().filter(|t| !t.muted).flat_map(|t| &t.clips).any(|c| match &c.content {
        Content::Media { media_id } => !c.audio.muted && !c.freeze && p.media(media_id).is_some_and(|m| m.has_audio),
        Content::Sequence { sequence_id } => p.sequence(sequence_id).is_some_and(|s| has_sound(p, &s.tracks)),
        _ => false,
    })
}

struct Cleanup(Vec<PathBuf>);
impl Drop for Cleanup {
    fn drop(&mut self) {
        self.0.iter().for_each(|f| drop(std::fs::remove_file(f)));
    }
}

pub fn export(p: &Project, s: &ExportSettings, out: &Path, pcm: &Arc<PcmStore>, tmp: &Path, gpu: &str, hw: bool, cancel: &AtomicBool, on: &dyn Fn(Progress)) -> Result<Report> {
    let t0 = Instant::now();
    let mut log = vec![];
    let mut warnings = vec![];
    let mut say = |x: String| { log::info!("export: {x}"); log.push(format!("[{:7.2}s] {x}", t0.elapsed().as_secs_f64())) };
    on(Progress { stage: "preparing".into(), ..Default::default() });
    check(s)?;
    let bad = p.validate();
    ensure!(bad.is_empty(), "the project is damaged: {}", bad.join("; "));
    let used: std::collections::HashSet<&str> = p.tracks.iter().chain(p.sequences.iter().flat_map(|s| &s.tracks)).flat_map(|t| &t.clips).filter_map(|c| c.media_id()).collect();
    let gone: Vec<&str> = p.media.iter().filter(|m| used.contains(m.id.as_str()) && !Path::new(&m.path).is_file()).map(|m| m.name.as_str()).collect();
    ensure!(gone.is_empty(), "these files are missing; relink them first: {}", gone.join(", "));
    let (a, b) = s.range.unwrap_or((0, p.duration()));
    let b = b.min(p.duration());
    ensure!(b > a, "the timeline is empty, so there is nothing to export");
    let sound_only = audio_only(&s.container);
    let fps = s.fps;
    let first = fps.ticks_to_frame(a);
    let total = if sound_only { 0 } else { (fps.ticks_to_frame(b - 1) - first + 1).max(1) };
    let dur = if sound_only { b - a } else { fps.frame_to_ticks(first + total) - fps.frame_to_ticks(first) };
    let start = if sound_only { a } else { fps.frame_to_ticks(first) };
    std::fs::create_dir_all(tmp)?;
    if let Some(d) = out.parent() {
        std::fs::create_dir_all(d).with_context(|| format!("cannot write to {}", d.display()))?;
    }
    let part = out.with_file_name(format!(".{}.part.{}", new_id(), s.container));
    let raw = tmp.join(format!("{}.f32", new_id()));
    let _clean = Cleanup(vec![part.clone(), raw.clone()]);

    // Sound first, mixed offline block by block.
    let sound = has_sound(p, &p.tracks);
    ensure!(sound || !sound_only, "there is no audible sound on the timeline");
    if sound {
        let rate = p.settings.sample_rate;
        for m in p.media.iter().filter(|m| used.contains(m.id.as_str()) && m.has_audio) {
            pcm.load(m)?;
        }
        let mut f = std::io::BufWriter::new(std::fs::File::create(&raw).context("cannot write temporary audio")?);
        let mut mx = Mixer::default();
        let (s0, n) = (to_samples(start, rate), to_samples(start + dur, rate) - to_samples(start, rate));
        let mut buf = vec![[0f32; 2]; 2048];
        let (mut i, mut peak) = (0, 0f32);
        while i < n {
            let k = (n - i).min(2048) as usize;
            mx.mix(p, None, s0 + i, &mut buf[..k], pcm, true);
            buf[..k].iter_mut().flatten().for_each(|v| { peak = peak.max(v.abs()); *v = v.clamp(-1.0, 1.0) });
            f.write_all(bytemuck::cast_slice(&buf[..k]))?;
            i += k as i64;
            if i % (2048 * 64) == 0 {
                on(Progress { stage: "audio".into(), frame: i, total: n, ..Default::default() });
                ensure!(!cancel.load(Ordering::Relaxed), "cancelled");
            }
        }
        f.flush()?;
        say(format!("mixed {n} audio samples at {rate} Hz, peak {:.1} dBFS", 20.0 * peak.max(1e-6).log10()));
        if peak > 1.0 {
            warnings.push(format!("The mix was {:.1} dB too loud and was clipped. Lower the master volume or add a limiter.", 20.0 * peak.log10()));
        }
    }
    let rate = p.settings.sample_rate.to_string();
    let snd = ["-f", "f32le", "-ar", &rate, "-ac", "2", "-i"];
    let ff = encoders().iter().find(|e| e.codec == s.codec && e.encoder == s.encoder).map(|e| e.ffmpeg);
    let mut c = command("ffmpeg");
    c.args(["-v", "error", "-nostdin", "-y"]);
    if !sound_only {
        c.args(["-f", "rawvideo", "-pix_fmt", "rgba", "-s", &format!("{}x{}", s.width, s.height), "-framerate", &format!("{}/{}", fps.num, fps.den), "-i", "pipe:0"]);
    }
    if sound {
        c.args(snd).arg(&raw);
    }
    if !sound_only {
        let pix = if s.codec == "prores" { "yuv422p10le" } else { "yuv420p" };
        c.args(["-map", "0:v"]);
        if sound {
            c.args(["-map", "1:a"]);
        }
        c.args(["-vf", &format!("scale=flags=accurate_rnd+full_chroma_int:out_color_matrix=bt709:out_range=tv,format={pix}")]);
        c.args(video_args(s, ff.ok_or_else(|| anyhow!("no encoder"))?));
        c.args(["-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv"]);
        c.args(["-g", &((fps.as_f64() * 2.0).round() as i64).to_string(), "-fps_mode", "cfr"]);
        if s.codec == "prores" {
            c.args(["-g", "1"]);
        }
    }
    if sound {
        c.args(audio_args(s));
    }
    if ["mp4", "mov", "m4a"].contains(&s.container.as_str()) {
        c.args(["-movflags", "+faststart"]);
    }
    c.arg(&part);
    say(format!("{} {}", tool("ffmpeg").display(), c.get_args().map(|a| a.to_string_lossy()).collect::<Vec<_>>().join(" ")));
    let mut ch = c.stdin(if sound_only { Stdio::null() } else { Stdio::piped() }).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().context("could not start ffmpeg")?;
    let mut err = ch.stderr.take().unwrap();
    let errs = std::thread::spawn(move || { let mut v = vec![]; let _ = err.read_to_end(&mut v); v });
    let kill = |mut ch: std::process::Child| { let _ = ch.kill(); let _ = ch.wait(); };

    if !sound_only {
        let pool = Arc::new(FramePool::default());
        pool.hwaccel.store(hw, Ordering::Relaxed);
        let mut r = match Renderer::new(pool, gpu) {
            Ok(r) => r,
            Err(e) => { kill(ch); return Err(e) }
        };
        say(format!("rendering {total} frames at {}x{} on {} ({:?})", s.width, s.height, r.adapter.name, r.adapter.backend));
        let mut pipe = ch.stdin.take().unwrap();
        // A writer thread keeps the GPU busy while the encoder consumes frames.
        let (tx, rx) = sync_channel::<Vec<u8>>(3);
        let w = std::thread::spawn(move || -> std::io::Result<()> {
            for f in rx {
                pipe.write_all(&f)?;
            }
            pipe.flush()
        });
        let t1 = Instant::now();
        let mut fly = VecDeque::new();
        let o = Opts { w: s.width, h: s.height, ..Default::default() };
        let (mut issue, mut fail) = (None, None);
        'all: for i in 0..=total {
            if cancel.load(Ordering::Relaxed) {
                fail = Some(anyhow!("cancelled"));
                break;
            }
            if i < total {
                match r.submit(p, fps.frame_to_ticks(first + i), o) {
                    Ok(x) => fly.push_back(x),
                    Err(e) => { fail = Some(e.context(format!("frame {}", first + i))); break }
                }
                if let Some(x) = r.issues.first() {
                    issue = Some(anyhow!("frame {}: {x}", first + i));
                    break;
                }
            }
            while fly.len() > if i < total { 2 } else { 0 } {
                let sent = r.finish(fly.pop_front().unwrap()).map(|img| tx.send(img.rgba).is_ok());
                match sent {
                    Ok(true) => {}
                    Ok(false) => break 'all, // the encoder died; its message is reported below
                    Err(e) => { fail = Some(e); break 'all }
                }
            }
            if i % 5 == 0 || i == total {
                let v = i as f64 / t1.elapsed().as_secs_f64().max(1e-6);
                let bytes = std::fs::metadata(&part).map_or(0, |m| m.len());
                let est = if i > total / 10 && bytes > 100_000 { (bytes as f64 * total as f64 / i as f64) as u64 } else { estimate(s, dur) };
                on(Progress { stage: "rendering".into(), frame: i.min(total), total, speed: v, eta: (total - i) as f64 / v.max(1e-6), bytes, estimate: est });
            }
        }
        drop(tx);
        if let Some(e) = fail.or(issue) {
            kill(ch);
            let _ = w.join();
            return Err(e);
        }
        on(Progress { stage: "finishing".into(), frame: total, total, ..Default::default() });
        let wr = w.join().map_err(|_| anyhow!("the export writer crashed"))?;
        if wr.is_err() {
            let _ = ch.wait();
            let e = errs.join().unwrap_or_default();
            bail!("the encoder stopped: {}", last_lines(&e));
        }
        say(format!("rendered in {:.2}s ({:.1} fps)", t1.elapsed().as_secs_f64(), total as f64 / t1.elapsed().as_secs_f64()));
    }
    // Wait for the encoder to finish, still honouring cancel.
    let st = loop {
        if let Some(st) = ch.try_wait()? {
            break st;
        }
        if cancel.load(Ordering::Relaxed) {
            kill(ch);
            bail!("cancelled");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    let e = errs.join().unwrap_or_default();
    ensure!(st.success(), "the encoder failed: {}", last_lines(&e));
    if !e.is_empty() {
        say(format!("encoder: {}", last_lines(&e)));
    }
    on(Progress { stage: "verifying".into(), frame: total, total, ..Default::default() });
    let len = verify(&part, s, dur, total, sound)?;
    say(format!("verified: {len:.3}s, {total} frames, {}", if sound { "picture and sound present" } else { "no sound on the timeline" }));
    if out.exists() {
        std::fs::remove_file(out).with_context(|| format!("{} is in use by another program", out.display()))?;
    }
    std::fs::rename(&part, out).with_context(|| format!("cannot create {}", out.display()))?;
    Ok(Report { path: out.to_string_lossy().into_owned(), bytes: std::fs::metadata(out)?.len(), duration: len, frames: total, seconds: t0.elapsed().as_secs_f64(), encoder: ff.filter(|_| !sound_only).unwrap_or("audio").into(), warnings, log })
}

/// Confirm streams, size, frame count and length. Returns the measured duration in seconds.
pub fn verify(path: &Path, s: &ExportSettings, dur: Ticks, frames: i64, sound: bool) -> Result<f64> {
    let j: serde_json::Value = serde_json::from_slice(&run("ffprobe", &["-v", "error", "-count_packets", "-print_format", "json", "-show_streams", "-show_format", &path.to_string_lossy()]).context("the exported file cannot be read back")?)?;
    let st = j["streams"].as_array().cloned().unwrap_or_default();
    let num = |v: &serde_json::Value| v.as_str().and_then(|s| s.parse::<f64>().ok()).unwrap_or(-1.0);
    if frames > 0 {
        let v = st.iter().find(|s| s["codec_type"] == "video").ok_or_else(|| anyhow!("verification failed: the file has no picture"))?;
        ensure!(v["width"] == s.width && v["height"] == s.height, "verification failed: the picture size is wrong");
        let n = num(&v["nb_read_packets"]) as i64;
        ensure!(n == frames, "verification failed: {n} of {frames} frames were written");
    }
    ensure!(!sound || st.iter().any(|s| s["codec_type"] == "audio"), "verification failed: the file has no sound");
    let d = num(&j["format"]["duration"]);
    ensure!((d - secs(dur)).abs() < 0.15, "verification failed: the file is {d:.2}s long instead of {:.2}s", secs(dur));
    Ok(d)
}
