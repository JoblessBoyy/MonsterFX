//! What Monster AI may do. Each call is checked against its schema, turned into ordinary editor
//! commands and applied to a draft copy; nothing reaches the project until the user accepts.
use super::http::{Call, Tool};
use crate::App;
use anyhow::{anyhow, bail, ensure, Result};
use mfx_core::beat::{self, BeatEdit};
use mfx_core::commands::{apply_all, describe, media_clip, Command, Edge, Place};
use mfx_core::ease::Ease;
use mfx_core::fx::{self, Kind};
use mfx_core::lyrics;
use mfx_core::model::*;
use mfx_core::presets;
use mfx_core::render::{encode_jpeg, Opts};
use mfx_core::time::{from_secs, secs, Ticks};
use serde_json::{json, Map, Value};
use std::sync::Arc;

/// Compact schema notation: `name! type|constraints description`. `!` marks required fields.
fn schema(fields: &[&str]) -> Value {
    let mut props = Map::new();
    let mut req = vec![];
    for f in fields {
        let (head, desc) = f.split_once(" - ").unwrap();
        let (name, ty) = head.split_once(' ').unwrap();
        let (ty, extra) = ty.split_once('|').unwrap_or((ty, ""));
        let key = name.trim_end_matches('!');
        if name.ends_with('!') {
            req.push(key.to_string());
        }
        let mut s = match ty {
            "strings" => json!({"type": "array", "items": {"type": "string"}}),
            // Not every provider accepts a union type, so mixed values travel as text.
            "any" => json!({"type": "string"}),
            t => json!({"type": t}),
        };
        s["description"] = desc.into();
        if let Some((a, b)) = extra.split_once("..") {
            s["minimum"] = json!(a.parse::<f64>().unwrap());
            s["maximum"] = json!(b.parse::<f64>().unwrap());
        } else if !extra.is_empty() {
            let e: Vec<&str> = extra.split(',').collect();
            if ty == "strings" { s["items"]["enum"] = json!(e) } else { s["enum"] = json!(e) }
        }
        props.insert(key.into(), s);
    }
    json!({"type": "object", "properties": props, "required": req, "additionalProperties": false})
}

