//! GPU compositor. Preview, thumbnails and export all go through `Renderer::frame`, so what is
//! seen is what is exported; only the output size differs.
use crate::ease::{eval_keys, Ease, Key};
use crate::fx::{self, FxDef, Kind};
use crate::media::{fnv, FramePool};
use crate::model::*;
use crate::text;
use crate::time::{from_secs, secs, Fps, Ticks, TPS};
use anyhow::{anyhow, Context, Result};
use bytemuck::{Pod, Zeroable};
use std::collections::HashMap;
use std::sync::Arc;
use wgpu::util::DeviceExt;

const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const LDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uni {
    res: [f32; 2],
    time: f32,
    k: f32,
    p: [f32; fx::MAX_FLOATS],
    pass_ix: f32,
    frame: f32,
    progress: f32,
    aux_n: f32,
}

pub struct Tex {
    tex: wgpu::Texture,
    view: wgpu::TextureView,
    pub w: u32,
    pub h: u32,
    layers: u32,
    fmt: wgpu::TextureFormat,
}
type T = Arc<Tex>;

/// Everything needed to draw one frame besides the project.
#[derive(Clone, Copy, Default)]
pub struct Opts<'a> {
    pub w: u32,
    pub h: u32,
    /// Render inside this compound clip's sequence instead of the main timeline.
    pub scope: Option<&'a str>,
    /// Skip effects on this clip ("*" = every clip) for before/after comparison.
    pub bypass: Option<&'a str>,
}

pub struct Image {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}
/// A submitted frame whose pixels have not been copied back yet.
pub struct Pending {
    buf: wgpu::Buffer,
    w: u32,
    h: u32,
    stride: u32,
    idx: wgpu::SubmissionIndex,
}

pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pub adapter: wgpu::AdapterInfo,
    layout: wgpu::BindGroupLayout,
    pl: wgpu::PipelineLayout,
    sampler: wgpu::Sampler,
    pipes: HashMap<String, wgpu::RenderPipeline>,
    pool: Vec<(T, u64)>,
    uploads: HashMap<u64, (T, u64)>,
    layouts: HashMap<u64, Arc<text::Layout>>,
    clock: u64,
    enc: Option<wgpu::CommandEncoder>,
    dummy: T,
    dummy_arr: T,
    readbacks: Vec<wgpu::Buffer>,
    pub frames: Arc<FramePool>,
    /// Problems met while drawing the last frame (missing files, bad LUTs).
    pub issues: Vec<String>,
}

struct Ctx<'a> {
    p: &'a Project,
    w: u32,
    h: u32,
    fps: Fps,
    bypass: Option<&'a str>,
}

fn f16(v: f32) -> u16 {
    let b = v.to_bits();
    let (s, e, m) = ((b >> 16) as u16 & 0x8000, ((b >> 23) & 0xff) as i32 - 112, b & 0x7fffff);
    if e <= 0 { s } else if e >= 31 { s | 0x7bff } else { s | ((e as u16) << 10) | (m >> 13) as u16 }
}

