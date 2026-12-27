//! FFmpeg access: probing, frame-accurate decoding, PCM extraction, thumbnails and proxies.
//! FFmpeg runs as a separate process, so a broken file can never take the editor down with it.
use crate::model::{new_id, Media, MediaKind};
use crate::time::{from_secs, Fps, Ticks, TPS};
use anyhow::{anyhow, bail, ensure, Context, Result};
use parking_lot::Mutex;
use serde_json::Value;
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver};
use std::sync::{Arc, OnceLock};

/// Locate ffmpeg/ffprobe: MFX_FFMPEG_DIR, then folders next to the executable, then PATH.
pub fn tool(name: &str) -> PathBuf {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    let file = |n: &str| if cfg!(windows) { format!("{n}.exe") } else { n.to_string() };
    let dir = DIR.get_or_init(|| {
        let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
        let mut c: Vec<PathBuf> = std::env::var_os("MFX_FFMPEG_DIR").map(PathBuf::from).into_iter().collect();
        if let Some(e) = exe {
            c.extend([e.join("ffmpeg"), e.join("resources/ffmpeg"), e]);
        }
        c.into_iter().find(|d| d.join(file("ffmpeg")).is_file())
    });
    dir.as_ref().map_or_else(|| PathBuf::from(file(name)), |d| d.join(file(name)))
}
pub fn command(name: &str) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(tool(name));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}
/// Run to completion and return stdout; stderr becomes the error text.
pub fn run(name: &str, args: &[&str]) -> Result<Vec<u8>> {
    let o = command(name).args(args).stdin(Stdio::null()).output().with_context(|| format!("could not start {name}; the FFmpeg files that ship with MonsterFX are missing"))?;
    ensure!(o.status.success(), "{}", last_lines(&o.stderr));
    Ok(o.stdout)
}
pub fn last_lines(b: &[u8]) -> String {
    let s = String::from_utf8_lossy(b);
    let l: Vec<&str> = s.lines().filter(|l| !l.trim().is_empty()).collect();
    l[l.len().saturating_sub(4)..].join("\n")
}

fn fps_of(s: &str) -> Option<Fps> {
    let (a, b) = s.split_once('/')?;
    let (a, b): (u32, u32) = (a.parse().ok()?, b.parse().ok()?);
    (a > 0 && b > 0).then(|| Fps::new(a, b))
}

