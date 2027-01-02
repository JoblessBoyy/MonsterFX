//! Registry of effects, transitions and overlays. Definitions live next to their shader code in
//! assets/shaders/*.wgsl, so an entry cannot exist without an implementation. File format:
//!
//! ```text
//! //@ id|Name|Category|cost|flags|tags      flags: geo, passes=N, taps=N, dt=param, asset=lut|image, blend=mode, hold=param
//! //# param|Label|min|max|default           (or  color|#hex  /  choice:A,B|index  /  asset| )
//! //! Preset name|param=value,param=value
//! WGSL statements returning a premultiplied vec4f
//! ```
use crate::model::{Param, Params};
use anyhow::{anyhow, ensure, Result};
use serde::Serialize;
use std::sync::OnceLock;

pub const PRELUDE: &str = include_str!("../../../assets/shaders/prelude.wgsl");
pub const BLEND_MODES: &[&str] = &[
    "normal", "multiply", "screen", "overlay", "add", "darken", "lighten", "color_dodge", "color_burn", "hard_light", "soft_light", "difference", "exclusion", "subtract", "hue", "saturation", "color",
    "luminosity", "stencil_alpha", "stencil_luma", "silhouette_alpha", "behind",
];
pub const MAX_FLOATS: usize = 24;

#[derive(Clone, Debug, Serialize)]
pub struct ParamDef {
    pub id: String,
    pub name: String,
    /// num | color | choice | asset
    pub kind: String,
    pub min: f64,
    pub max: f64,
    pub default: Param,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Preset {
    pub name: String,
    pub params: Params,
}
#[derive(Clone, Debug, Serialize)]
pub struct FxDef {
    pub id: String,
    pub name: String,
    pub category: String,
    /// light | medium | heavy
    pub cost: String,
    pub tags: Vec<String>,
    pub params: Vec<ParamDef>,
    pub presets: Vec<Preset>,
    /// What the item can be applied to.
    pub media: Vec<&'static str>,
    pub passes: u32,
    pub taps: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blend: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asset: Option<String>,
    #[serde(skip)]
    pub tap_param: Option<String>,
    /// Parameter with the frame rate this effect holds everything to.
    #[serde(skip)]
    pub hold: Option<String>,
    /// The shader applies intensity itself (geometric effects would ghost if cross-faded).
    #[serde(skip)]
    pub own_mix: bool,
    #[serde(skip)]
    pub body: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Effect,
    Transition,
    Overlay,
}

fn parse(text: &str, kind: Kind) -> Vec<FxDef> {
    let mut out: Vec<FxDef> = vec![];
    for line in text.lines() {
        if let Some(h) = line.strip_prefix("//@ ") {
            let f: Vec<&str> = h.split('|').collect();
            assert!(f.len() == 6, "bad shader header: {h}");
            let mut d = FxDef {
                id: f[0].into(),
                name: f[1].into(),
                category: f[2].into(),
                cost: f[3].into(),
                tags: f[5].split(',').filter(|s| !s.is_empty()).map(|s| s.trim().to_string()).collect(),
                params: vec![],
                presets: vec![],
                media: match kind {
                    Kind::Effect => vec!["video", "image", "text", "overlay", "adjustment", "compound"],
                    Kind::Transition => vec!["video", "image", "text", "overlay", "compound"],
                    Kind::Overlay => vec!["overlay track", "video track"],
                },
                passes: 1,
                taps: 0,
                blend: None,
                asset: None,
                tap_param: None,
                hold: None,
                own_mix: false,
                body: String::new(),
            };
            for flag in f[4].split(',').filter(|s| !s.is_empty()) {
                match flag.split_once('=') {
                    None if flag == "geo" => d.own_mix = true,
                    Some(("passes", n)) => d.passes = n.parse().unwrap(),
                    Some(("taps", n)) => d.taps = n.parse().unwrap(),
                    Some(("dt", p)) => d.tap_param = Some(p.into()),
                    Some(("hold", p)) => d.hold = Some(p.into()),
                    Some(("asset", a)) => d.asset = Some(a.into()),
                    Some(("blend", b)) => d.blend = Some(b.into()),
                    _ => panic!("bad flag {flag} on {}", d.id),
                }
            }
            out.push(d);
        } else if let Some(p) = line.strip_prefix("//# ") {
            let f: Vec<&str> = p.split('|').collect();
            let (id, name) = (f[0].to_string(), f[1].to_string());
            let def = if f[2] == "color" {
                ParamDef { id, name, kind: "color".into(), min: 0.0, max: 0.0, default: Param::Str(f[3].into()), choices: vec![] }
            } else if f[2] == "asset" {
                ParamDef { id, name, kind: "asset".into(), min: 0.0, max: 0.0, default: Param::Str(String::new()), choices: vec![] }
            } else if let Some(c) = f[2].strip_prefix("choice:") {
                let choices: Vec<String> = c.split(',').map(String::from).collect();
                ParamDef { id, name, kind: "choice".into(), min: 0.0, max: choices.len() as f64 - 1.0, default: Param::Num(f[3].parse().unwrap()), choices }
            } else {
                ParamDef { id, name, kind: "num".into(), min: f[2].parse().unwrap(), max: f[3].parse().unwrap(), default: Param::Num(f[4].parse().unwrap()), choices: vec![] }
            };
            out.last_mut().unwrap().params.push(def);
        } else if let Some(p) = line.strip_prefix("//! ") {
            let (name, rest) = p.split_once('|').unwrap();
            let params = rest.split(',').map(|kv| kv.split_once('=').unwrap()).map(|(k, v)| (k.to_string(), v.parse().map_or_else(|_| Param::Str(v.into()), Param::Num))).collect();
            out.last_mut().unwrap().presets.push(Preset { name: name.into(), params });
        } else if let Some(d) = out.last_mut() {
            d.body.push_str(line);
            d.body.push('\n');
        }
    }
    out
}

pub fn effects() -> &'static [FxDef] {
    static L: OnceLock<Vec<FxDef>> = OnceLock::new();
    L.get_or_init(|| {
        let mut v = parse(include_str!("../../../assets/shaders/effects_a.wgsl"), Kind::Effect);
        v.extend(parse(include_str!("../../../assets/shaders/effects_b.wgsl"), Kind::Effect));
        v
    })
}
pub fn transitions() -> &'static [FxDef] {
    static L: OnceLock<Vec<FxDef>> = OnceLock::new();
    L.get_or_init(|| parse(include_str!("../../../assets/shaders/transitions.wgsl"), Kind::Transition))
}
pub fn overlays() -> &'static [FxDef] {
    static L: OnceLock<Vec<FxDef>> = OnceLock::new();
    L.get_or_init(|| parse(include_str!("../../../assets/shaders/overlays.wgsl"), Kind::Overlay))
}
pub fn list(kind: Kind) -> &'static [FxDef] {
    match kind {
        Kind::Effect => effects(),
        Kind::Transition => transitions(),
        Kind::Overlay => overlays(),
    }
}
pub fn effect(id: &str) -> Option<&'static FxDef> {
    effects().iter().find(|d| d.id == id)
}
pub fn transition(id: &str) -> Option<&'static FxDef> {
    transitions().iter().find(|d| d.id == id)
}
pub fn overlay(id: &str) -> Option<&'static FxDef> {
    overlays().iter().find(|d| d.id == id)
}