impl Renderer {
    pub fn new(frames: Arc<FramePool>, prefer: &str) -> Result<Self> {
        let backends = match prefer {
            "vulkan" => wgpu::Backends::VULKAN,
            "dx12" => wgpu::Backends::DX12,
            _ => wgpu::Backends::PRIMARY,
        };
        // One at a time: graphics drivers are not reliable when several devices start at once.
        static START: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _turn = START.lock().unwrap_or_else(|e| e.into_inner());
        let inst = wgpu::Instance::new(&wgpu::InstanceDescriptor { backends, ..Default::default() });
        let ask = |fallback| {
            pollster::block_on(inst.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, force_fallback_adapter: fallback, compatible_surface: None }))
        };
        let ad = ask(false).or_else(|_| ask(true)).map_err(|e| anyhow!("no usable graphics device (DirectX 12 or Vulkan is required): {e}"))?;
        let lim = ad.limits();
        let limits = wgpu::Limits { max_texture_dimension_2d: lim.max_texture_dimension_2d.min(16384), max_buffer_size: lim.max_buffer_size, ..wgpu::Limits::downlevel_defaults() };
        let (device, queue) = pollster::block_on(ad.request_device(&wgpu::DeviceDescriptor { label: Some("mfx"), required_limits: limits, ..Default::default() })).context("the graphics device refused to start")?;
        let tex = |binding, dim| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: dim, multisampled: false },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
                tex(2, wgpu::TextureViewDimension::D2),
                tex(3, wgpu::TextureViewDimension::D2),
                tex(4, wgpu::TextureViewDimension::D2Array),
            ],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[&layout], push_constant_ranges: &[] });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let dummy = Arc::new(new_tex(&device, 1, 1, 1, HDR));
        let dummy_arr = Arc::new(new_arr(&device, 1, 1, 1));
        Ok(Renderer { adapter: ad.get_info(), device, queue, layout, pl, sampler, pipes: HashMap::new(), pool: vec![], uploads: HashMap::new(), layouts: HashMap::new(), clock: 0, enc: None, dummy, dummy_arr, readbacks: vec![], frames, issues: vec![] })
    }

    fn pipe(&mut self, key: &str, src: impl FnOnce() -> String, fmt: wgpu::TextureFormat) -> wgpu::RenderPipeline {
        if let Some(p) = self.pipes.get(key) {
            return p.clone();
        }
        let m = self.device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some(key), source: wgpu::ShaderSource::Wgsl(src().into()) });
        let p = self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(key),
            layout: Some(&self.pl),
            vertex: wgpu::VertexState { module: &m, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(fmt.into())] }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        self.pipes.insert(key.into(), p.clone());
        p
    }
    fn core(&mut self, name: &str) -> wgpu::RenderPipeline {
        let fmt = if name == "flatten" { LDR } else { HDR };
        self.pipe(&format!("core/{name}"), || core_src(name), fmt)
    }

    /// A render target nobody else is holding.
    fn target(&mut self, w: u32, h: u32, layers: u32, fmt: wgpu::TextureFormat) -> T {
        let clock = self.clock;
        if let Some((t, used)) = self.pool.iter_mut().find(|(t, _)| Arc::strong_count(t) == 1 && (t.w, t.h, t.layers, t.fmt) == (w, h, layers, fmt)) {
            *used = clock;
            return t.clone();
        }
        let t = Arc::new(if layers > 1 { new_arr(&self.device, w, h, layers) } else { new_tex(&self.device, w, h, 1, fmt) });
        self.pool.push((t.clone(), clock));
        t
    }

    #[allow(clippy::too_many_arguments)]
    fn draw(&mut self, pipe: &wgpu::RenderPipeline, out: &wgpu::TextureView, u: Uni, src: &Tex, org: &Tex, aux: &Tex) {
        let ub = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::bytes_of(&u), usage: wgpu::BufferUsages::UNIFORM });
        let bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&src.view) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&org.view) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&aux.view) },
            ],
        });
        let enc = self.enc.get_or_insert_with(|| self.device.create_command_encoder(&Default::default()));
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: out, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
            ..Default::default()
        });
        rp.set_pipeline(pipe);
        rp.set_bind_group(0, &bg, &[]);
        rp.draw(0..3, 0..1);
    }
    fn pass(&mut self, name: &str, w: u32, h: u32, p: &[f32], src: &T, org: &T) -> T {
        let pipe = self.core(name);
        let out = self.target(w, h, 1, HDR);
        let mut u = Uni { res: [w as f32, h as f32], time: 0.0, k: 1.0, p: [0.0; fx::MAX_FLOATS], pass_ix: 0.0, frame: 0.0, progress: 0.0, aux_n: 0.0 };
        u.p[..p.len()].copy_from_slice(p);
        let arr = self.dummy_arr.clone();
        self.draw(&pipe, &out.view, u, src, org, &arr);
        out
    }
    fn upload(&mut self, key: u64, w: u32, h: u32, data: &[u8]) -> T {
        if let Some(t) = self.uploads.get_mut(&key) {
            t.1 = self.clock;
            return t.0.clone();
        }
        let t = Arc::new(new_tex(&self.device, w, h, 1, LDR));
        write(&self.queue, &t.tex, 0, w, h, 4, data);
        self.uploads.insert(key, (t.clone(), self.clock));
        t
    }

    /// Draw the project at time `t`.
    pub fn frame(&mut self, p: &Project, t: Ticks, o: Opts) -> Result<Image> {
        let pend = self.submit(p, t, o)?;
        self.finish(pend)
    }
    /// Queue a frame; pair with `finish`. Export keeps a few in flight.
    pub fn submit(&mut self, p: &Project, t: Ticks, o: Opts) -> Result<Pending> {
        let (w, h) = (o.w.clamp(2, self.device.limits().max_texture_dimension_2d), o.h.clamp(2, self.device.limits().max_texture_dimension_2d));
        self.clock += 1;
        self.issues.clear();
        let cx = Ctx { p, w, h, fps: p.settings.fps, bypass: o.bypass };
        let tracks = match o.scope {
            Some(s) => &p.sequence(s).ok_or_else(|| anyhow!("sequence is missing"))?.tracks,
            None => &p.tracks,
        };
        self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        self.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let img = self.tracks(&cx, tracks, t, 0, true);
        let bg = fx::parse_color(&p.settings.background).unwrap_or([0.0; 3]);
        let pipe = self.core("flatten");
        let out = self.target(w, h, 1, LDR);
        let src = img.unwrap_or_else(|| self.dummy.clone());
        let mut u = Uni { res: [w as f32, h as f32], time: 0.0, k: 1.0, p: [0.0; fx::MAX_FLOATS], pass_ix: 0.0, frame: 0.0, progress: 0.0, aux_n: 0.0 };
        u.p[..3].copy_from_slice(&bg);
        let (d, arr) = (self.dummy.clone(), self.dummy_arr.clone());
        self.draw(&pipe, &out.view, u, &src, &d, &arr);
        let stride = (w * 4).div_ceil(256) * 256;
        let size = (stride * h) as u64;
        let buf = match self.readbacks.iter().position(|b| b.size() == size) {
            Some(i) => self.readbacks.swap_remove(i),
            None => self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false }),
        };
        let mut enc = self.enc.take().unwrap();
        enc.copy_texture_to_buffer(
            out.tex.as_image_copy(),
            wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None } },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        let idx = self.queue.submit([enc.finish()]);
        drop(out);
        for what in ["the graphics card ran out of memory; lower the preview quality or remove heavy effects", "a shader failed"] {
            if let Some(e) = pollster::block_on(self.device.pop_error_scope()) {
                self.pool.clear();
                self.uploads.clear();
                let _ = pollster::block_on(self.device.pop_error_scope());
                return Err(anyhow!("{what}: {e}"));
            }
        }
        let c = self.clock;
        self.pool.retain(|x| c - x.1 < 60);
        if self.uploads.len() > 24 {
            self.uploads.retain(|_, x| c - x.1 < 3);
        }
        buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        Ok(Pending { buf, w, h, stride, idx })
    }
    pub fn finish(&mut self, p: Pending) -> Result<Image> {
        self.device.poll(wgpu::PollType::Wait { submission_index: Some(p.idx), timeout: None }).map_err(|e| anyhow!("the graphics device stopped responding: {e}"))?;
        let mut rgba = Vec::with_capacity((p.w * p.h * 4) as usize);
        {
            let m = p.buf.slice(..).get_mapped_range();
            for row in m.chunks(p.stride as usize) {
                rgba.extend_from_slice(&row[..(p.w * 4) as usize]);
            }
        }
        p.buf.unmap();
        if self.readbacks.len() < 4 {
            self.readbacks.push(p.buf);
        }
        Ok(Image { w: p.w, h: p.h, rgba })
    }

    /// Composite tracks bottom to top. `taps` is false while fetching earlier frames, so temporal
    /// effects never recurse.
    fn tracks(&mut self, cx: &Ctx, tracks: &[Track], t: Ticks, depth: u32, taps: bool) -> Option<T> {
        let mut acc: Option<T> = None;
        if depth > 8 {
            return None;
        }
        // Solo on any picture track shows only the soloed ones, as it does for sound.
        let solo = tracks.iter().any(|t| t.solo && !t.kind.is_audio());
        for (ti, tr) in tracks.iter().enumerate().rev() {
            if tr.hidden || tr.kind.is_audio() || (solo && !tr.solo) {
                continue;
            }
            let Some(ci) = tr.clip_at(t) else { continue };
            let c = &tr.clips[ci];
            if let Content::Adjustment = c.content {
                let Some(base) = acc.clone() else { continue };
                let out = self.effects(cx, c, base.clone(), t, taps, &mut |s, tt| s.tracks(cx, &tracks[ti + 1..], tt, depth + 1, false));
                acc = Some(self.pass("adjust", cx.w, cx.h, &[c.prop("opacity", t) as f32], &out, &base));
                continue;
            }
            let layer = match self.transition(cx, tr, ci, t, depth, taps) {
                Some(l) => {
                    let b = blend_ix(&c.blend);
                    let back = acc.clone().unwrap_or_else(|| self.dummy.clone());
                    acc = Some(self.pass("composite", cx.w, cx.h, &[1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, b, 1.0, 0.0], &l, &back));
                    continue;
                }
                None => self.layer(cx, c, t, depth, taps),
            };
            let Some(layer) = layer else { continue };
            acc = Some(self.composite(cx, c, t, &layer, acc.clone(), blend_ix(&c.blend)));
        }
        acc
    }

    fn composite(&mut self, cx: &Ctx, c: &Clip, t: Ticks, layer: &T, back: Option<T>, blend: f32) -> T {
        let back = back.unwrap_or_else(|| self.dummy.clone());
        let op = c.prop("opacity", t).clamp(0.0, 1.0);
        if c.motion_blur > 0.0 {
            if let Some(l) = self.smear(cx, c, t, layer) {
                return self.pass("composite", cx.w, cx.h, &[1.0, 0.0, 0.0, 1.0, 0.0, 0.0, op as f32, blend, 1.0, 0.0], &l, &back);
            }
        }
        self.place_layer(cx, cx.p.placement(c, t), op, layer, &back, blend)
    }

    /// Average of a layer's positions while the shutter is open, or None when it holds still.
    fn smear(&mut self, cx: &Ctx, c: &Clip, t: Ticks, layer: &T) -> Option<T> {
        let open = c.motion_blur * cx.fps.frame_len() as f64;
        let at = |x: f64| cx.p.placement(c, (t + ((x - 0.5) * open) as Ticks).clamp(c.start, c.end() - 1));
        let (a, m, b) = (at(0.0), at(0.5), at(1.0));
        // Furthest that any corner travels, in pixels.
        let half = cx.w as f64 / cx.h as f64 / 2.0;
        let far = |f: &Affine, g: &Affine| [(-half, -0.5), (half, -0.5), (half, 0.5), (-half, 0.5)].iter().map(|(u, v)| { let d = |i: usize| (f[i] - g[i]) * u + (f[i + 2] - g[i + 2]) * v + f[i + 4] - g[i + 4]; d(0).hypot(d(1)) * cx.h as f64 }).fold(0.0, f64::max);
        let px = far(&a, &m) + far(&m, &b);
        if px < 0.75 {
            return None;
        }
        let n = ((px / 3.0).ceil() as usize).clamp(4, 24);
        let none = self.dummy.clone();
        let mut sum = none.clone();
        for i in 0..n {
            let one = self.place_layer(cx, at((i as f64 + 0.5) / n as f64), 1.0, layer, &none, 0.0);
            sum = self.pass("gather", cx.w, cx.h, &[1.0 / n as f32], &one, &sum);
        }
        Some(sum)
    }

    fn place_layer(&mut self, cx: &Ctx, f: Affine, opacity: f64, layer: &T, back: &T, blend: f32) -> T {
        let i = invert(&f);
        let (sx, sy) = (f[0].hypot(f[1]), f[2].hypot(f[3]));
        let m = [i[0], i[2], i[1], i[3], f[4], f[5], opacity, blend as f64];
        let mut p: Vec<f32> = m.iter().map(|v| *v as f32).collect();
        let small = sx.min(sy) * cx.w as f64 / layer.w as f64;
        p.push(if small < 0.3 { 4.0 } else if small < 0.7 { 2.0 } else { 1.0 });
        // Antialias the layer edge only when it is visible inside the frame.
        p.push(if f != IDENTITY { (1.0 / sx.min(sy)) as f32 } else { 0.0 });
        self.pass("composite", cx.w, cx.h, &p, layer, back)
    }

    fn transition(&mut self, cx: &Ctx, tr: &Track, ci: usize, t: Ticks, depth: u32, taps: bool) -> Option<T> {
        let c = &tr.clips[ci];
        let (tn, prog, a, b): (&Transition, f64, Option<&Clip>, Option<&Clip>) = match (&c.transition_in, &c.transition_out) {
            (Some(x), _) if t < c.start + x.duration => {
                let prev = ci.checked_sub(1).map(|i| &tr.clips[i]).filter(|p| p.end() == c.start);
                (x, (t - c.start) as f64 / x.duration as f64, prev, Some(c))
            }
            (_, Some(x)) if t >= c.end() - x.duration && !tr.clips.get(ci + 1).is_some_and(|n| n.start == c.end() && n.transition_in.is_some()) => (x, 1.0 - (c.end() - t) as f64 / x.duration as f64, Some(c), None),
            _ => return None,
        };
        let edge = if a.is_some_and(|a| a.id == c.id) { "out" } else { "in" };
        let prog = c.keyed(&format!("{edge}.progress"), t - c.start).unwrap_or(prog).clamp(0.0, 1.0);
        let def = fx::transition(&tn.kind)?;
        let full = |s: &mut Self, c: Option<&Clip>| match c {
            Some(c) => match s.layer(cx, c, t, depth, taps) {
                Some(l) => s.composite(cx, c, t, &l, None, 0.0),
                None => s.dummy.clone(),
            },
            None => s.dummy.clone(),
        };
        let (ta, tb) = (full(self, a), full(self, b));
        let u = Uni {
            res: [cx.w as f32, cx.h as f32],
            time: secs(t - c.start) as f32,
            k: 1.0,
            p: fx::pack(&def.params, &tn.params, |k| c.keyed(&format!("{edge}.{k}"), t - c.start)),
            pass_ix: 0.0,
            frame: cx.fps.ticks_to_frame(t).rem_euclid(1000) as f32,
            progress: prog as f32,
            aux_n: 0.0,
        };
        let pipe = self.pipe(&format!("t/{}", def.id), || fx::wgsl(def), HDR);
        let out = self.target(cx.w, cx.h, 1, HDR);
        let arr = self.dummy_arr.clone();
        self.draw(&pipe, &out.view, u, &ta, &tb, &arr);
        Some(out)
    }

    /// A clip's picture with its effects, before its transform.
    fn layer(&mut self, cx: &Ctx, c: &Clip, t: Ticks, depth: u32, taps: bool) -> Option<T> {
        let base = self.content(cx, c, t, depth)?;
        if c.effects.is_empty() || cx.bypass.is_some_and(|b| b == "*" || b == c.id) {
            return Some(base);
        }
        let start = c.start;
        Some(self.effects(cx, c, base, t, taps, &mut |s, tt| s.content(cx, c, tt.max(start), depth)))
    }

    fn effects(&mut self, cx: &Ctx, c: &Clip, base: T, t: Ticks, taps: bool, earlier: &mut dyn FnMut(&mut Self, Ticks) -> Option<T>) -> T {
        if cx.bypass.is_some_and(|b| b == "*" || b == c.id) {
            return base;
        }
        let mut cur = base;
        let mut t = t;
        // A held frame rate applies to the whole stack: the picture is taken from the held moment.
        for e in c.effects.iter().filter(|e| e.enabled && e.intensity > 0.0) {
            let Some(name) = fx::effect(&e.effect).and_then(|d| d.hold.as_deref()) else { continue };
            let fps = e.keyframes.get(name).filter(|v| !v.is_empty()).map(|v| eval_keys(v, t - c.start)).or(e.params.get(name).and_then(Param::num)).unwrap_or(12.0).clamp(1.0, 120.0);
            let held = c.start + cx.fps.snap(from_secs((secs(t - c.start) * fps + 1e-6).floor() / fps)).min(t - c.start);
            if held < t {
                cur = earlier(self, held).unwrap_or(cur);
                t = held;
            }
        }
        let local = t - c.start;
        for e in c.effects.iter().filter(|e| e.enabled) {
            let Some(def) = fx::effect(&e.effect) else {
                self.issues.push(format!("effect '{}' is not available in this version", e.effect));
                continue;
            };
            let key = |k: &str| e.keyframes.get(k).filter(|v| !v.is_empty()).map(|v| eval_keys(v, local));
            let k = key("intensity").unwrap_or(e.intensity).clamp(0.0, 1.0) as f32;
            if k <= 0.0 {
                continue;
            }
            let mut aux = None;
            if def.taps > 0 {
                let arr = self.target(cur.w, cur.h, def.taps, HDR);
                let name = def.tap_param.as_deref().unwrap_or("");
                let dt = key(name).or(e.params.get(name).and_then(Param::num)).or(def.params.iter().find(|p| p.id == name).and_then(|p| p.default.num())).unwrap_or(0.05);
                for i in 0..def.taps {
                    let src = if taps { earlier(self, t - from_secs(dt * (i + 1) as f64)) } else { None }.unwrap_or_else(|| cur.clone());
                    let view = arr.tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2), base_array_layer: i, array_layer_count: Some(1), ..Default::default() });
                    let pipe = self.core("copy");
                    let u = Uni { res: [cur.w as f32, cur.h as f32], time: 0.0, k: 1.0, p: [0.0; fx::MAX_FLOATS], pass_ix: 0.0, frame: 0.0, progress: 0.0, aux_n: 0.0 };
                    let (d, da) = (self.dummy.clone(), self.dummy_arr.clone());
                    self.draw(&pipe, &view, u, &src, &d, &da);
                }
                aux = Some(arr);
            } else if let (Some(kind), Some(path)) = (&def.asset, e.params.get("asset").and_then(Param::str).filter(|s| !s.is_empty())) {
                aux = self.asset(kind, path);
            }
            cur = self.effect(def, cur, aux, Uni {
                res: [0.0; 2],
                time: secs(local) as f32,
                k,
                p: fx::pack(&def.params, &e.params, key),
                pass_ix: 0.0,
                frame: cx.fps.ticks_to_frame(t).rem_euclid(1000) as f32,
                progress: (local as f64 / c.duration.max(1) as f64) as f32,
                aux_n: 0.0,
            });
        }
        cur
    }
    fn effect(&mut self, def: &FxDef, base: T, aux: Option<T>, mut u: Uni) -> T {
        let pipe = self.pipe(&format!("e/{}", def.id), || fx::wgsl(def), HDR);
        u.res = [base.w as f32, base.h as f32];
        u.aux_n = aux.as_ref().map_or(0.0, |a| a.layers as f32);
        let aux = aux.unwrap_or_else(|| self.dummy_arr.clone());
        let mut src = base.clone();
        for i in 0..def.passes {
            u.pass_ix = i as f32;
            let out = self.target(base.w, base.h, 1, HDR);
            self.draw(&pipe, &out.view, u, &src, &base, &aux);
            src = out;
        }
        src
    }

    /// LUTs and displacement maps, loaded once per file version.
    fn asset(&mut self, kind: &str, path: &str) -> Option<T> {
        let key = fnv(format!("asset|{kind}|{}", crate::media::file_key(path)).as_bytes());
        if let Some(t) = self.uploads.get_mut(&key) {
            t.1 = self.clock;
            return Some(t.0.clone());
        }
        let r = (|| -> Result<T> {
            if kind == "lut" {
                let (n, v) = fx::parse_cube(&std::fs::read_to_string(path).with_context(|| format!("cannot read LUT {path}"))?)?;
                let t = new_arr(&self.device, n, n, n);
                let half: Vec<u16> = v.iter().flatten().map(|x| f16(*x)).collect();
                for z in 0..n {
                    let s = (n * n * 4 * z) as usize;
                    write(&self.queue, &t.tex, z, n, n, 8, bytemuck::cast_slice(&half[s..s + (n * n * 4) as usize]));
                }
                Ok(Arc::new(t))
            } else {
                let m = crate::media::probe(path)?;
                let k = (2048.0 / m.width.max(m.height) as f64).min(1.0);
                let (w, h) = (((m.width as f64 * k) as u32).max(2), ((m.height as f64 * k) as u32).max(2));
                let f = self.frames.get(&m, 0, w, h, false)?;
                let t = new_arr(&self.device, w, h, 1);
                let half: Vec<u16> = f.data.iter().map(|x| f16(*x as f32 / 255.0)).collect();
                write(&self.queue, &t.tex, 0, w, h, 8, bytemuck::cast_slice(&half));
                Ok(Arc::new(t))
            }
        })();
        match r {
            Ok(t) => {
                self.uploads.insert(key, (t.clone(), self.clock));
                Some(t)
            }
            Err(e) => {
                self.issues.push(format!("{e:#}"));
                None
            }
        }
    }

    /// Raw picture of a clip fitted to the frame. Drawn at up to twice the frame size when the
    /// clip is scaled up, so zooms use the detail that is in the source.
    fn content(&mut self, cx: &Ctx, c: &Clip, t: Ticks, depth: u32) -> Option<T> {
        let peak = |p: &str| c.keyframes.get(p).map_or(c.base_prop(p), |k| k.iter().map(|k| k.v).fold(0.0, f64::max));
        let zoom = peak("scale_x").max(peak("scale_y"));
        let text = matches!(c.content, Content::Text { .. });
        let up = if zoom > 1.05 && (text || matches!(c.content, Content::Media { .. })) { zoom.min(2.0) } else { 1.0 };
        let max = self.device.limits().max_texture_dimension_2d as f64;
        let up = up.min(max / cx.w.max(cx.h) as f64).max(1.0);
        let (lw, lh) = ((cx.w as f64 * up) as u32, (cx.h as f64 * up) as u32);
        match &c.content {
            Content::Adjustment => None,
            Content::Media { media_id } => {
                let m = cx.p.media(media_id)?;
                if m.kind == MediaKind::Audio {
                    return None;
                }
                let g = |p: &str| c.prop(p, t).clamp(0.0, 1.0);
                let (fw, fh) = (lw as f64, lh as f64);
                let (mw, mh) = (m.width as f64, m.height as f64);
                let (kx, ky) = match c.transform.fit.as_str() {
                    "stretch" => (fw / mw, fh / mh),
                    "fill" => { let k = (fw / mw).max(fh / mh); (k, k) }
                    _ => { let k = (fw / mw).min(fh / mh); (k, k) }
                };
                let even = |v: f64| (((v / 2.0).round() * 2.0) as u32).clamp(2, max as u32);
                let (dw, dh) = (even(mw * kx.min(1.0)), even(mh * ky.min(1.0)));
                let f = match self.frames.get(m, c.source_time(t), dw, dh, c.reverse) {
                    Ok(f) => f,
                    Err(e) => {
                        self.issues.push(format!("{e:#}"));
                        return Some(self.label(cx, "Media offline", 0.98));
                    }
                };
                let tex = self.upload(f.key, f.w, f.h, &f.data);
                let p = [
                    (mw * kx / fw) as f32,
                    (mh * ky / fh) as f32,
                    c.transform.flip_h as u8 as f32,
                    c.transform.flip_v as u8 as f32,
                    g("crop_l") as f32,
                    g("crop_t") as f32,
                    g("crop_r") as f32,
                    g("crop_b") as f32,
                    0.0,
                    0.0,
                ];
                let d = self.dummy.clone();
                Some(self.pass("place", lw, lh, &p, &tex, &d))
            }
            Content::Text { text } => {
                let local = t - c.start;
                let mut text = text.clone();
                for (k, v) in &c.keyframes {
                    if let Some(x) = k.strip_prefix("text.").and_then(|n| text.num_mut(n)).filter(|_| !v.is_empty()) {
                        *x = eval_keys(v, local);
                    }
                }
                let text = &*text;
                let prog = (c.keyed("text.in", local), c.keyed("text.out", local));
                let js = serde_json::to_string(text).unwrap_or_default();
                let st = text::state_key(text, local, c.duration, prog);
                let key = fnv(format!("text|{js}|{lw}x{lh}|{st}|{}|{prog:?}", c.duration).as_bytes());
                if let Some(x) = self.uploads.get_mut(&key) {
                    x.1 = self.clock;
                    return Some(x.0.clone());
                }
                let fw = 1080.0 * lw as f32 / lw.min(lh) as f32;
                let lk = fnv(format!("{js}|{fw}").as_bytes());
                if self.layouts.len() > 64 {
                    self.layouts.clear();
                }
                let l = self.layouts.entry(lk).or_insert_with(|| Arc::new(text::layout(text, fw))).clone();
                let pm = text::render(text, &l, local, c.duration, prog, lw, lh);
                Some(self.upload(key, lw, lh, pm.data()))
            }
            Content::Overlay { overlay_id, params } => {
                let def = fx::overlay(overlay_id)?;
                let time = secs(c.source_time(t)) as f32;
                let mut params = params.clone();
                for (k, v) in &c.keyframes {
                    if let Some(n) = k.strip_prefix("overlay.").filter(|_| !v.is_empty()) {
                        params.insert(n.into(), Param::Num(eval_keys(v, t - c.start)));
                    }
                }
                Some(self.generate(def, &params, time, cx.fps.ticks_to_frame(t).rem_euclid(1000) as f32, lw, lh))
            }
            Content::Solid { color } => {
                let c = fx::parse_color(color).unwrap_or([0.0; 3]);
                let px = [(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, 255];
                let tex = self.upload(fnv(&px), 1, 1, &px);
                let d = self.dummy.clone();
                Some(self.pass("copy", lw, lh, &[], &tex, &d))
            }
            Content::Placeholder { label, hue } => Some(self.label(cx, label, *hue)),
            Content::Sequence { sequence_id } => {
                let s = cx.p.sequence(sequence_id)?;
                let st = c.source_time(t);
                self.tracks(cx, &s.tracks, st, depth + 1, true)
            }
        }
    }
    fn generate(&mut self, def: &FxDef, params: &Params, time: f32, frame: f32, w: u32, h: u32) -> T {
        let pipe = self.pipe(&format!("o/{}", def.id), || fx::wgsl(def), HDR);
        let out = self.target(w, h, 1, HDR);
        let u = Uni { res: [w as f32, h as f32], time, k: 1.0, p: fx::pack(&def.params, params, |_| None), pass_ix: 0.0, frame, progress: 0.0, aux_n: 0.0 };
        let (d, a) = (self.dummy.clone(), self.dummy_arr.clone());
        self.draw(&pipe, &out.view, u, &d, &d, &a);
        out
    }
    fn label(&mut self, cx: &Ctx, s: &str, hue: f64) -> T {
        let h2 = |v: f64, l: f64| {
            let f = |n: f64| { let k = (n + v * 12.0) % 12.0; l - 0.5 * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0) };
            Param::Str(format!("#{:02x}{:02x}{:02x}", (f(0.0) * 255.0) as u8, (f(8.0) * 255.0) as u8, (f(4.0) * 255.0) as u8))
        };
        let p: Params = [("color".to_string(), h2(hue, 0.12)), ("color2".into(), h2((hue + 0.08).fract(), 0.3)), ("color3".into(), h2((hue + 0.16).fract(), 0.45))].into();
        let bg = self.generate(fx::overlay("bg_gradient").unwrap(), &p, 3.0, 0.0, cx.w, cx.h);
        let sp = TextSpec { text: s.into(), size: 54.0, weight: 700, ..Default::default() };
        let l = text::layout(&sp, 1080.0 * cx.w as f32 / cx.w.min(cx.h) as f32);
        let pm = text::render(&sp, &l, TPS, TPS * 2, (None, None), cx.w, cx.h);
        let tx = self.upload(fnv(format!("label|{s}|{}x{}", cx.w, cx.h).as_bytes()), cx.w, cx.h, pm.data());
        self.pass("composite", cx.w, cx.h, &[1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.85, 0.0, 1.0, 0.0], &tx, &bg)
    }

    /// Library thumbnail for an effect, transition or overlay at time `t` (seconds).
    pub fn sample(&mut self, kind: Kind, id: &str, params: &Params, t: f64, w: u32, h: u32) -> Result<Image> {
        let p = sample_project(kind, id, params)?;
        self.frame(&p, from_secs(t), Opts { w, h, ..Default::default() })
    }
    pub fn trim(&mut self) {
        self.pool.clear();
        self.uploads.clear();
        self.layouts.clear();
        self.readbacks.clear();
    }
    /// Bytes held by cached GPU textures.
    pub fn gpu_bytes(&self) -> u64 {
        self.pool.iter().map(|x| &x.0).chain(self.uploads.values().map(|x| &x.0)).map(|t| t.w as u64 * t.h as u64 * t.layers as u64 * if t.fmt == HDR { 8 } else { 4 }).sum()
    }
}

