//! Project files: atomic saves, versioned backups, relinking and media collection.
use crate::model::*;
use anyhow::{bail, ensure, Context, Result};
use serde_json::Value;
use std::path::{Path, PathBuf};

pub const EXT: &str = "mfx";

/// Write next to the target, flush, then rename, so a crash never leaves half a project.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    use std::io::Write;
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).with_context(|| format!("cannot create {}", d.display()))?;
    }
    let tmp = path.with_extension(format!("{}.tmp", new_id()));
    let r = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    })();
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r.with_context(|| format!("cannot save {}", path.display()))
}

fn relative(file: &str, dir: &Path) -> Option<String> {
    let f = Path::new(file);
    let base: Vec<_> = dir.components().collect();
    let c: Vec<_> = f.components().collect();
    let n = base.iter().zip(&c).take_while(|(a, b)| a == b).count();
    if n == 0 || base.len() - n > 3 {
        return None;
    }
    let mut out: Vec<String> = vec!["..".into(); base.len() - n];
    out.extend(c[n..].iter().map(|x| x.as_os_str().to_string_lossy().into_owned()));
    Some(out.join("/"))
}

pub fn to_bytes(p: &Project) -> Result<Vec<u8>> {
    Ok(serde_json::to_vec_pretty(p)?)
}

/// Save, keeping the previous version in `backups` (newest ten).
pub fn save(p: &mut Project, path: &Path, backups: Option<&Path>) -> Result<()> {
    let bad = p.validate();
    ensure!(bad.is_empty(), "the project is damaged and was not saved: {}", bad.join("; "));
    let dir = path.parent().unwrap_or(Path::new("."));
    for m in &mut p.media {
        m.rel_path = relative(&m.path, dir);
    }
    if let (Some(b), true) = (backups, path.exists()) {
        let d = b.join(&p.id);
        std::fs::create_dir_all(&d)?;
        let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_millis();
        let _ = std::fs::copy(path, d.join(format!("{ts}.{EXT}")));
        let mut old: Vec<PathBuf> = std::fs::read_dir(&d)?.flatten().map(|e| e.path()).collect();
        old.sort();
        for f in old.iter().rev().skip(10) {
            let _ = std::fs::remove_file(f);
        }
    }
    write_atomic(path, &to_bytes(p)?)
}

pub fn parse(b: &[u8]) -> Result<Project> {
    let v: Value = serde_json::from_slice(b).context("this is not a MonsterFX project, or the file is damaged")?;
    let ver = v["version"].as_u64().unwrap_or(0) as u32;
    ensure!(ver > 0, "this is not a MonsterFX project");
    ensure!(ver <= PROJECT_VERSION, "this project was made with a newer version of MonsterFX");
    let p: Project = serde_json::from_value(v).context("the project file is damaged")?;
    let bad = p.validate();
    ensure!(bad.is_empty(), "the project file is damaged: {}", bad.join("; "));
    Ok(p)
}