/// Complete shader for a definition.
pub fn wgsl(d: &FxDef) -> String {
    let mut lets = String::from("let k = u.k; let P = u.progress; let pass_i = i32(u.pass_ix);\n");
    let slot = |i: usize| format!("u.p[{}].{}", i / 4, ["x", "y", "z", "w"][i % 4]);
    let mut i = 0;
    for p in &d.params {
        match p.kind.as_str() {
            "asset" => {}
            "color" => {
                lets += &format!("let {} = vec3f({}, {}, {});\n", p.id, slot(i), slot(i + 1), slot(i + 2));
                i += 3;
            }
            _ => {
                lets += &format!("let {} = {};\n", p.id, slot(i));
                i += 1;
            }
        }
    }
    assert!(i <= MAX_FLOATS, "{} has too many parameters", d.id);
    let main = if d.own_mix || d.blend.is_some() {
        "return fx(v.uv);".to_string()
    } else {
        format!("let c = fx(v.uv); if (u.pass_ix < {}.0) {{ return c; }} return mix(o(v.uv), c, u.k);", d.passes - 1)
    };
    // A transition samples the outgoing clip as `org`; it must never be mixed back in.
    let main = if transition(&d.id).is_some_and(|t| std::ptr::eq(t, d)) { "return fx(v.uv);".into() } else { main };
    format!("{PRELUDE}\nfn fx(uv: vec2f) -> vec4f {{\n{lets}{}}}\n@fragment fn fs(v: V) -> @location(0) vec4f {{ {main} }}\n", d.body)
}