/// The scene library previews are drawn on, built from the app's own generators.
fn sample_project(kind: Kind, id: &str, params: &Params) -> Result<Project> {
    let mut p = Project::new("sample", Settings { width: 480, height: 270, ..Default::default() });
    p.tracks = vec![Track::new(TrackKind::Overlay, "o"), Track::new(TrackKind::Adjustment, "a"), Track::new(TrackKind::Text, "t"), Track::new(TrackKind::Overlay, "s"), Track::new(TrackKind::Video, "v")];
    let len = TPS * 60;
    let bg = |a: &str, b: &str, c: &str| Content::Overlay { overlay_id: "bg_gradient".into(), params: [("color".to_string(), Param::Str(a.into())), ("color2".into(), Param::Str(b.into())), ("color3".into(), Param::Str(c.into()))].into() };
    let title = |s: &str| Content::Text { text: Box::new(TextSpec { text: s.into(), size: 300.0, weight: 900, shadow_opacity: 0.5, ..Default::default() }) };
    let shapes = Content::Overlay { overlay_id: "geo_shapes".into(), params: [("size".to_string(), Param::Num(2.2))].into() };
    match kind {
        Kind::Overlay => {
            let d = fx::overlay(id).ok_or_else(|| anyhow!("overlay '{id}' does not exist"))?;
            let light = matches!(d.blend.as_deref(), Some("multiply") | Some("overlay"));
            p.tracks[4].clips.push(Clip::new(if light { bg("#8fa3c8", "#d8c9e8", "#f0d9c0") } else { bg("#0b0d18", "#1a1c33", "#24182f") }, "", 0, len));
            let mut c = Clip::new(Content::Overlay { overlay_id: id.into(), params: params.clone() }, "", 0, len);
            c.blend = d.blend.clone().unwrap_or("normal".into());
            p.tracks[0].clips.push(c);
        }
        Kind::Effect => {
            let d = fx::effect(id).ok_or_else(|| anyhow!("effect '{id}' does not exist"))?;
            p.tracks[4].clips.push(Clip::new(if id == "chroma_key" { Content::Solid { color: "#00d43b".into() } } else { bg("#152a5e", "#c2410c", "#fbbf24") }, "", 0, len));
            p.tracks[3].clips.push(Clip::new(shapes, "", 0, len));
            p.tracks[2].clips.push(Clip::new(title("FX"), "", 0, len));
            if ["outline", "background_blur"].contains(&id) {
                // These act on transparency, so show them on a cut-out.
                p.tracks[4].clips.clear();
                p.settings.background = "#1a1c33".into();
            }
            if d.taps > 0 || d.hold.is_some() {
                // Time-based effects need something that moves.
                let c = &mut p.tracks[2].clips[0];
                let keys = (0..60).map(|i| Key { t: TPS / 2 * i, v: if i % 2 == 0 { -0.22 } else { 0.22 }, ease: Ease::EaseInOut }).collect();
                c.keyframes.insert("x".into(), keys);
            }
            let mut params = params.clone();
            if params.is_empty() {
                // These do nothing until they are given a colour to work with.
                match id {
                    "color_wheels" => params = d.presets[0].params.clone(),
                    "selective_color" => { params.insert("target_".into(), Param::Str("#c2410c".into())); }
                    _ => {}
                }
            }
            let mut c = Clip::new(Content::Adjustment, "", 0, len);
            c.effects.push(Effect { id: "x".into(), effect: d.id.clone(), enabled: true, intensity: 1.0, params, keyframes: Default::default() });
            p.tracks[1].clips.push(c);
        }
        Kind::Transition => {
            fx::transition(id).ok_or_else(|| anyhow!("transition '{id}' does not exist"))?;
            let seq = |n: &str, c: Content, s: &str| Sequence { id: n.into(), name: n.into(), tracks: vec![{ let mut t = Track::new(TrackKind::Text, "t"); t.clips.push(Clip::new(title(s), "", 0, len)); t }, { let mut t = Track::new(TrackKind::Video, "v"); t.clips.push(Clip::new(c, "", 0, len)); t }] };
            p.sequences = vec![seq("sa", bg("#1e1b4b", "#6d28d9", "#db2777"), "A"), seq("sb", bg("#042f2e", "#0891b2", "#a3e635"), "B")];
            let mut a = Clip::new(Content::Sequence { sequence_id: "sa".into() }, "", 0, TPS / 4);
            a.source_in = 0;
            let mut b = Clip::new(Content::Sequence { sequence_id: "sb".into() }, "", TPS / 4, len);
            b.transition_in = Some(Transition { kind: id.into(), duration: TPS, params: params.clone() });
            p.tracks[4].clips = vec![a, b];
        }
    }
    Ok(p)
}