pub fn probe(path: &str) -> Result<Media> {
    let meta = std::fs::metadata(path).with_context(|| format!("cannot open {path}"))?;
    ensure!(meta.is_file(), "{path} is not a file");
    let out = run("ffprobe", &["-v", "error", "-print_format", "json", "-show_format", "-show_streams", path]).with_context(|| format!("{path} is not a media file MonsterFX can read"))?;
    let j: Value = serde_json::from_slice(&out)?;
    let streams = j["streams"].as_array().cloned().unwrap_or_default();
    // Cover art in audio files is reported as a video stream.
    let v = streams.iter().find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"] != 1);
    let a = streams.iter().find(|s| s["codec_type"] == "audio");
    let num = |v: &Value| v.as_str().and_then(|s| s.parse::<f64>().ok()).or(v.as_f64());
    let format = j["format"]["format_name"].as_str().unwrap_or("");
    let mut secs = num(&j["format"]["duration"]).unwrap_or(0.0);
    let still = |v: &Value| {
        let codec = v["codec_name"].as_str().unwrap_or("");
        format.ends_with("_pipe") || format == "image2" || (["png", "mjpeg", "webp", "bmp", "tiff"].contains(&codec) && a.is_none() && secs < 0.06)
    };
    let kind = match (v, a) {
        (Some(v), _) if still(v) => MediaKind::Image,
        (Some(_), _) => MediaKind::Video,
        (None, Some(_)) => MediaKind::Audio,
        _ => bail!("{path} has no video, audio or image content"),
    };
    let (mut w, mut h, mut fps, mut alpha, mut assume_709) = (0, 0, None, false, false);
    let mut codec = String::new();
    if let Some(v) = v {
        w = v["width"].as_u64().unwrap_or(0) as u32;
        h = v["height"].as_u64().unwrap_or(0) as u32;
        let rot = v["side_data_list"].as_array().and_then(|l| l.iter().find_map(|s| s["rotation"].as_f64())).unwrap_or(0.0);
        if (rot.abs() as i64) % 180 == 90 {
            std::mem::swap(&mut w, &mut h);
        }
        // Non-square pixels: decode to the display shape.
        if let Some((n, d)) = v["sample_aspect_ratio"].as_str().and_then(|s| s.split_once(':')) {
            if let (Ok(n), Ok(d)) = (n.parse::<f64>(), d.parse::<f64>()) {
                if n > 0.0 && d > 0.0 && n != d {
                    w = (w as f64 * n / d).round() as u32;
                }
            }
        }
        let avg = v["avg_frame_rate"].as_str().and_then(fps_of);
        let r = v["r_frame_rate"].as_str().and_then(fps_of);
        fps = match (avg, r) {
            // Constant-rate files report both the same; otherwise use the average, tidied.
            (Some(a), Some(r)) if (a.as_f64() / r.as_f64() - 1.0).abs() < 0.002 => Some(r),
            (Some(a), _) => Some(tidy(a)),
            (None, r) => r.filter(|r| r.as_f64() <= 240.0),
        };
        alpha = v["pix_fmt"].as_str().is_some_and(|p| ["rgba", "bgra", "argb", "abgr", "yuva", "ya8", "ya16", "pal8", "gbrap"].iter().any(|x| p.contains(x))) || v["tags"]["alpha_mode"] == "1";
        let cs = v["color_space"].as_str().unwrap_or("unknown");
        let yuv = v["pix_fmt"].as_str().is_some_and(|p| p.starts_with("yuv") || p.starts_with("nv") || p.starts_with("p0"));
        assume_709 = yuv && cs == "unknown" && h >= 720 && kind == MediaKind::Video;
        codec = v["codec_name"].as_str().unwrap_or("").into();
        if secs <= 0.0 {
            secs = num(&v["duration"]).unwrap_or(0.0);
        }
        ensure!(w > 0 && h > 0, "{path} has an unreadable picture size");
    }
    let mut duration = from_secs(secs);
    if kind == MediaKind::Image {
        duration = 0;
        fps = None;
    } else if kind == MediaKind::Video {
        // The picture can be shorter than the container when audio runs long.
        if let (Some(f), Some(n)) = (fps, v.and_then(|v| num(&v["nb_frames"]))) {
            let d = f.frame_to_ticks(n as i64);
            if n > 1.0 && a.is_none() && (d - duration).abs() < TPS {
                duration = d;
            }
        }
        fps = fps.or(Some(Fps::new(30, 1)));
        ensure!(duration > 0, "{path} does not report a duration");
    } else if let Some(a) = a {
        codec = a["codec_name"].as_str().unwrap_or("").into();
        ensure!(duration > 0, "{path} does not report a duration");
    }
    Ok(Media {
        id: new_id(),
        name: Path::new(path).file_name().map_or(path.into(), |n| n.to_string_lossy().into_owned()),
        path: path.into(),
        rel_path: None,
        kind,
        duration,
        width: w,
        height: h,
        fps,
        has_audio: a.is_some() && kind != MediaKind::Image,
        has_alpha: alpha,
        sample_rate: a.and_then(|a| num(&a["sample_rate"])).unwrap_or(0.0) as u32,
        channels: a.and_then(|a| a["channels"].as_u64()).unwrap_or(0) as u32,
        codec,
        size: meta.len(),
        assume_709,
    })
}
/// Snap a measured average rate to the standard rate it is meant to be.
fn tidy(a: Fps) -> Fps {
    let x = a.as_f64();
    for (n, d) in [(24000, 1001), (24, 1), (25, 1), (30000, 1001), (30, 1), (48, 1), (50, 1), (60000, 1001), (60, 1), (120, 1)] {
        if (n as f64 / d as f64 / x - 1.0).abs() < 0.0006 {
            return Fps::new(n, d);
        }
    }
    if x > 240.0 { Fps::new(60, 1) } else { Fps::new((x * 1000.0).round().max(1.0) as u32, 1000) }
}

/// Stable cache key that changes when the file does.
pub fn file_key(path: &str) -> String {
    let m = std::fs::metadata(path).ok();
    let mt = m.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis());
    format!("{:016x}", fnv(format!("{path}|{}|{mt}", m.map_or(0, |m| m.len())).as_bytes()))
}
pub fn fnv(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf29ce484222325, |h, x| (h ^ *x as u64).wrapping_mul(0x100000001b3))
}