const PATTERNS: &str = "every_beat,every_2,every_4,strong,drops,custom,random,cinematic,aggressive,music_video";
/// (tool, does it change the project)
pub fn all() -> Vec<(Tool, bool)> {
    let beat = format!("pattern string|{PATTERNS} - How often to cut");
    let styles = format!("style string|{} - {}", lyrics::STYLES.iter().map(|s| s.id).collect::<Vec<_>>().join(","), lyrics::STYLES.iter().map(|s| format!("{}: {}", s.id, s.description)).collect::<Vec<_>>().join(" "));
    let t = |name: &str, edits: bool, description: &str, f: &[&str]| (Tool { name: name.into(), description: description.into(), schema: schema(f) }, edits);
    vec![
        t("inspect_project", false, "Project settings, media list and overall state.", &[]),
        t("inspect_timeline", false, "Tracks and clips with ids, times in seconds, effects and transitions.", &["from number|0..100000 - Start of the range in seconds", "to number|0..100000 - End of the range in seconds"]),
        t("inspect_selected_clip", false, "Full details of the clip the user has selected.", &[]),
        t("inspect_clip", false, "Full details of one clip.", &["clip_id! string - Clip id"]),
        t("search_effects", false, "Search effects, transitions, overlays, looks and text presets by name, tag or category.", &["query! string - Words such as glitch, warm, shake; empty lists all", "kind string|effect,transition,overlay,look,text_preset - Limit to one kind"]),
        t("get_effect_parameters", false, "Parameters, ranges, defaults and presets of an effect, transition or overlay.", &["id! string - Id from search_effects"]),
        t("analyze_audio", false, "Loudness, silences and sections of a media item that has sound.", &["media_id! string - Media id"]),
        t("generate_preview", false, "Render the draft at a time and look at the result.", &["time! number|0..100000 - Seconds"]),
        t("look_at_media", false, "See still frames from an imported video or picture, for example a reference whose style should be followed. Only works when the user allows sharing frames and the model can see.", &["media_id! string - Media id", "from number|0..100000 - Start inside the media, seconds", "to number|0..100000 - End inside the media, seconds", "frames integer|1..20 - How many stills, default 12"]),
        t("inspect_export_settings", false, "Current export settings, estimated size and encoders that work on this computer.", &[]),
        t("check_project", false, "Find problems: missing files, gaps, clipping, heavy effects, slow media.", &[]),
        t("detect_beats", true, "Find tempo, beats and drops in a music item and store them with the project.", &["media_id! string - Media id"]),
        t("create_beat_edit", true, "Cut clips to the beat of a music clip. Run detect_beats first.", &["music_clip_id! string - Timeline clip with the music", "media_ids strings - Media to cut between on a new track", "clip_ids strings - Existing timeline clips to cut in place instead", &beat, "interval integer|1..64 - Beats per cut when pattern is custom", "actions strings|zoom_punch,camera_shake,flash,glitch,transitions,text,overlay,color,speed_ramp - What to add on the beats", "intensity number|0..1 - Strength"]),
        t("add_effect", true, "Add an effect to a clip.", &["clip_id! string - Clip id", "effect! string - Effect id", "params object - Parameter values by id", "intensity number|0..1 - Strength"]),
        t("remove_effect", true, "Remove an effect from a clip.", &["clip_id! string - Clip id", "effect_id! string - Id of the effect on this clip"]),
        t("update_effect_parameter", true, "Change one effect parameter. Use param 'intensity' for strength.", &["clip_id! string - Clip id", "effect_id! string - Id of the effect on this clip", "param! string - Parameter id", "value! any - A number, or #rrggbb for colours"]),
        t("apply_look", true, "Apply a ready-made look (colour grade or effect stack) to a clip.", &["clip_id! string - Clip id", "look! string - Look id from search_effects"]),
        t("add_transition", true, "Put a transition at the start of a clip, blending from the clip before it.", &["clip_id! string - The incoming clip", "transition! string - Transition id", "duration number|0.05..10 - Seconds"]),
        t("split_clip", true, "Cut a clip in two.", &["clip_id! string - Clip id", "time! number|0..100000 - Timeline seconds"]),
        t("trim_clip", true, "Move the start or end of a clip.", &["clip_id! string - Clip id", "edge! string|start,end - Which end", "time! number|0..100000 - New timeline position in seconds", "ripple boolean - Close or open the gap after it"]),
        t("move_clip", true, "Move a clip in time or to another track.", &["clip_id! string - Clip id", "time! number|0..100000 - New start in seconds", "track_id string - Target track"]),
        t("delete_clip", true, "Delete a clip from the timeline. The media file is not touched.", &["clip_id! string - Clip id", "ripple boolean - Close the gap"]),
        t("add_media_clip", true, "Place an imported media item on the timeline.", &["media_id! string - Media id", "start! number|0..100000 - Timeline seconds", "source_in number|0..100000 - Start inside the media, seconds", "duration number|0.02..100000 - Length in seconds", "track_id string - Target track"]),
        t("update_clip_speed", true, "Change playback speed, or apply a named speed ramp.", &["clip_id! string - Clip id", "speed number|0.05..20 - 1 is normal", "ramp string - Speed ramp name"]),
        t("update_transform", true, "Position, scale, rotate, fade or blend a clip.", &["clip_id! string - Clip id", "x number|-5..5 - Offset from centre, 1 = frame width", "y number|-5..5 - Offset from centre, 1 = frame height", "scale number|0..50 - 1 is full size", "rotation number|-3600..3600 - Degrees", "opacity number|0..1 - Opacity", "blend string - Blend mode"]),
        t("add_text", true, "Add a title. Arabic and mixed text is supported.", &["text! string - The words", "start! number|0..100000 - Seconds", "duration! number|0.1..100000 - Seconds", "preset string - Text preset id from search_effects", "style object - Overrides: size, color, font_latin, font_arabic, weight, align, y ...", "y number|-0.5..0.5 - Vertical position, 0 is centre"]),
        t("update_text", true, "Change the words or style of a title.", &["clip_id! string - Clip id", "text string - New words", "preset string - Text preset id", "style object - Fields to change"]),
        t("build_lyric_edit", true, "Build a whole lyric video, or change the one in the project. Words appear at their own time and every line gets the same style. Leave out anything that should stay as it is; giving only a style restyles the whole video.", &["lyrics string - One line per phrase, an empty line between verses, / for a new row. Needed the first time", "word_times string - Comma-separated timeline seconds, one per word in order", "from number|0..100000 - Without word_times: when the words begin, seconds", "to number|0..100000 - Without word_times: when the words end, seconds", "snap_to_beats boolean - Pull words onto detected beats", &styles, "background string|stock,media,none - Drawn scenes, the user's media, or nothing behind the words", "media_ids strings - Pictures and videos for the background, one per verse in turn", "font_arabic string - Installed font", "font_latin string - Installed font", "color string - #rrggbb for the words", "size number|0.2..4 - 1 is the size of the style", "intensity number|0..1 - Strength of the hits on words"]),
        t("set_word_times", true, "Give each word of one title its own time.", &["clip_id! string - Title clip", "times! string - Comma-separated timeline seconds, one per word", "appear boolean - Words are hidden until their time, instead of lighting up"]),
        t("set_motion_blur", true, "Blur a clip along its own movement.", &["clip_id! string - Clip id", "amount! number|0..4 - Frames the shutter stays open; 0.5 looks like film, 0 is off"]),
        t("set_parent", true, "Make a clip follow the position, scale and rotation of another.", &["clip_id! string - The clip that follows", "parent_id string - The clip to follow; leave out to release it", "time number|0..100000 - Moment at which nothing moves, seconds"]),
        t("group_layers", true, "Put the layers that hold these clips into a named folder.", &["clip_ids! strings - Clip ids", "name! string - Folder name"]),
        t("nest_clips", true, "Turn clips into one compound clip.", &["clip_ids! strings - Clip ids", "name! string - Name"]),
        t("add_overlay", true, "Add an overlay such as smoke, dust or light leaks.", &["overlay! string - Overlay id", "start! number|0..100000 - Seconds", "duration! number|0.1..100000 - Seconds", "opacity number|0..1 - Opacity", "blend string - Blend mode", "params object - Parameter values"]),
        t("create_keyframe", true, "Animate a clip property or an effect parameter.", &["clip_id! string - Clip id", "effect_id string - For effect parameters", "property! string - x, y, scale_x, scale_y, rotation, opacity, volume, pan, crop_*, intensity or an effect parameter. Animations: text.in and text.out (progress 0 to 1 of a title's entrance and exit), in.progress and out.progress (transitions). Also text.size, text.letter_spacing, text.glow, text.stroke_width, text.lens, text.scatter, text.loop_amount and other title numbers, overlay.<parameter>, in.<parameter>, out.<parameter>", "time! number|0..100000 - Timeline seconds", "value! number - Value", "ease string|linear,hold,ease_in,ease_out,ease_in_out,back,bounce,elastic - Curve to the next keyframe"]),
        t("add_timeline_marker", true, "Add a marker.", &["time! number|0..100000 - Seconds", "label string - Name"]),
        t("update_color_grade", true, "Basic colour correction on a clip. Repeated calls adjust the same controls.", &["clip_id! string - Clip id", "exposure number|-4..4 - Stops", "contrast number|-1..1 - Contrast", "highlights number|-1..1 - Highlights", "shadows number|-1..1 - Shadows", "temperature number|-1..1 - Cool to warm", "tint number|-1..1 - Green to magenta", "saturation number|0..3 - 1 is unchanged", "vibrance number|-1..1 - Vibrance"]),
        t("update_clip_audio", true, "Volume, fades and ducking of a clip.", &["clip_id! string - Clip id", "volume number|-60..24 - dB", "fade_in number|0..60 - Seconds", "fade_out number|0..60 - Seconds", "muted boolean - Mute", "duck number|-40..0 - Lower by this many dB under other sound"]),
    ]
}

pub fn for_mode(mode: &str) -> Vec<Tool> {
    all()
        .into_iter()
        .filter(|(t, edits)| {
            let n = t.name.as_str();
            let look = !*edits;
            match mode {
                "ask" => look,
                "analyze" => look || n == "detect_beats" || n == "add_timeline_marker",
                "beat" => look || ["detect_beats", "create_beat_edit", "add_media_clip", "update_clip_speed", "add_effect", "remove_effect", "update_effect_parameter", "add_transition", "add_timeline_marker", "split_clip", "trim_clip", "move_clip", "delete_clip"].contains(&n),
                "typography" => look || ["build_lyric_edit", "set_word_times", "set_motion_blur", "set_parent", "group_layers", "nest_clips", "add_overlay", "add_transition", "add_text", "update_text", "update_transform", "create_keyframe", "add_effect", "remove_effect", "update_effect_parameter", "move_clip", "trim_clip", "delete_clip", "detect_beats"].contains(&n),
                "effects" => look || ["set_motion_blur", "set_parent", "group_layers", "nest_clips", "add_effect", "remove_effect", "update_effect_parameter", "apply_look", "add_transition", "add_overlay", "create_keyframe", "update_color_grade", "update_transform"].contains(&n),
                _ => true,
            }
        })
        .map(|x| x.0)
        .collect()
}