fn core_src(name: &str) -> String {
    let all = include_str!("../../../assets/shaders/core.wgsl").replace('\r', "");
    let body = all.split("//== ").find(|s| s.starts_with(&format!("{name}\n"))).expect("core shader").split_once('\n').unwrap().1;
    format!("{}\n{body}", fx::PRELUDE)
}
fn blend_ix(b: &str) -> f32 {
    fx::BLEND_MODES.iter().position(|x| *x == b).unwrap_or(0) as f32
}
fn new_tex(d: &wgpu::Device, w: u32, h: u32, layers: u32, fmt: wgpu::TextureFormat) -> Tex {
    let tex = d.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: layers },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: fmt,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    Tex { view: tex.create_view(&Default::default()), tex, w, h, layers, fmt }
}
fn new_arr(d: &wgpu::Device, w: u32, h: u32, layers: u32) -> Tex {
    let mut t = new_tex(d, w, h, layers, HDR);
    t.view = t.tex.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
    t
}
fn write(q: &wgpu::Queue, t: &wgpu::Texture, layer: u32, w: u32, h: u32, bpp: u32, data: &[u8]) {
    q.write_texture(
        wgpu::TexelCopyTextureInfo { texture: t, mip_level: 0, origin: wgpu::Origin3d { x: 0, y: 0, z: layer }, aspect: wgpu::TextureAspect::All },
        data,
        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * bpp), rows_per_image: None },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
}

pub fn encode_jpeg(i: &Image, quality: u8) -> Result<Vec<u8>> {
    let mut out = vec![];
    jpeg_encoder::Encoder::new(&mut out, quality).encode(&i.rgba, i.w as u16, i.h as u16, jpeg_encoder::ColorType::Rgba)?;
    Ok(out)
}
pub fn encode_png(i: &Image) -> Result<Vec<u8>> {
    let mut out = vec![];
    let mut e = png::Encoder::new(&mut out, i.w, i.h);
    e.set_color(png::ColorType::Rgba);
    e.write_header()?.write_image_data(&i.rgba)?;
    Ok(out)
}