pub struct Frame {
    pub w: u32,
    pub h: u32,
    /// Straight-alpha RGBA8.
    pub data: Vec<u8>,
    pub key: u64,
}

struct Stream {
    media: String,
    size: (u32, u32),
    next: i64,
    rx: Receiver<Vec<u8>>,
    child: Child,
    used: u64,
}
impl Drop for Stream {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

type FrameKey = (String, i64, u32, u32);
struct State {
    cache: HashMap<FrameKey, (Arc<Frame>, u64)>,
    bytes: usize,
    streams: Vec<Stream>,
    /// First index past the end, learnt when a decoder runs dry.
    ends: HashMap<String, i64>,
    clock: u64,
    failed: HashMap<String, String>,
}

/// Decoded-frame cache plus a small set of running decoders. Sequential requests are served by
/// reading on from an open decoder; anything else restarts one at the exact frame.
pub struct FramePool {
    st: Mutex<State>,
    pub budget: AtomicU64,
    pub hwaccel: AtomicBool,
    proxies: Mutex<HashMap<String, PathBuf>>,
    pub use_proxies: AtomicBool,
}
impl Default for FramePool {
    fn default() -> Self {
        FramePool {
            st: Mutex::new(State { cache: HashMap::new(), bytes: 0, streams: vec![], ends: HashMap::new(), clock: 0, failed: HashMap::new() }),
            budget: AtomicU64::new(512 << 20),
            hwaccel: AtomicBool::new(false),
            proxies: Default::default(),
            use_proxies: AtomicBool::new(false),
        }
    }
}

impl FramePool {
    pub fn set_proxy(&self, media_id: &str, path: Option<PathBuf>) {
        match path {
            Some(p) => self.proxies.lock().insert(media_id.into(), p),
            None => self.proxies.lock().remove(media_id),
        };
        self.forget(media_id);
    }
    pub fn has_proxy(&self, id: &str) -> bool {
        self.proxies.lock().contains_key(id)
    }
    /// Drop everything known about a media item (relinked, proxied, removed).
    pub fn forget(&self, id: &str) {
        let mut s = self.st.lock();
        s.streams.retain(|x| x.media != id);
        s.cache.retain(|k, _| k.0 != id);
        s.bytes = s.cache.values().map(|f| f.0.data.len()).sum();
        s.ends.remove(id);
        s.failed.remove(id);
    }
    pub fn clear(&self) {
        let mut s = self.st.lock();
        s.streams.clear();
        s.cache.clear();
        s.ends.clear();
        s.failed.clear();
        s.bytes = 0;
    }
    pub fn stats(&self) -> (usize, usize, usize) {
        let s = self.st.lock();
        (s.bytes, s.cache.len(), s.streams.len())
    }