pub fn parse_color(s: &str) -> Option<[f32; 3]> {
    let h = s.strip_prefix('#')?;
    if !h.is_ascii() {
        return None;
    }
    let h = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect() } else { h.to_string() };
    if h.len() != 6 && h.len() != 8 {
        return None;
    }
    let b = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok().map(|v| v as f32 / 255.0);
    Some([b(0)?, b(2)?, b(4)?])
}

/// Validate a parameter map against its definition: unknown names and wrong types are errors,
/// out-of-range numbers are clamped.
pub fn check_params(defs: &[ParamDef], p: &mut Params) -> Result<()> {
    for (k, v) in p.iter_mut() {
        let d = defs.iter().find(|d| &d.id == k).ok_or_else(|| anyhow!("there is no parameter '{k}' (available: {})", defs.iter().map(|d| d.id.as_str()).collect::<Vec<_>>().join(", ")))?;
        match d.kind.as_str() {
            "color" => ensure!(v.str().and_then(parse_color).is_some(), "'{k}' must be a #rrggbb colour"),
            "asset" => ensure!(v.str().is_some(), "'{k}' must be a file path"),
            "choice" => {
                if let Some(s) = v.str() {
                    let i = d.choices.iter().position(|c| c.eq_ignore_ascii_case(s)).ok_or_else(|| anyhow!("'{k}' must be one of {}", d.choices.join(", ")))?;
                    *v = Param::Num(i as f64);
                }
                let n = v.num().unwrap_or(f64::NAN);
                ensure!(n.is_finite(), "'{k}' must be a number");
                *v = Param::Num(n.round().clamp(d.min, d.max));
            }
            _ => {
                let n = v.num().unwrap_or(f64::NAN);
                ensure!(n.is_finite(), "'{k}' must be a number");
                *v = Param::Num(n.clamp(d.min, d.max));
            }
        }
    }
    Ok(())
}

/// Pack parameters in declaration order; `key` supplies keyframed values.
pub fn pack(defs: &[ParamDef], p: &Params, key: impl Fn(&str) -> Option<f64>) -> [f32; MAX_FLOATS] {
    let mut out = [0.0; MAX_FLOATS];
    let mut i = 0;
    for d in defs {
        let v = p.get(&d.id).unwrap_or(&d.default);
        match d.kind.as_str() {
            "asset" => {}
            "color" => {
                let c = v.str().and_then(parse_color).unwrap_or([1.0; 3]);
                out[i..i + 3].copy_from_slice(&c);
                i += 3;
            }
            _ => {
                let x = key(&d.id).or(v.num()).unwrap_or(0.0);
                out[i] = x.clamp(d.min, d.max) as f32;
                i += 1;
            }
        }
    }
    out
}