/// Load and resolve media, looking beside the project when absolute paths have moved.
pub fn load(path: &Path) -> Result<Project> {
    let b = std::fs::read(path).with_context(|| format!("cannot open {}", path.display()))?;
    let mut p = parse(&b)?;
    let dir = path.parent().unwrap_or(Path::new("."));
    for m in &mut p.media {
        if Path::new(&m.path).is_file() {
            continue;
        }
        if let Some(f) = m.rel_path.as_ref().map(|r| dir.join(r)).filter(|f| f.is_file()) {
            m.path = f.canonicalize().map(clean).unwrap_or(f).to_string_lossy().into_owned();
        }
    }
    let seqs = p.sequences.iter_mut().flat_map(|s| &mut s.tracks);
    for e in p.tracks.iter_mut().chain(seqs).flat_map(|t| &mut t.clips).flat_map(|c| &mut c.effects) {
        if let Some(Param::Str(s)) = e.params.get_mut("asset") {
            let name = s.rsplit(['/', '\\']).next().unwrap_or("").to_string();
            let near = dir.join("Media").join(&name);
            if !name.is_empty() && !Path::new(s.as_str()).is_file() && near.is_file() {
                *s = near.to_string_lossy().into_owned();
            }
        }
    }
    Ok(p)
}
/// Windows canonical paths carry a \\?\ prefix that FFmpeg and people dislike.
pub fn clean(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    s.strip_prefix(r"\\?\").filter(|s| !s.starts_with("UNC")).map(PathBuf::from).unwrap_or(p)
}

pub fn missing(p: &Project) -> Vec<String> {
    p.media.iter().filter(|m| !Path::new(&m.path).is_file()).map(|m| m.id.clone()).collect()
}

/// Look for missing files by name and size in a folder tree. Returns (media id, new path).
pub fn find_missing(p: &Project, dir: &Path) -> Vec<(String, String)> {
    let mut want: Vec<&Media> = { let ids = missing(p); p.media.iter().filter(|m| ids.contains(&m.id)).collect() };
    let mut out = vec![];
    let mut stack = vec![(dir.to_path_buf(), 0)];
    let mut seen = 0;
    while let Some((d, depth)) = stack.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            seen += 1;
            if want.is_empty() || seen > 200_000 {
                return out;
            }
            let path = e.path();
            if path.is_dir() {
                if depth < 8 {
                    stack.push((path, depth + 1));
                }
                continue;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            let size = e.metadata().map_or(0, |m| m.len());
            if let Some(i) = want.iter().position(|m| m.name.eq_ignore_ascii_case(&name) && (m.size == 0 || m.size == size)) {
                out.push((want.remove(i).id.clone(), path.to_string_lossy().into_owned()));
            }
        }
    }
    out
}

/// Copy the project and every file it uses into one folder.
pub fn collect(p: &Project, dir: &Path, progress: &dyn Fn(f64)) -> Result<PathBuf> {
    ensure!(!p.name.trim().is_empty(), "the project has no name");
    let safe: String = p.name.chars().map(|c| if c.is_alphanumeric() || " -_.".contains(c) { c } else { '_' }).collect();
    let root = dir.join(format!("{} (collected)", safe.trim().trim_end_matches('.')));
    if root.exists() {
        bail!("{} already exists", root.display());
    }
    let mdir = root.join("Media");
    std::fs::create_dir_all(&mdir)?;
    let mut q = p.clone();
    let total: u64 = q.media.iter().map(|m| m.size).sum::<u64>().max(1);
    let mut done = 0;
    let mut used = std::collections::HashSet::new();
    let mut copy = |src: &str| -> Result<String> {
        let f = Path::new(src);
        ensure!(f.is_file(), "{src} is missing; relink it before collecting");
        let (stem, ext) = (f.file_stem().unwrap_or_default().to_string_lossy().into_owned(), f.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default());
        let mut name = format!("{stem}{ext}");
        let mut i = 2;
        while !used.insert(name.to_lowercase()) {
            name = format!("{stem} {i}{ext}");
            i += 1;
        }
        let to = mdir.join(name);
        std::fs::copy(f, &to).with_context(|| format!("cannot copy {src}"))?;
        Ok(to.to_string_lossy().into_owned())
    };
    for m in &mut q.media {
        m.path = copy(&m.path)?;
        done += m.size;
        progress(done as f64 / total as f64);
    }
    // LUTs and displacement maps travel too.
    let seqs = q.sequences.iter_mut().flat_map(|s| &mut s.tracks);
    for c in q.tracks.iter_mut().chain(seqs).flat_map(|t| &mut t.clips) {
        for e in &mut c.effects {
            if let Some(Param::Str(s)) = e.params.get_mut("asset").filter(|v| v.str().is_some_and(|s| Path::new(s).is_file())) {
                *s = copy(s)?;
            }
        }
    }
    let out = root.join(format!("{}.{EXT}", safe.trim()));
    save(&mut q, &out, None)?;
    Ok(out)
}