    /// Frame shown at source time `t`, scaled to `w`x`h`.
    pub fn get(&self, m: &Media, t: Ticks, w: u32, h: u32, reverse: bool) -> Result<Arc<Frame>> {
        let fps = m.fps.unwrap_or(Fps::new(1, 1));
        let mut idx = if m.kind == MediaKind::Image { 0 } else { fps.ticks_to_frame(t.clamp(0, (m.duration - 1).max(0))) };
        let mut st = self.st.lock();
        let s = &mut *st;
        if let Some(e) = s.failed.get(&m.id) {
            bail!("{e}");
        }
        for _ in 0..4 {
            if let Some(e) = s.ends.get(&m.id) {
                idx = idx.min(e - 1).max(0);
            }
            s.clock += 1;
            let clock = s.clock;
            if let Some(f) = s.cache.get_mut(&(m.id.clone(), idx, w, h)) {
                f.1 = clock;
                return Ok(f.0.clone());
            }
            let bytes = (w * h * 4) as usize;
            let budget = self.budget.load(Ordering::Relaxed) as usize;
            let ahead = fps.as_f64().ceil() as i64;
            let hit = s.streams.iter().position(|x| x.media == m.id && x.size == (w, h) && x.next <= idx && idx - x.next < ahead);
            let si = match hit {
                Some(i) => i,
                None => {
                    // Playing backwards: decode a run that ends here, then serve it from cache.
                    let run = (budget / 3 / bytes.max(1)).clamp(1, 30) as i64;
                    let from = if reverse { (idx - run + 1).max(0) } else { idx };
                    if s.streams.len() >= 6 {
                        let i = (0..s.streams.len()).min_by_key(|&i| s.streams[i].used).unwrap();
                        s.streams.swap_remove(i);
                    }
                    let x = self.open(m, from, w, h)?;
                    s.streams.push(x);
                    s.streams.len() - 1
                }
            };
            s.streams[si].used = clock;
            let mut dry = false;
            while s.streams[si].next <= idx {
                match s.streams[si].rx.recv() {
                    Ok(data) => {
                        let i = s.streams[si].next;
                        s.streams[si].next += 1;
                        let key = fnv(format!("{}|{i}|{w}|{h}", m.id).as_bytes());
                        s.bytes += data.len();
                        if let Some(old) = s.cache.insert((m.id.clone(), i, w, h), (Arc::new(Frame { w, h, data, key }), clock)) {
                            s.bytes -= old.0.data.len();
                        }
                    }
                    Err(_) => {
                        dry = true;
                        break;
                    }
                }
            }
            while s.bytes > budget && s.cache.len() > 2 {
                let k = s.cache.iter().filter(|(k, _)| k.1 != idx).min_by_key(|(_, v)| v.1).map(|(k, _)| k.clone());
                let Some(k) = k else { break };
                s.bytes -= s.cache.remove(&k).unwrap().0.data.len();
            }
            if dry {
                let mut dead = s.streams.swap_remove(si);
                let end = dead.next;
                let mut err = String::new();
                if let Some(mut e) = dead.child.stderr.take() {
                    let _ = e.read_to_string(&mut err);
                }
                drop(dead);
                if end == 0 {
                    let e = format!("cannot decode {}: {}", m.name, if err.trim().is_empty() { "no frames in file" } else { err.trim() });
                    s.failed.insert(m.id.clone(), e.clone());
                    bail!("{e}");
                }
                // Nothing at the requested start: the file is shorter than its header says.
                let got = s.cache.contains_key(&(m.id.clone(), end - 1, w, h));
                let e = if got { end } else { (end - (fps.as_f64() / 4.0).ceil() as i64).max(1) };
                s.ends.insert(m.id.clone(), e);
            }
        }
        Err(anyhow!("cannot decode a frame from {}", m.name))
    }