/// Parse a .cube 3D LUT into RGBA16F-friendly slices (blue = slice). Returns (size, rgba f32).
pub fn parse_cube(text: &str) -> Result<(u32, Vec<[f32; 4]>)> {
    let (mut n, mut lo, mut hi) = (0u32, [0f32; 3], [1f32; 3]);
    let mut v = vec![];
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let w: Vec<&str> = line.split_whitespace().collect();
        let nums = |s: &[&str]| -> Option<[f32; 3]> { Some([s.first()?.parse().ok()?, s.get(1)?.parse().ok()?, s.get(2)?.parse().ok()?]) };
        match w[0] {
            "TITLE" => {}
            "LUT_3D_SIZE" => n = w.get(1).and_then(|x| x.parse().ok()).unwrap_or(0),
            "LUT_1D_SIZE" => anyhow::bail!("1D LUTs are not supported; use a 3D .cube file"),
            "DOMAIN_MIN" => lo = nums(&w[1..]).unwrap_or(lo),
            "DOMAIN_MAX" => hi = nums(&w[1..]).unwrap_or(hi),
            _ => {
                if let Some(c) = nums(&w) {
                    v.push([c[0], c[1], c[2], 1.0]);
                }
            }
        }
    }
    ensure!((2..=65).contains(&n), "LUT size {n} is not supported (2 to 65)");
    ensure!(v.len() == (n * n * n) as usize, "the LUT file is incomplete: {} of {} entries", v.len(), n * n * n);
    ensure!(lo == [0.0; 3] && hi == [1.0; 3], "LUTs with a custom input domain are not supported");
    Ok((n, v))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registry_is_consistent() {
        let mut ids = std::collections::HashSet::new();
        for k in [Kind::Effect, Kind::Transition, Kind::Overlay] {
            for d in list(k) {
                assert!(ids.insert((format!("{k:?}"), d.id.clone())), "duplicate {}", d.id);
                assert!(["light", "medium", "heavy"].contains(&d.cost.as_str()), "{}", d.id);
                assert!(!d.body.trim().is_empty() && !d.tags.is_empty() || k == Kind::Transition, "{}", d.id);
                let mut p: Params = d.params.iter().map(|x| (x.id.clone(), x.default.clone())).collect();
                let before = p.clone();
                check_params(&d.params, &mut p).unwrap();
                assert_eq!(before, p, "{} has an out-of-range default", d.id);
                for pr in &d.presets {
                    check_params(&d.params, &mut pr.params.clone()).unwrap_or_else(|e| panic!("{}: {e}", d.id));
                }
                if let Some(t) = &d.tap_param {
                    assert!(d.params.iter().any(|x| &x.id == t), "{}", d.id);
                }
                if let Some(b) = &d.blend {
                    assert!(BLEND_MODES.contains(&b.as_str()), "{}", d.id);
                }
            }
        }
    }
    #[test]
    fn every_shader_validates() {
        let mut bad = vec![];
        for d in effects().iter().chain(transitions()).chain(overlays()) {
            let src = wgsl(d);
            match wgpu::naga::front::wgsl::parse_str(&src) {
                Err(e) => bad.push(format!("{}: {}", d.id, e.emit_to_string(&src))),
                Ok(m) => {
                    let mut v = wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(), wgpu::naga::valid::Capabilities::empty());
                    if let Err(e) = v.validate(&m) {
                        bad.push(format!("{}: {}", d.id, e.emit_to_string(&src)));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{} bad shaders\n{}", bad.len(), bad.join("\n"));
    }
    #[test]
    fn params_are_checked() {
        let d = effect("glow").unwrap();
        let mut p: Params = [("amount".to_string(), Param::Num(999.0))].into();
        check_params(&d.params, &mut p).unwrap();
        assert_eq!(p["amount"], Param::Num(4.0));
        assert!(check_params(&d.params, &mut [("nope".to_string(), Param::Num(1.0))].into()).is_err());
        assert!(check_params(&d.params, &mut [("color".to_string(), Param::Str("blue".into()))].into()).is_err());
    }
}