/// Check arguments against a schema. Returns a message the model can act on.
pub fn check(s: &Value, v: &Value) -> Result<()> {
    let Some(o) = v.as_object() else { bail!("arguments must be a JSON object") };
    let props = s["properties"].as_object().unwrap();
    for r in s["required"].as_array().into_iter().flatten().filter_map(|r| r.as_str()) {
        ensure!(o.get(r).is_some_and(|v| !v.is_null()), "'{r}' is required");
    }
    for (k, v) in o {
        let p = props.get(k).ok_or_else(|| anyhow!("unknown argument '{k}'; use {}", props.keys().cloned().collect::<Vec<_>>().join(", ")))?;
        if v.is_null() {
            continue;
        }
        let ok = match p["type"].as_str().unwrap_or("any") {
            "string" => v.is_string() || k == "value" && v.is_number(),
            "number" => v.is_number(),
            "integer" => v.as_f64().is_some_and(|f| f.fract() == 0.0),
            "boolean" => v.is_boolean(),
            "object" => v.is_object(),
            "array" => v.as_array().is_some_and(|a| a.iter().all(|x| x.is_string() && p["items"]["enum"].as_array().is_none_or(|e| e.contains(x)))),
            _ => false,
        };
        ensure!(ok, "'{k}' has the wrong type or value; expected {}", p);
        if let Some(e) = p["enum"].as_array() {
            ensure!(e.contains(v), "'{k}' must be one of {}", Value::from(e.clone()));
        }
        if let (Some(n), Some(lo), Some(hi)) = (v.as_f64(), p["minimum"].as_f64(), p["maximum"].as_f64()) {
            ensure!((lo..=hi).contains(&n), "'{k}' must be between {lo} and {hi}");
        }
    }
    Ok(())
}

pub struct Session {
    pub app: Arc<App>,
    pub project: Arc<Project>,
    pub scope: Option<String>,
    pub selection: Vec<String>,
    pub playhead: Ticks,
    pub commands: Vec<Command>,
    pub changes: Vec<String>,
    /// Tools offered in this mode; anything else is refused.
    pub tools: Vec<Tool>,
    /// The user allows sending rendered frames and the model can see them.
    pub images: bool,
    pub share_names: bool,
}
pub struct Out {
    pub value: Value,
    pub image: Option<Arc<Vec<u8>>>,
}

/// Comma-separated seconds, in order.
fn times(s: &str) -> Result<Vec<Ticks>> {
    let v: Vec<Ticks> = s.split([',', ' ', '\n']).filter(|x| !x.is_empty()).map(|x| x.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0).map(from_secs).ok_or_else(|| anyhow!("'{x}' is not a time in seconds"))).collect::<Result<_>>()?;
    ensure!(v.windows(2).all(|w| w[0] <= w[1]), "times must go forward");
    Ok(v)
}
fn r2(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}
fn num(a: &Value, k: &str) -> Option<f64> {
    a[k].as_f64()
}
fn st<'a>(a: &'a Value, k: &str) -> Option<&'a str> {
    a[k].as_str().filter(|s| !s.is_empty())
}

impl Session {
    pub fn run(&mut self, c: &Call) -> Result<Out> {
        let t = self.tools.iter().find(|t| t.name == c.name).ok_or_else(|| anyhow!("there is no tool '{}' in this mode", c.name))?.clone();
        check(&t.schema, &c.args)?;
        self.exec(&c.name, &c.args)
    }
    fn tracks(&self) -> &[Track] {
        self.scope.as_deref().and_then(|s| self.project.sequence(s)).map_or(&self.project.tracks, |s| &s.tracks)
    }
    fn clip(&self, a: &Value) -> Result<Clip> {
        let id = a["clip_id"].as_str().unwrap_or("");
        self.tracks().iter().flat_map(|t| &t.clips).find(|c| c.id == id).cloned().ok_or_else(|| anyhow!("clip '{id}' does not exist; use inspect_timeline to get ids"))
    }
    /// Apply to the draft and remember for the proposal.
    fn edit(&mut self, cmds: Vec<Command>) -> Result<Vec<String>> {
        let notes: Vec<String> = cmds.iter().map(|c| describe(c, &self.view())).collect();
        let (p, made) = apply_all(&self.project, self.scope.as_deref(), cmds.clone())?;
        self.project = Arc::new(p);
        self.commands.extend(cmds);
        self.changes.extend(notes);
        Ok(made)
    }
    /// The project as seen from the open sequence, for descriptions and beat planning.
    fn view(&self) -> Project {
        let mut p = (*self.project).clone();
        p.tracks = self.tracks().to_vec();
        p
    }
    fn clip_json(&self, c: &Clip, full: bool) -> Value {
        let mut v = json!({"id": c.id, "start": r2(secs(c.start)), "end": r2(secs(c.end())), "type": match &c.content { Content::Media { .. } => "media", Content::Text { .. } => "text", Content::Overlay { .. } => "overlay", Content::Solid { .. } => "solid", Content::Adjustment => "adjustment", Content::Sequence { .. } => "compound", Content::Placeholder { .. } => "placeholder" }});
        if self.share_names {
            v["name"] = c.name.clone().into();
        }
        match &c.content {
            Content::Media { media_id } => v["media_id"] = media_id.clone().into(),
            Content::Text { text } => v["text"] = text.text.clone().into(),
            Content::Overlay { overlay_id, .. } => v["overlay"] = overlay_id.clone().into(),
            _ => {}
        }
        if c.speed != 1.0 {
            v["speed"] = c.speed.into();
        }
        if !c.speed_ramp.is_empty() {
            v["speed_ramp"] = true.into();
        }
        if !c.effects.is_empty() {
            v["effects"] = c.effects.iter().map(|e| if full { serde_json::to_value(e).unwrap() } else { json!({"id": e.id, "effect": e.effect}) }).collect();
        }
        if let Some(t) = &c.transition_in {
            v["transition_in"] = json!({"id": t.kind, "seconds": r2(secs(t.duration))});
        }
        if full {
            v["transform"] = json!(c.transform);
            v["blend"] = c.blend.clone().into();
            v["audio"] = json!({"volume_db": c.audio.volume, "muted": c.audio.muted, "fade_in": r2(secs(c.audio.fade_in)), "fade_out": r2(secs(c.audio.fade_out)), "duck": c.audio.duck, "processors": c.audio.chain.iter().map(|a| &a.kind).collect::<Vec<_>>()});
            v["keyframes"] = c.keyframes.iter().map(|(k, v)| (k.clone(), v.iter().map(|k| json!({"time": r2(secs(c.start + k.t)), "value": k.v})).collect())).collect::<Map<_, _>>().into();
            if let Content::Text { text } = &c.content {
                v["style"] = json!(text);
            }
        }
        v
    }

