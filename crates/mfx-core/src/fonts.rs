//! Font registry: bundled fonts, fonts the user installed into MonsterFX, and system fonts.
use anyhow::{anyhow, ensure, Context, Result};
use parking_lot::RwLock;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

include!(concat!(env!("OUT_DIR"), "/fonts.rs"));

pub enum Bytes {
    Static(&'static [u8]),
    Owned(Vec<u8>),
}
impl std::ops::Deref for Bytes {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match self {
            Bytes::Static(b) => b,
            Bytes::Owned(v) => v,
        }
    }
}
pub struct Font {
    pub family: String,
    pub weight: u32,
    pub arabic: bool,
    /// bundled | user | system
    pub source: &'static str,
    pub index: u32,
    path: Option<PathBuf>,
    data: OnceLock<Bytes>,
}
impl Font {
    pub fn data(&self) -> &[u8] {
        self.data.get_or_init(|| Bytes::Owned(self.path.as_ref().and_then(|p| std::fs::read(p).ok()).unwrap_or_default()))
    }
    pub fn face(&self) -> Option<rustybuzz::Face<'_>> {
        rustybuzz::Face::from_slice(self.data(), self.index)
    }
}
#[derive(Serialize, Clone, Debug)]
pub struct Family {
    pub name: String,
    pub weights: Vec<u32>,
    pub arabic: bool,
    pub source: &'static str,
}

pub struct Fonts {
    list: RwLock<Vec<Arc<Font>>>,
}

/// Family, weight and Arabic coverage read from the font's own tables.
fn describe(data: &[u8], index: u32) -> Option<(String, u32, bool)> {
    let f = ttf_parser::Face::parse(data, index).ok()?;
    if f.is_italic() || f.number_of_glyphs() == 0 {
        return None;
    }
    let name = |id: u16| f.names().into_iter().filter(|n| n.name_id == id).filter_map(|n| n.to_string()).find(|s| !s.is_empty());
    let fam = name(ttf_parser::name_id::TYPOGRAPHIC_FAMILY).or_else(|| name(ttf_parser::name_id::FAMILY))?;
    let arabic = "ابتجعمنهوي".chars().all(|c| f.glyph_index(c).is_some());
    Some((fam, f.weight().to_number() as u32, arabic))
}

impl Fonts {
    pub fn bundled() -> Self {
        let list = BUNDLED
            .iter()
            .filter_map(|(_, b)| {
                let (family, weight, arabic) = describe(b, 0)?;
                let data = OnceLock::new();
                let _ = data.set(Bytes::Static(b));
                Some(Arc::new(Font { family, weight, arabic, source: "bundled", index: 0, path: None, data }))
            })
            .collect();
        Fonts { list: RwLock::new(list) }
    }
    pub fn global() -> &'static Fonts {
        static F: OnceLock<Fonts> = OnceLock::new();
        F.get_or_init(Fonts::bundled)
    }
    /// Register every font in a folder. Files are parsed now but their data is reloaded on use.
    pub fn add_dir(&self, dir: &Path, source: &'static str) -> usize {
        let mut n = 0;
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                n += self.add_dir(&p, source);
            } else if self.add_file(&p, source).is_ok() {
                n += 1;
            }
        }
        n
    }
    pub fn add_file(&self, p: &Path, source: &'static str) -> Result<String> {
        let ext = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default();
        ensure!(["ttf", "otf", "ttc"].contains(&ext.as_str()), "only .ttf, .otf and .ttc fonts are supported");
        let data = std::fs::read(p).with_context(|| format!("cannot read {}", p.display()))?;
        let mut fam = None;
        for i in 0..ttf_parser::fonts_in_collection(&data).unwrap_or(1) {
            if let Some((family, weight, arabic)) = describe(&data, i) {
                fam = Some(family.clone());
                let mut l = self.list.write();
                if !l.iter().any(|f| f.family == family && f.weight == weight) {
                    l.push(Arc::new(Font { family, weight, arabic, source, index: i, path: Some(p.into()), data: OnceLock::new() }));
                }
            }
        }
        fam.ok_or_else(|| anyhow!("{} is not a usable upright font", p.display()))
    }
    pub fn families(&self) -> Vec<Family> {
        let mut out: Vec<Family> = vec![];
        for f in self.list.read().iter() {
            match out.iter_mut().find(|x| x.name == f.family) {
                Some(x) => x.weights.push(f.weight),
                None => out.push(Family { name: f.family.clone(), weights: vec![f.weight], arabic: f.arabic, source: f.source }),
            }
        }
        out.iter_mut().for_each(|f| f.weights.sort());
        out
    }
    /// Closest weight in a family.
    pub fn find(&self, family: &str, weight: u32) -> Option<Arc<Font>> {
        self.list.read().iter().filter(|f| f.family.eq_ignore_ascii_case(family)).min_by_key(|f| f.weight.abs_diff(weight)).cloned()
    }
    /// Any font that has a glyph for `c`, bundled ones first.
    pub fn fallback(&self, c: char, weight: u32) -> Option<Arc<Font>> {
        let l = self.list.read();
        let mut v: Vec<_> = l.iter().collect();
        v.sort_by_key(|f| (["bundled", "user", "system"].iter().position(|s| *s == f.source), f.weight.abs_diff(weight)));
        v.into_iter().find(|f| f.face().is_some_and(|x| x.glyph_index(c).is_some())).cloned()
    }
}