    fn open(&self, m: &Media, from: i64, w: u32, h: u32) -> Result<Stream> {
        let proxy = self.use_proxies.load(Ordering::Relaxed).then(|| self.proxies.lock().get(&m.id).cloned()).flatten();
        let path = proxy.map_or(m.path.clone(), |p| p.to_string_lossy().into_owned());
        let mut c = command("ffmpeg");
        c.args(["-v", "error", "-nostdin"]);
        if self.hwaccel.load(Ordering::Relaxed) && m.kind == MediaKind::Video && !m.has_alpha {
            c.args(["-hwaccel", "auto"]);
        }
        if ["vp8", "vp9"].contains(&m.codec.as_str()) && m.has_alpha {
            c.args(["-c:v", if m.codec == "vp8" { "libvpx" } else { "libvpx-vp9" }]); // the native decoders drop alpha
        }
        let mut vf = String::new();
        if m.kind == MediaKind::Video {
            let fps = m.fps.unwrap_or(Fps::new(30, 1));
            if from > 0 {
                // Land a quarter frame early so the wanted frame is the first one kept.
                let t = (from as f64 - 0.25) * fps.den as f64 / fps.num as f64;
                c.args(["-ss", &format!("{t:.6}")]);
            }
            vf = format!("fps={}/{}:start_time=0:round=near,", fps.num, fps.den);
        }
        let matrix = if m.assume_709 { ":in_color_matrix=bt709" } else { "" };
        vf += &format!("scale={w}:{h}:flags=bicubic{matrix},format=rgba");
        c.arg("-i").arg(&path).args(["-map", "0:v:0", "-an", "-sn", "-dn", "-vf", &vf]);
        if m.kind == MediaKind::Image {
            c.args(["-frames:v", "1"]);
        }
        c.args(["-f", "rawvideo", "-pix_fmt", "rgba", "-"]);
        let mut child = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().context("could not start ffmpeg")?;
        let mut out = child.stdout.take().unwrap();
        let bytes = (w * h * 4) as usize;
        let depth = (64usize << 20).checked_div(bytes).unwrap_or(1).clamp(2, 12);
        let (tx, rx) = sync_channel(depth);
        std::thread::spawn(move || loop {
            let mut b = vec![0u8; bytes];
            if out.read_exact(&mut b).is_err() || tx.send(b).is_err() {
                break;
            }
        });
        Ok(Stream { media: m.id.clone(), size: (w, h), next: from, rx, child, used: 0 })
    }
}

/// Stereo f32 PCM for a media file, decoded once and memory-mapped from the cache folder.
pub struct Pcm {
    map: Option<memmap2::Mmap>,
}
pub const PCM_RATE: u32 = 48000;
impl Pcm {
    pub fn samples(&self) -> &[[f32; 2]] {
        self.map.as_ref().map_or(&[], |m| {
            let n = m.len() / 8;
            bytemuck::cast_slice(&m[..n * 8])
        })
    }
}

#[derive(Default)]
pub struct PcmStore {
    pub dir: PathBuf,
    open: Mutex<HashMap<String, Arc<Pcm>>>,
    building: Mutex<HashSet<String>>,
    done: parking_lot::Condvar,
}
impl PcmStore {
    pub fn new(dir: PathBuf) -> Self {
        PcmStore { dir, ..Default::default() }
    }
    /// Already decoded audio, without blocking.
    pub fn ready(&self, m: &Media) -> Option<Arc<Pcm>> {
        self.open.lock().get(&m.id).cloned()
    }
    pub fn forget(&self, id: &str) {
        self.open.lock().remove(id);
    }
    /// Decode if needed and return the samples.
    pub fn load(&self, m: &Media) -> Result<Arc<Pcm>> {
        ensure!(m.has_audio, "{} has no audio", m.name);
        if let Some(p) = self.ready(m) {
            return Ok(p);
        }
        let key = file_key(&m.path);
        {
            let mut b = self.building.lock();
            while b.contains(&key) {
                self.done.wait(&mut b);
            }
            b.insert(key.clone());
        }
        let r = self.build(m, &key);
        self.building.lock().remove(&key);
        self.done.notify_all();
        let p = r?;
        self.open.lock().insert(m.id.clone(), p.clone());
        Ok(p)
    }
    fn build(&self, m: &Media, key: &str) -> Result<Arc<Pcm>> {
        std::fs::create_dir_all(&self.dir)?;
        let f = self.dir.join(format!("{key}.f32"));
        if !f.exists() {
            let tmp = self.dir.join(format!("{key}.{}.part", new_id()));
            // aresample async fills gaps and honours a late start, keeping sound aligned to picture.
            run("ffmpeg", &["-v", "error", "-nostdin", "-y", "-i", &m.path, "-map", "0:a:0", "-vn", "-af", "aresample=48000:async=1:first_pts=0", "-ac", "2", "-f", "f32le", &tmp.to_string_lossy()])
                .with_context(|| format!("cannot decode the audio of {}", m.name))?;
            if std::fs::rename(&tmp, &f).is_err() && !f.exists() {
                bail!("cannot write the audio cache");
            }
        }
        let file = std::fs::File::open(&f)?;
        let len = file.metadata()?.len();
        // SAFETY: cache files are written once under a temporary name and never modified afterwards.
        let map = if len >= 8 { Some(unsafe { memmap2::Mmap::map(&file)? }) } else { None };
        Ok(Arc::new(Pcm { map }))
    }
}

/// Min/max peaks at `per_sec` buckets per second, as interleaved i8 pairs.
pub fn peaks(pcm: &[[f32; 2]], per_sec: u32) -> Vec<i8> {
    let n = (PCM_RATE / per_sec) as usize;
    pcm.chunks(n)
        .flat_map(|c| {
            let (lo, hi) = c.iter().fold((0f32, 0f32), |(l, h), s| {
                let v = (s[0] + s[1]) * 0.5;
                (l.min(v), h.max(v))
            });
            [(lo.max(-1.0) * 127.0) as i8, (hi.min(1.0) * 127.0) as i8]
        })
        .collect()
}

/// JPEG filmstrip: `n` evenly spaced frames in one row.
pub fn filmstrip(m: &Media, n: u32, h: u32) -> Result<Vec<u8>> {
    let w = ((m.width.max(1) as f64 / m.height.max(1) as f64 * h as f64 / 2.0).round() as u32 * 2).max(2);
    if m.kind == MediaKind::Image || n <= 1 {
        let t = format!("{:.3}", crate::time::secs(m.duration) * 0.1);
        return run("ffmpeg", &["-v", "error", "-nostdin", "-ss", &t, "-i", &m.path, "-frames:v", "1", "-vf", &format!("scale={w}:{h}"), "-f", "image2pipe", "-c:v", "mjpeg", "-q:v", "4", "-"]);
    }
    let step = crate::time::secs(m.duration) / n as f64;
    // Keyframe-only decoding keeps this quick on long files; short clips decode everything.
    let mut a = vec!["-v", "error", "-nostdin"];
    if step > 6.0 {
        a.extend(["-skip_frame", "nokey"]);
    }
    let vf = format!("fps=1/{step:.6}:round=up:start_time=0,scale={w}:{h}:flags=fast_bilinear,tpad=stop_mode=clone:stop={n},tile={n}x1");
    a.extend(["-i", &m.path, "-map", "0:v:0", "-an", "-vf", &vf, "-frames:v", "1", "-f", "image2pipe", "-c:v", "mjpeg", "-q:v", "5", "-"]);
    run("ffmpeg", &a)
}

/// Build a light intra-friendly copy for smooth scrubbing.
pub fn make_proxy(m: &Media, out: &Path, cancel: &AtomicBool, progress: &dyn Fn(f64)) -> Result<()> {
    let tmp = out.with_extension("part.mp4");
    let fps = m.fps.unwrap_or(Fps::new(30, 1));
    let mut c = command("ffmpeg");
    let matrix = if m.assume_709 { ":in_color_matrix=bt709" } else { "" };
    c.args(["-v", "error", "-nostdin", "-y", "-progress", "pipe:1", "-i", &m.path, "-map", "0:v:0", "-an", "-vf"])
        .arg(format!("fps={}/{}:start_time=0:round=near,scale=-2:540{matrix}:out_color_matrix=bt709,format=yuv420p", fps.num, fps.den))
        .args(["-colorspace", "bt709", "-c:v", "libx264", "-preset", "veryfast", "-crf", "23", "-g", "12", "-bf", "0"])
        .arg(&tmp);
    let mut ch = c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let out_ = std::io::BufReader::new(ch.stdout.take().unwrap());
    for line in std::io::BufRead::lines(out_).map_while(|l| l.ok()) {
        if let Some(us) = line.strip_prefix("out_time_us=").and_then(|x| x.parse::<f64>().ok()) {
            progress((us / 1e6 / crate::time::secs(m.duration)).clamp(0.0, 1.0));
        }
        if cancel.load(Ordering::Relaxed) {
            let _ = ch.kill();
            let _ = ch.wait();
            let _ = std::fs::remove_file(&tmp);
            bail!("cancelled");
        }
    }
    let o = ch.wait_with_output()?;
    ensure!(o.status.success(), "proxy failed: {}", last_lines(&o.stderr));
    std::fs::rename(&tmp, out)?;
    Ok(())
}

/// Delete least-recently-modified cache files until the folder is under `limit` bytes.
pub fn trim_cache(dir: &Path, limit: u64) -> (u64, u64) {
    let mut files: VecDeque<(std::time::SystemTime, u64, PathBuf)> = VecDeque::new();
    fn walk(d: &Path, out: &mut VecDeque<(std::time::SystemTime, u64, PathBuf)>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            match e.metadata() {
                Ok(m) if m.is_dir() => walk(&e.path(), out),
                Ok(m) => out.push_back((m.modified().unwrap_or(std::time::UNIX_EPOCH), m.len(), e.path())),
                _ => {}
            }
        }
    }
    walk(dir, &mut files);
    files.make_contiguous().sort();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    let before = total;
    while total > limit {
        let Some((_, n, p)) = files.pop_front() else { break };
        if std::fs::remove_file(p).is_ok() {
            total -= n;
        }
    }
    (before, total)
}