    fn exec(&mut self, name: &str, a: &Value) -> Result<Out> {
        let ok = |value: Value| Ok(Out { value, image: None });
        let id = || a["clip_id"].as_str().unwrap_or("").to_string();
        match name {
            "inspect_project" => {
                let p = self.project.clone();
                let media: Vec<Value> = p.media.iter().map(|m| {
                    let mut v = json!({"id": m.id, "kind": m.kind, "seconds": r2(secs(m.duration)), "width": m.width, "height": m.height, "has_audio": m.has_audio});
                    if self.share_names { v["name"] = m.name.clone().into(); }
                    if let Some(b) = p.beats.get(&m.id) { v["bpm"] = b.bpm.into(); }
                    v
                }).collect();
                ok(json!({"name": if self.share_names { p.name.as_str() } else { "(hidden)" }, "width": p.settings.width, "height": p.settings.height, "fps": r2(p.settings.fps.as_f64()), "seconds": r2(secs(p.duration())), "playhead": r2(secs(self.playhead)), "tracks": self.tracks().len(), "clips": self.tracks().iter().map(|t| t.clips.len()).sum::<usize>(), "markers": p.markers.len(), "selected_clip_ids": self.selection, "media": media, "lyric_video": p.lyrics.as_ref().map(|l| json!({"style": l.style, "lines": l.lines.iter().map(|x| json!({"text": x.text, "words": x.words.iter().map(|t| r2(secs(*t))).collect::<Vec<_>>()})).collect::<Vec<_>>(), "background": l.background, "size": l.size, "intensity": l.intensity}))}))
            }
            "inspect_timeline" => {
                let (lo, hi) = (from_secs(num(a, "from").unwrap_or(0.0)), num(a, "to").map_or(Ticks::MAX, from_secs));
                let mut left = 300;
                let mut cut = false;
                let tracks: Vec<Value> = self.tracks().iter().map(|t| {
                    let clips: Vec<Value> = t.clips.iter().filter(|c| c.end() > lo && c.start < hi).filter(|_| { left -= 1; cut |= left < 0; left >= 0 }).map(|c| self.clip_json(c, false)).collect();
                    json!({"id": t.id, "kind": t.kind, "name": t.name, "locked": t.locked, "hidden": t.hidden, "muted": t.muted, "clips": clips})
                }).collect();
                let markers: Vec<Value> = self.project.markers.iter().filter(|m| m.t >= lo && m.t < hi && m.kind != "beat" && m.kind != "downbeat").take(100).map(|m| json!({"time": r2(secs(m.t)), "kind": m.kind, "label": m.label})).collect();
                ok(json!({"order": "first track is the top layer", "tracks": tracks, "markers": markers, "truncated": cut}))
            }
            "inspect_selected_clip" => {
                let v: Vec<Value> = self.tracks().iter().flat_map(|t| &t.clips).filter(|c| self.selection.contains(&c.id)).take(5).map(|c| self.clip_json(c, true)).collect();
                ensure!(!v.is_empty(), "no clip is selected");
                ok(v.into())
            }
            "inspect_clip" => {
                let c = self.clip(a)?;
                ok(self.clip_json(&c, true))
            }
            "search_effects" => {
                let q = a["query"].as_str().unwrap_or("").to_lowercase();
                let words: Vec<&str> = q.split_whitespace().collect();
                let kind = st(a, "kind");
                let mut hits: Vec<(usize, Value)> = vec![];
                let mut add = |k: &str, id: &str, name: &str, cat: &str, tags: &str, cost: &str| {
                    if kind.is_some_and(|x| x != k) { return }
                    let hay = format!("{id} {name} {cat} {tags}").to_lowercase();
                    let n = words.iter().filter(|w| hay.contains(**w)).count();
                    if words.is_empty() || n > 0 {
                        hits.push((n, json!({"id": id, "kind": k, "name": name, "category": cat, "cost": cost})));
                    }
                };
                for (k, l) in [("effect", Kind::Effect), ("transition", Kind::Transition), ("overlay", Kind::Overlay)] {
                    fx::list(l).iter().for_each(|d| add(k, &d.id, &d.name, &d.category, &d.tags.join(" "), &d.cost));
                }
                presets::stacks().iter().for_each(|s| add("look", &s.id, &s.name, &s.kind, "", ""));
                presets::text_presets().iter().for_each(|s| add("text_preset", &s.id, &s.name, "", "", ""));
                hits.sort_by(|a, b| b.0.cmp(&a.0));
                let n = hits.len();
                ok(json!({"found": n, "items": hits.into_iter().take(40).map(|h| h.1).collect::<Vec<_>>()}))
            }
            "get_effect_parameters" => {
                let id = a["id"].as_str().unwrap_or("");
                let d = fx::effect(id).or(fx::transition(id)).or(fx::overlay(id)).ok_or_else(|| anyhow!("'{id}' does not exist; use search_effects"))?;
                ok(json!({"id": d.id, "name": d.name, "cost": d.cost, "parameters": d.params, "presets": d.presets, "default_blend": d.blend}))
            }
            "analyze_audio" => {
                let m = self.project.media(a["media_id"].as_str().unwrap_or("")).cloned().ok_or_else(|| anyhow!("that media does not exist"))?;
                let pcm = self.app.pcm.load(&m)?;
                ok(crate::analysis::audio(pcm.samples()))
            }
            "detect_beats" => {
                let m = self.project.media(a["media_id"].as_str().unwrap_or("")).cloned().ok_or_else(|| anyhow!("that media does not exist"))?;
                let pcm = self.app.pcm.load(&m)?;
                let an = beat::analyze(pcm.samples())?;
                let v = json!({"bpm": an.bpm, "confidence": an.confidence, "warning": (an.confidence < 0.4).then_some("Low confidence: tell the user to check the tempo in Audio Studio."), "alternatives": an.alternatives, "beats": an.beats.len(), "first_beat": an.beats.first().map(|b| r2(secs(b.t))), "drops": an.drops.iter().map(|d| r2(secs(*d))).collect::<Vec<_>>(), "sections": an.sections.iter().map(|s| json!({"start": r2(secs(s.start)), "end": r2(secs(s.end)), "energy": s.energy, "label": s.label})).collect::<Vec<_>>()});
                self.edit(vec![Command::SetBeats { media_id: m.id, analysis: Some(an) }])?;
                ok(v)
            }
            "create_beat_edit" => {
                let list = |k: &str| -> Vec<String> { serde_json::from_value(a[k].clone()).unwrap_or_default() };
                let d = BeatEdit::default();
                let o = BeatEdit { music_clip: a["music_clip_id"].as_str().unwrap_or("").into(), media_ids: list("media_ids"), clip_ids: list("clip_ids"), pattern: st(a, "pattern").unwrap_or("every_2").into(), interval: a["interval"].as_u64().unwrap_or(4) as u32, actions: if a["actions"].is_array() { list("actions") } else { d.actions.clone() }, intensity: num(a, "intensity").unwrap_or(0.6), markers: false, ..d };
                let plan = beat::plan(&self.view(), &o)?;
                let n = plan.commands.len();
                let (p, _) = apply_all(&self.project, self.scope.as_deref(), plan.commands.clone())?;
                self.project = Arc::new(p);
                self.commands.extend(plan.commands);
                self.changes.push(format!("Beat edit ({}): {}", o.pattern.replace('_', " "), plan.notes.join("; ")));
                ok(json!({"edits": n, "notes": plan.notes}))
            }
            "generate_preview" => {
                let fps = self.project.settings.fps;
                let t = fps.snap(from_secs(num(a, "time").unwrap_or(0.0)));
                let s = &self.project.settings;
                let h = 360u32;
                let w = (h * s.width / s.height.max(1)).clamp(2, 1280) & !1;
                let img = self.app.thumb_gpu(|g| g.frame(&self.project, t, Opts { w, h, scope: self.scope.as_deref(), ..Default::default() }))?;
                let mut stats = crate::analysis::picture(&img);
                stats["time"] = r2(secs(t)).into();
                let image = if self.images { Some(Arc::new(encode_jpeg(&img, 80)?)) } else { None };
                if image.is_none() {
                    stats["note"] = "The picture itself is not sent to you: the user has not allowed sharing frames, or this model cannot see. Only measurements are given.".into();
                }
                Ok(Out { value: stats, image })
            }
            "look_at_media" => {
                let m = self.project.media(a["media_id"].as_str().unwrap_or("")).cloned().ok_or_else(|| anyhow!("that media does not exist"))?;
                ensure!(m.kind != MediaKind::Audio, "this file has no picture");
                ensure!(self.images, "you cannot see this file: the user has not allowed sharing frames (Settings, AI privacy), or this model cannot see pictures");
                let n = if m.duration > 0 { a["frames"].as_f64().unwrap_or(12.0) as usize } else { 1 };
                let lo = from_secs(num(a, "from").unwrap_or(0.0));
                let hi = num(a, "to").map_or(m.duration, from_secs).min(m.duration);
                ensure!(m.duration == 0 || lo < hi, "the range is outside the file, which lasts {:.2} seconds", secs(m.duration));
                let times: Vec<Ticks> = (0..n as i64).map(|i| lo + (hi - lo) * (2 * i + 1) / (2 * n as i64)).collect();
                // Only these small stills leave the computer, never the file.
                let (w, h) = if m.width >= m.height { (320u32, (320 * m.height / m.width.max(1)).max(2) & !1) } else { ((320 * m.width / m.height.max(1)).max(2) & !1, 320) };
                let mut p = Project::new("look", Settings { width: m.width.max(2) & !1, height: m.height.max(2) & !1, ..Default::default() });
                let clip = media_clip(&m, 0);
                p.media.push(m.clone());
                p.tracks.iter_mut().find(|t| t.kind == TrackKind::Video).ok_or_else(|| anyhow!("no track"))?.clips.push(clip);
                let cols = (1..=n).find(|c| c * c * w as usize >= n * h as usize).unwrap_or(n).clamp(1, n).max(if n > 3 { 2 } else { 1 });
                let (sw, sh) = (cols * w as usize, n.div_ceil(cols) * h as usize);
                let mut rgba = vec![0u8; sw * sh * 4];
                self.app.thumb_gpu(|g| {
                    for (i, t) in times.iter().enumerate() {
                        let f = g.frame(&p, *t, Opts { w, h, ..Default::default() })?;
                        for y in 0..h as usize {
                            let to = ((i / cols * h as usize + y) * sw + i % cols * w as usize) * 4;
                            rgba[to..to + w as usize * 4].copy_from_slice(&f.rgba[y * w as usize * 4..(y + 1) * w as usize * 4]);
                        }
                    }
                    Ok(())
                })?;
                let img = mfx_core::render::Image { w: sw as u32, h: sh as u32, rgba };
                Ok(Out { value: json!({"stills": n, "columns": cols, "order": "left to right, then down", "times": times.iter().map(|t| r2(secs(*t))).collect::<Vec<_>>(), "seconds": r2(secs(m.duration))}), image: Some(Arc::new(encode_jpeg(&img, 80)?)) })
            }
            "build_lyric_edit" => {
                ensure!(self.scope.is_none(), "lyric videos are built on the main timeline; ask the user to leave the compound clip");
                let had = self.project.lyrics.is_some();
                let mut o = self.project.lyrics.as_deref().cloned().unwrap_or_default();
                if let Some(t) = st(a, "lyrics") {
                    o.lines = lyrics::parse(t);
                } else {
                    ensure!(had, "there is no lyric video yet, so give the lyrics");
                }
                if let Some(t) = st(a, "word_times") {
                    let t = times(t)?;
                    let end = num(a, "to").map_or(t.last().copied().unwrap_or(0) + from_secs(2.0), from_secs);
                    lyrics::with_times(&mut o.lines, &t, end)?;
                } else if st(a, "lyrics").is_some() || num(a, "from").is_some() || num(a, "to").is_some() || a["snap_to_beats"] == true {
                    let v = self.view();
                    let n: usize = o.lines.iter().map(lyrics::word_count).sum();
                    let from = num(a, "from").map_or(o.lines.first().map_or(0, |l| l.start), from_secs);
                    let to = num(a, "to").map_or_else(|| if had && st(a, "lyrics").is_none() { o.lines.last().map_or(0, |l| l.end) } else if v.duration() > from { v.duration() } else { from + from_secs(n as f64 * 0.5) }, from_secs);
                    let b = if a["snap_to_beats"] == true { lyrics::beats(&v) } else { vec![] };
                    ensure!(a["snap_to_beats"] != true || !b.is_empty(), "no beats are known; put the song on the timeline and run detect_beats first");
                    lyrics::spread(&mut o.lines, from, to, &b)?;
                }
                for (k, f) in [("style", &mut o.style), ("background", &mut o.background), ("font_arabic", &mut o.font_arabic), ("font_latin", &mut o.font_latin), ("color", &mut o.color)] {
                    if let Some(v) = st(a, k) { *f = v.into(); }
                }
                if let Some(v) = num(a, "size") { o.size = v; }
                if let Some(v) = num(a, "intensity") { o.intensity = v; }
                if a["media_ids"].is_array() {
                    o.media_ids = serde_json::from_value(a["media_ids"].clone())?;
                    if st(a, "background").is_none() && !o.media_ids.is_empty() { o.background = "media".into(); }
                }
                let plan = lyrics::plan(&self.project, &o)?;
                let (p, _) = apply_all(&self.project, None, plan.commands.clone())?;
                self.project = Arc::new(p);
                self.commands.extend(plan.commands);
                self.changes.push(format!("Lyric video: {}", plan.notes.join("; ")));
                let l = self.project.lyrics.as_ref().unwrap();
                ok(json!({"notes": plan.notes, "style": l.style, "lines": l.lines.iter().map(|x| json!({"text": x.text, "start": r2(secs(x.start)), "end": r2(secs(x.end))})).collect::<Vec<_>>()}))
            }
            "set_word_times" => {
                let c = self.clip(a)?;
                let Content::Text { text } = &c.content else { bail!("that clip is not a title") };
                let t = times(a["times"].as_str().unwrap_or(""))?;
                let n = text.text.split_whitespace().count();
                ensure!(t.len() == n, "the title has {n} words but {} times were given", t.len());
                ensure!(t.iter().all(|t| (c.start..c.end()).contains(t)), "every time must be inside the clip ({:.3} to {:.3})", secs(c.start), secs(c.end()));
                let mut p = json!({"word_times": t.iter().map(|t| t - c.start).collect::<Vec<_>>()});
                if let Some(v) = a["appear"].as_bool() { p["word_mode"] = if v { "appear" } else { "light" }.into(); }
                self.edit(vec![Command::PatchClip { id: c.id, patch: json!({"content": {"text": p}}) }])?;
                ok(json!({"ok": true}))
            }
            "set_motion_blur" => {
                self.clip(a)?;
                self.edit(vec![Command::PatchClip { id: id(), patch: json!({"motion_blur": a["amount"]}) }])?;
                ok(json!({"ok": true}))
            }
            "set_parent" => {
                let c = self.clip(a)?;
                self.edit(vec![Command::SetParent { clip_id: c.id.clone(), parent_id: st(a, "parent_id").map(Into::into), t: num(a, "time").map_or(c.start, from_secs) }])?;
                ok(json!({"ok": true}))
            }
            "group_layers" | "nest_clips" => {
                let ids: Vec<String> = serde_json::from_value(a["clip_ids"].clone())?;
                ensure!(!ids.is_empty(), "give at least one clip");
                for i in &ids { self.clip(&json!({"clip_id": i}))?; }
                let label = a["name"].as_str().unwrap_or("").to_string();
                if name == "nest_clips" {
                    let made = self.edit(vec![Command::Nest { ids, name: label, id: Some(new_id()) }])?;
                    return ok(json!({"clip_id": made.first()}));
                }
                let f = json!({"id": new_id(), "name": label});
                let cmds = self.tracks().iter().filter(|t| t.clips.iter().any(|c| ids.contains(&c.id))).map(|t| Command::UpdateTrack { id: t.id.clone(), patch: json!({"folder": f}) }).collect();
                self.edit(cmds)?;
                ok(json!({"ok": true}))
            }
            "inspect_export_settings" => {
                let e = &self.project.export;
                ok(json!({"settings": e, "problem": mfx_core::export::check(e).err().map(|e| e.to_string()), "estimated_mb": r2(mfx_core::export::estimate(e, self.project.duration()) as f64 / 1e6), "working_encoders": mfx_core::export::encoders()}))
            }
            "check_project" => ok(crate::analysis::project(&self.app, &self.project)),
            "add_effect" => {
                self.clip(a)?;
                let eid = new_id();
                let params: Params = serde_json::from_value(a.get("params").filter(|p| !p.is_null()).cloned().unwrap_or(json!({})))?;
                self.edit(vec![Command::AddEffect { clip_id: id(), effect: a["effect"].as_str().unwrap_or("").into(), params, intensity: num(a, "intensity"), keyframes: Default::default(), id: Some(eid.clone()) }])?;
                ok(json!({"effect_id": eid}))
            }
            "remove_effect" => {
                self.edit(vec![Command::RemoveEffect { clip_id: id(), effect_id: a["effect_id"].as_str().unwrap_or("").into() }])?;
                ok(json!({"ok": true}))
            }
            "update_effect_parameter" => {
                let k = a["param"].as_str().unwrap_or("");
                let e = a["effect_id"].as_str().unwrap_or("").to_string();
                let value = match &a["value"] {
                    Value::String(s) => s.trim().parse::<f64>().map_or_else(|_| Param::Str(s.clone()), Param::Num),
                    v => Param::Num(v.as_f64().unwrap_or(0.0)),
                };
                let c = if k == "intensity" {
                    Command::UpdateEffect { clip_id: id(), effect_id: e, enabled: None, intensity: Some(value.num().ok_or_else(|| anyhow!("intensity must be a number"))?), params: Default::default() }
                } else {
                    Command::UpdateEffect { clip_id: id(), effect_id: e, enabled: None, intensity: None, params: [(k.to_string(), value)].into() }
                };
                self.edit(vec![c])?;
                ok(json!({"ok": true}))
            }
            "apply_look" => {
                let c = self.clip(a)?;
                let l = presets::stacks().iter().find(|s| Some(s.id.as_str()) == a["look"].as_str()).ok_or_else(|| anyhow!("that look does not exist; use search_effects with kind look"))?;
                let mut fx = c.effects.clone();
                fx.extend(l.effects.iter().cloned().map(|mut e| { e.id = new_id(); e }));
                self.edit(vec![Command::SetEffects { clip_id: c.id, effects: fx }])?;
                ok(json!({"ok": true}))
            }
            "add_transition" => {
                let c = self.clip(a)?;
                self.edit(vec![Command::SetTransition { clip_id: c.id.clone(), edge: Edge::Start, transition: Some(Transition { kind: a["transition"].as_str().unwrap_or("").into(), duration: from_secs(num(a, "duration").unwrap_or(0.6)), params: Default::default() }) }, Command::AnimationKeys { clip_id: c.id.clone(), part: Some("in".into()), on: true }])?;
                let joined = self.tracks().iter().any(|t| t.clips.iter().any(|x| x.end() == c.start && t.clips.iter().any(|y| y.id == c.id)));
                ok(json!({"ok": true, "note": (!joined).then_some("No clip touches the start of this one, so the transition fades in from nothing.")}))
            }
            "split_clip" => {
                let c = self.clip(a)?;
                let t = self.project.settings.fps.snap(from_secs(num(a, "time").unwrap_or(0.0)));
                ensure!(t > c.start && t < c.end(), "the time is not inside the clip ({:.3} to {:.3})", secs(c.start), secs(c.end()));
                // Trim plus re-add gives the second half an id that stays the same when applied later.
                let (p, made) = apply_all(&self.project, self.scope.as_deref(), vec![Command::SplitClips { ids: vec![c.id.clone()], t }])?;
                let tail = p.sequences.iter().flat_map(|s| &s.tracks).chain(&p.tracks).flat_map(|t| &t.clips).find(|x| x.id == made[0]).cloned().ok_or_else(|| anyhow!("split failed"))?;
                let track = self.tracks().iter().find(|t| t.clips.iter().any(|x| x.id == c.id)).map(|t| t.id.clone());
                let cmds = vec![Command::TrimClip { id: c.id, edge: Edge::End, t, ripple: false }, Command::AddClip { track_id: track, clip: tail, mode: Place::Free }];
                let (p, _) = apply_all(&self.project, self.scope.as_deref(), cmds.clone())?;
                self.project = Arc::new(p);
                self.commands.extend(cmds);
                self.changes.push(format!("Split '{}' at {:.2}s", c.name, secs(t)));
                ok(json!({"first": id(), "second": made[0]}))
            }
            "trim_clip" => {
                self.clip(a)?;
                self.edit(vec![Command::TrimClip { id: id(), edge: if a["edge"] == "start" { Edge::Start } else { Edge::End }, t: self.project.settings.fps.snap(from_secs(num(a, "time").unwrap_or(0.0))), ripple: a["ripple"] == true }])?;
                let c = self.clip(a)?;
                ok(json!({"start": r2(secs(c.start)), "end": r2(secs(c.end()))}))
            }
            "move_clip" => {
                let c = self.clip(a)?;
                let track_id = st(a, "track_id").map(String::from).or_else(|| self.tracks().iter().find(|t| t.clips.iter().any(|x| x.id == c.id)).map(|t| t.id.clone())).unwrap_or_default();
                self.edit(vec![Command::MoveClips { moves: vec![mfx_core::commands::ClipMove { id: c.id, track_id, start: self.project.settings.fps.snap(from_secs(num(a, "time").unwrap_or(0.0))) }], mode: Place::Free }])?;
                ok(json!({"start": r2(secs(self.clip(a)?.start))}))
            }
            "delete_clip" => {
                self.clip(a)?;
                self.edit(vec![Command::DeleteClips { ids: vec![id()], ripple: a["ripple"] == true }])?;
                ok(json!({"ok": true}))
            }
            "add_media_clip" => {
                let m = self.project.media(a["media_id"].as_str().unwrap_or("")).cloned().ok_or_else(|| anyhow!("that media does not exist"))?;
                let fps = self.project.settings.fps;
                let mut c = media_clip(&m, fps.snap(from_secs(num(a, "start").unwrap_or(0.0))));
                c.source_in = from_secs(num(a, "source_in").unwrap_or(0.0));
                ensure!(m.duration == 0 || c.source_in < m.duration, "source_in is past the end of the media");
                let rest = if m.duration > 0 { m.duration - c.source_in } else { from_secs(3600.0) };
                c.duration = num(a, "duration").map_or(c.duration, |d| fps.snap(from_secs(d)).max(fps.frame_len())).min(rest);
                let cid = c.id.clone();
                self.edit(vec![Command::AddClip { track_id: st(a, "track_id").map(Into::into), clip: c, mode: Place::Free }])?;
                let c = self.clip(&json!({"clip_id": cid}))?;
                ok(json!({"clip_id": cid, "start": r2(secs(c.start)), "end": r2(secs(c.end()))}))
            }
            "update_clip_speed" => {
                self.clip(a)?;
                let c = match (st(a, "ramp"), num(a, "speed")) {
                    (Some(r), _) => {
                        let l = presets::speed_ramps();
                        let p = l.iter().find(|x| x.0.eq_ignore_ascii_case(r)).ok_or_else(|| anyhow!("ramp must be one of {}", l.iter().map(|x| x.0).collect::<Vec<_>>().join(", ")))?;
                        Command::SetSpeedRamp { id: id(), points: p.1.clone() }
                    }
                    (_, Some(speed)) => Command::SetSpeed { id: id(), speed, ripple: true },
                    _ => bail!("give speed or ramp"),
                };
                self.edit(vec![c])?;
                let c = self.clip(a)?;
                ok(json!({"start": r2(secs(c.start)), "end": r2(secs(c.end()))}))
            }
            "update_transform" => {
                self.clip(a)?;
                let mut t = json!({});
                for k in ["x", "y", "rotation", "opacity"] {
                    if let Some(v) = num(a, k) { t[k] = v.into(); }
                }
                if let Some(v) = num(a, "scale") {
                    t["scale_x"] = v.into();
                    t["scale_y"] = v.into();
                }
                let mut p = json!({"transform": t});
                if let Some(b) = st(a, "blend") { p["blend"] = b.into(); }
                self.edit(vec![Command::PatchClip { id: id(), patch: p }])?;
                ok(json!({"ok": true}))
            }
            "add_text" | "update_text" => {
                let old = if name == "update_text" { Some(self.clip(a)?) } else { None };
                let mut spec = match old.as_ref().map(|c| &c.content) {
                    Some(Content::Text { text }) => (**text).clone(),
                    Some(_) => bail!("that clip is not a title"),
                    None => TextSpec::default(),
                };
                let words = spec.text.clone();
                if let Some(id) = st(a, "preset") {
                    spec = presets::text_presets().iter().find(|t| t.id == id).ok_or_else(|| anyhow!("that text preset does not exist; use search_effects with kind text_preset"))?.text.clone();
                    spec.text = words;
                }
                if let Some(t) = st(a, "text") { spec.text = t.into(); }
                if let Some(s) = a["style"].as_object() {
                    let mut v = serde_json::to_value(&spec)?;
                    for (k, x) in s {
                        ensure!(v.get(k).is_some(), "there is no text style '{k}'; available: {}", v.as_object().unwrap().keys().cloned().collect::<Vec<_>>().join(", "));
                        mfx_core::commands::merge(&mut v[k.as_str()], x);
                    }
                    spec = serde_json::from_value(v).map_err(|e| anyhow!("invalid style: {e}"))?;
                    for f in [&spec.font_latin, &spec.font_arabic] {
                        ensure!(mfx_core::fonts::Fonts::global().find(f, 400).is_some(), "the font '{f}' is not installed");
                    }
                }
                match old {
                    Some(c) => {
                        self.edit(vec![Command::PatchClip { id: c.id, patch: json!({"content": {"type": "text", "text": spec}}) }])?;
                        ok(json!({"ok": true}))
                    }
                    None => {
                        let fps = self.project.settings.fps;
                        let label: String = spec.text.chars().take(24).collect();
                        let mut c = Clip::new(Content::Text { text: Box::new(spec) }, &label, fps.snap(from_secs(num(a, "start").unwrap_or(0.0))), fps.snap(from_secs(num(a, "duration").unwrap_or(4.0))).max(fps.frame_len()));
                        c.transform.y = num(a, "y").unwrap_or(0.0);
                        let cid = c.id.clone();
                        mfx_core::commands::key_animations(&mut c, None, true);
                        self.edit(vec![Command::AddClip { track_id: None, clip: c, mode: Place::Free }])?;
                        ok(json!({"clip_id": cid}))
                    }
                }
            }
            "add_overlay" => {
                let oid = a["overlay"].as_str().unwrap_or("");
                let d = fx::overlay(oid).ok_or_else(|| anyhow!("overlay '{oid}' does not exist; use search_effects with kind overlay"))?;
                let fps = self.project.settings.fps;
                let mut c = Clip::new(Content::Overlay { overlay_id: oid.into(), params: serde_json::from_value(a.get("params").filter(|p| !p.is_null()).cloned().unwrap_or(json!({})))? }, &d.name, fps.snap(from_secs(num(a, "start").unwrap_or(0.0))), fps.snap(from_secs(num(a, "duration").unwrap_or(4.0))).max(fps.frame_len()));
                c.blend = st(a, "blend").map(String::from).or(d.blend.clone()).unwrap_or("normal".into());
                c.transform.opacity = num(a, "opacity").unwrap_or(1.0);
                let cid = c.id.clone();
                self.edit(vec![Command::AddClip { track_id: None, clip: c, mode: Place::Free }])?;
                ok(json!({"clip_id": cid}))
            }
            "create_keyframe" => {
                let c = self.clip(a)?;
                let t = from_secs(num(a, "time").unwrap_or(0.0)) - c.start;
                ensure!((0..=c.duration).contains(&t), "the time is outside the clip ({:.3} to {:.3})", secs(c.start), secs(c.end()));
                let ease: Ease = st(a, "ease").map_or(Ok(Ease::default()), |e| serde_json::from_value(json!(e)))?;
                self.edit(vec![Command::SetKeyframe { clip_id: c.id, effect_id: st(a, "effect_id").map(Into::into), prop: a["property"].as_str().unwrap_or("").into(), t, v: num(a, "value").unwrap_or(0.0), ease }])?;
                ok(json!({"ok": true}))
            }
            "add_timeline_marker" => {
                self.edit(vec![Command::AddMarker { t: from_secs(num(a, "time").unwrap_or(0.0)), kind: "user".into(), label: st(a, "label").unwrap_or("").into(), color: String::new() }])?;
                ok(json!({"ok": true}))
            }
            "update_color_grade" => {
                let c = self.clip(a)?;
                let mut cmds = vec![];
                for k in ["exposure", "contrast", "highlights", "shadows", "temperature", "tint", "saturation", "vibrance"] {
                    let Some(v) = num(a, k) else { continue };
                    let d = fx::effect(k).ok_or_else(|| anyhow!("missing {k}"))?;
                    let params: Params = [(d.params[0].id.clone(), Param::Num(v.clamp(d.params[0].min, d.params[0].max)))].into();
                    cmds.push(match c.effects.iter().find(|e| e.effect == k) {
                        Some(e) => Command::UpdateEffect { clip_id: c.id.clone(), effect_id: e.id.clone(), enabled: Some(true), intensity: None, params },
                        None => Command::AddEffect { clip_id: c.id.clone(), effect: k.into(), params, intensity: None, keyframes: Default::default(), id: Some(new_id()) },
                    });
                }
                ensure!(!cmds.is_empty(), "give at least one value");
                self.edit(cmds)?;
                ok(json!({"ok": true}))
            }
            "update_clip_audio" => {
                self.clip(a)?;
                let mut p = json!({});
                for k in ["volume", "duck"] { if let Some(v) = num(a, k) { p[k] = v.into(); } }
                for k in ["fade_in", "fade_out"] { if let Some(v) = num(a, k) { p[k] = from_secs(v).into(); } }
                if a["muted"].is_boolean() { p["muted"] = a["muted"].clone(); }
                self.edit(vec![Command::PatchClip { id: id(), patch: json!({"audio": p}) }])?;
                ok(json!({"ok": true}))
            }
            _ => bail!("unknown tool"),
        }
    }
}
