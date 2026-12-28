//! The figure on the GPU: shadow map, figure (4x MSAA), mirror image (half size), last pass to straight alpha.
use crate::import::*;
use crate::look::*;
use glam::{Mat4, Vec3};
use std::collections::HashMap;
use wgpu::*;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FrameU {
    vp: [f32; 16],
    light_vp: [f32; 16],
    v: [[f32; 4]; 11],
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct CompU {
    inv: [f32; 16],
    eye: [f32; 4],
    blob: [[f32; 4]; 6],
    opt: [f32; 4],
}

struct GPrim {
    v: Buffer,
    i: Buffer,
    n: u32,
    mat: usize,
    blend: bool,
    morphed: bool,
}
struct GMat {
    u: Buffer,
    b: BindGroup,
}
pub struct Ctx {
    pub dev: Device,
    pub q: Queue,
    pub name: String,
    pub ts: bool,
}
pub struct Targets {
    pub w: u32,
    pub h: u32,
    pub ss: u32,
    ms: TextureView,
    dp: TextureView,
    rs: TextureView,
    mms: TextureView,
    mdp: TextureView,
    mrs: TextureView,
    pub out: Texture,
    out_v: TextureView,
    comp: BindGroup,
    pub bytes: u64,
}
pub struct Scene {
    prims: Vec<GPrim>,
    mats: Vec<GMat>,
    pub bytes: u64,
    pub hidden: Vec<bool>,
}
pub struct Gpu {
    pub ctx: Ctx,
    l1: BindGroupLayout,
    lc: BindGroupLayout,
    pipes: Vec<RenderPipeline>, // [double][blend], then the same again for the mirror image
    p_shadow: RenderPipeline,
    p_comp: RenderPipeline,
    fu: Buffer,
    fm: Buffer,
    ju: Buffer,
    cu: Buffer,
    b0: BindGroup,
    b0m: BindGroup,
    b0s: BindGroup,
    shadow: TextureView,
    samp: Sampler,
    fsamp: Sampler,
    white: TextureView,
    qs: Option<QuerySet>,
    qr: Buffer,
    qm: Buffer,
    pub shadow_bytes: u64,
}
pub const SHADOW: u32 = 1024;
const COL: TextureFormat = TextureFormat::Rgba8UnormSrgb;
const DEP: TextureFormat = TextureFormat::Depth32Float;

pub fn context() -> Result<Ctx, String> {
    let inst = Instance::new(InstanceDescriptor { backends: Backends::VULKAN, ..InstanceDescriptor::new_without_display_handle() });
    let ad = pollster::block_on(inst.request_adapter(&RequestAdapterOptions { power_preference: PowerPreference::HighPerformance, ..Default::default() })).map_err(|e| format!("no GPU: {e}"))?;
    let info = ad.get_info();
    let feats = ad.features() & Features::TIMESTAMP_QUERY;
    let (dev, q) = pollster::block_on(ad.request_device(&DeviceDescriptor {
        label: None,
        required_features: feats,
        required_limits: Limits::downlevel_defaults().using_resolution(ad.limits()),
        experimental_features: Default::default(),
        memory_hints: MemoryHints::MemoryUsage,
        trace: Trace::Off,
    }))
    .map_err(|e| format!("no device: {e}"))?;
    Ok(Ctx { dev, q, name: format!("{} {:?} {}", info.name, info.backend, info.driver_info), ts: feats.contains(Features::TIMESTAMP_QUERY) })
}

fn texture(d: &Device, w: u32, h: u32, s: u32, mips: u32, f: TextureFormat, u: TextureUsages) -> Texture {
    d.create_texture(&TextureDescriptor { label: None, size: Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: mips, sample_count: s, dimension: TextureDimension::D2, format: f, usage: u, view_formats: &[] })
}
fn buffer(d: &Device, size: u64, u: BufferUsages) -> Buffer {
    d.create_buffer(&BufferDescriptor { label: None, size: (size.max(16) + 3) & !3, usage: u | BufferUsages::COPY_DST, mapped_at_creation: false })
}

/// Pictures get mip levels, averaged with alpha taken into account so that see-through edges do not darken.
pub fn mips(w: u32, h: u32, px: &[u8]) -> Vec<(u32, u32, Vec<u8>)> {
    let lin: Vec<f32> = (0..256).map(|i| dec(i as f32 / 255.0)).collect();
    let mut out = vec![(w, h, px.to_vec())];
    let (mut cw, mut ch) = (w, h);
    let mut cur: Vec<[f32; 4]> = px.chunks_exact(4).map(|p| { let a = p[3] as f32 / 255.0; [lin[p[0] as usize] * a, lin[p[1] as usize] * a, lin[p[2] as usize] * a, a] }).collect();
    while cw > 1 || ch > 1 {
        let (nw, nh) = ((cw / 2).max(1), (ch / 2).max(1));
        let mut n = vec![[0.0f32; 4]; (nw * nh) as usize];
        for y in 0..nh {
            for x in 0..nw {
                let mut s = [0.0; 4];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let p = cur[(((y * 2 + dy).min(ch - 1)) * cw + (x * 2 + dx).min(cw - 1)) as usize];
                    for k in 0..4 { s[k] += p[k] * 0.25; }
                }
                n[(y * nw + x) as usize] = s;
            }
        }
        let bytes = n.iter().flat_map(|p| { let a = p[3].max(1e-6); [enc8(p[0] / a), enc8(p[1] / a), enc8(p[2] / a), (p[3] * 255.0 + 0.5) as u8] }).collect();
        out.push((nw, nh, bytes));
        cur = n;
        cw = nw;
        ch = nh;
    }
    out
}

impl Gpu {
    pub fn new(ctx: Ctx) -> Gpu {
        let d = &ctx.dev;
        let sh = d.create_shader_module(ShaderModuleDescriptor { label: None, source: ShaderSource::Wgsl(include_str!("shade.wgsl").into()) });
        let ub = |b: u32, vis| BindGroupLayoutEntry { binding: b, visibility: vis, ty: BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None };
        let tx = |b: u32, t| BindGroupLayoutEntry { binding: b, visibility: ShaderStages::FRAGMENT, ty: BindingType::Texture { sample_type: t, view_dimension: TextureViewDimension::D2, multisampled: false }, count: None };
        let sm = |b: u32, t| BindGroupLayoutEntry { binding: b, visibility: ShaderStages::FRAGMENT, ty: BindingType::Sampler(t), count: None };
        let vf = ShaderStages::VERTEX_FRAGMENT;
        let fl = TextureSampleType::Float { filterable: true };
        let l0 = d.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: &[ub(0, vf), ub(1, ShaderStages::VERTEX), tx(2, TextureSampleType::Depth), sm(3, SamplerBindingType::Comparison)] });
        let l0s = d.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: &[ub(0, vf), ub(1, ShaderStages::VERTEX)] });
        let l1 = d.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: &[ub(0, vf), tx(1, fl), sm(2, SamplerBindingType::Filtering)] });
        let lc = d.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: &[ub(0, ShaderStages::FRAGMENT), tx(1, fl), tx(2, fl), sm(3, SamplerBindingType::Filtering)] });
        let pl = d.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&l0), Some(&l1)], immediate_size: 0 });
        let pls = d.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&l0s)], immediate_size: 0 });
        let plc = d.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&lc)], immediate_size: 0 });
        let va = vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Unorm8x4, 4 => Uint16x4, 5 => Unorm16x4];
        let vbl = [Some(VertexBufferLayout { array_stride: std::mem::size_of::<Vert>() as u64, step_mode: VertexStepMode::Vertex, attributes: &va })];
        let depth = |write: bool, bias: i32| {
            Some(DepthStencilState { format: DEP, depth_write_enabled: Some(write), depth_compare: Some(CompareFunction::LessEqual), stencil: Default::default(), bias: DepthBiasState { constant: bias, slope_scale: if bias != 0 { 1.5 } else { 0.0 }, clamp: 0.0 } })
        };
        let mut pipes = vec![];
        for mirror in [false, true] {
            for double in [false, true] {
                for blend in [false, true] {
                    let cull = if double { None } else if mirror { Some(Face::Front) } else { Some(Face::Back) };
                    let bl = if blend || mirror { Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING) } else { None };
                    // in the mirror image the fade makes opaque parts see-through: they must replace, not add up
                    let bl = if mirror && !blend { None } else { bl };
                    pipes.push(d.create_render_pipeline(&RenderPipelineDescriptor {
                        label: None,
                        layout: Some(&pl),
                        vertex: VertexState { module: &sh, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &vbl },
                        primitive: PrimitiveState { cull_mode: cull, ..Default::default() },
                        depth_stencil: depth(!blend, 0),
                        multisample: MultisampleState { count: 4, mask: !0, alpha_to_coverage_enabled: false },
                        fragment: Some(FragmentState { module: &sh, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[Some(ColorTargetState { format: COL, blend: bl, write_mask: ColorWrites::ALL })] }),
                        multiview_mask: None,
                        cache: None,
                    }));
                }
            }
        }
        let p_shadow = d.create_render_pipeline(&RenderPipelineDescriptor {
            label: None,
            layout: Some(&pls),
            vertex: VertexState { module: &sh, entry_point: Some("vs_shadow"), compilation_options: Default::default(), buffers: &vbl },
            primitive: PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: depth(true, 2),
            multisample: Default::default(),
            fragment: None,
            multiview_mask: None,
            cache: None,
        });
        let p_comp = d.create_render_pipeline(&RenderPipelineDescriptor {
            label: None,
            layout: Some(&plc),
            vertex: VertexState { module: &sh, entry_point: Some("qvs"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(FragmentState { module: &sh, entry_point: Some("qfs"), compilation_options: Default::default(), targets: &[Some(ColorTargetState { format: TextureFormat::Rgba8Unorm, blend: None, write_mask: ColorWrites::ALL })] }),
            multiview_mask: None,
            cache: None,
        });
        let fu = buffer(d, std::mem::size_of::<FrameU>() as u64, BufferUsages::UNIFORM);
        let fm = buffer(d, std::mem::size_of::<FrameU>() as u64, BufferUsages::UNIFORM);
        let ju = buffer(d, 340 * 48, BufferUsages::UNIFORM);
        let cu = buffer(d, std::mem::size_of::<CompU>() as u64, BufferUsages::UNIFORM);
        let shadow = texture(d, SHADOW, SHADOW, 1, 1, DEP, TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING).create_view(&Default::default());
        let scmp = d.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, compare: Some(CompareFunction::LessEqual), ..Default::default() });
        let samp = d.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, mipmap_filter: MipmapFilterMode::Linear, anisotropy_clamp: 8, address_mode_u: AddressMode::Repeat, address_mode_v: AddressMode::Repeat, ..Default::default() });
        let fsamp = d.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..Default::default() });
        let group = |u: &Buffer| {
            d.create_bind_group(&BindGroupDescriptor { label: None, layout: &l0, entries: &[
                BindGroupEntry { binding: 0, resource: u.as_entire_binding() },
                BindGroupEntry { binding: 1, resource: ju.as_entire_binding() },
                BindGroupEntry { binding: 2, resource: BindingResource::TextureView(&shadow) },
                BindGroupEntry { binding: 3, resource: BindingResource::Sampler(&scmp) },
            ] })
        };
        let (b0, b0m) = (group(&fu), group(&fm));
        let b0s = d.create_bind_group(&BindGroupDescriptor { label: None, layout: &l0s, entries: &[BindGroupEntry { binding: 0, resource: fu.as_entire_binding() }, BindGroupEntry { binding: 1, resource: ju.as_entire_binding() }] });
        let wt = texture(d, 1, 1, 1, 1, COL, TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST);
        ctx.q.write_texture(wt.as_image_copy(), &[255; 4], TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: None }, Extent3d { width: 1, height: 1, depth_or_array_layers: 1 });
        let white = wt.create_view(&Default::default());
        let qs = ctx.ts.then(|| d.create_query_set(&QuerySetDescriptor { label: None, ty: QueryType::Timestamp, count: 8 }));
        let qr = buffer(d, 64, BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC);
        let qm = buffer(d, 64, BufferUsages::MAP_READ);
        Gpu { l1, lc, pipes, p_shadow, p_comp, fu, fm, ju, cu, b0, b0m, b0s, shadow, samp, fsamp, white, qs, qr, qm, shadow_bytes: (SHADOW * SHADOW * 4) as u64, ctx }
    }

    pub fn upload(&self, m: &Model) -> Scene {
        let (d, q) = (&self.ctx.dev, &self.ctx.q);
        let mut bytes = 0;
        let mut views = vec![];
        for (w, h, px) in &m.images {
            let lv = mips(*w, *h, px);
            let t = texture(d, *w, *h, 1, lv.len() as u32, COL, TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST);
            for (i, (lw, lh, p)) in lv.iter().enumerate() {
                q.write_texture(TexelCopyTextureInfo { texture: &t, mip_level: i as u32, origin: Origin3d::ZERO, aspect: TextureAspect::All }, p, TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(lw * 4), rows_per_image: None }, Extent3d { width: *lw, height: *lh, depth_or_array_layers: 1 });
                bytes += p.len() as u64;
            }
            views.push(t.create_view(&Default::default()));
        }
        let mats = m.mats.iter().map(|mt| {
            let u = buffer(d, 96, BufferUsages::UNIFORM);
            let b = d.create_bind_group(&BindGroupDescriptor { label: None, layout: &self.l1, entries: &[
                BindGroupEntry { binding: 0, resource: u.as_entire_binding() },
                BindGroupEntry { binding: 1, resource: BindingResource::TextureView(mt.tex.and_then(|t| views.get(t)).unwrap_or(&self.white)) },
                BindGroupEntry { binding: 2, resource: BindingResource::Sampler(&self.samp) },
            ] });
            GMat { u, b }
        }).collect();
        let prims = m.prims.iter().map(|p| {
            let v = buffer(d, (p.verts.len() * std::mem::size_of::<Vert>()) as u64, BufferUsages::VERTEX);
            q.write_buffer(&v, 0, bytemuck::cast_slice(&p.verts));
            let i = buffer(d, p.idx.len() as u64 * 4, BufferUsages::INDEX);
            q.write_buffer(&i, 0, bytemuck::cast_slice(&p.idx));
            bytes += v.size() + i.size();
            GPrim { v, i, n: p.idx.len() as u32, mat: p.mat, blend: m.mats[p.mat].alpha == Alpha::Blend, morphed: false }
        }).collect();
        Scene { prims, mats, bytes, hidden: vec![false; m.prims.len()] }
    }

    pub fn materials(&self, m: &Model, s: &Scene, face: &HashMap<usize, (glam::Vec2, glam::Vec2)>, colors: &HashMap<String, [f32; 3]>) {
        for (i, g) in s.mats.iter().enumerate() {
            self.ctx.q.write_buffer(&g.u, 0, bytemuck::cast_slice(&part_uniform(m, i, face, colors)));
        }
    }

    pub fn morphs(&self, m: &Model, s: &mut Scene, mo: &[Option<Vec<[f32; 3]>>]) {
        for ((p, g), v) in m.prims.iter().zip(s.prims.iter_mut()).zip(mo) {
            if v.is_none() && !g.morphed {
                continue;
            }
            let mut x = p.verts.clone();
            if let Some(v) = v {
                for (a, b) in x.iter_mut().zip(v) { a.pos = *b; }
            }
            g.morphed = v.is_some();
            self.ctx.q.write_buffer(&g.v, 0, bytemuck::cast_slice(&x));
        }
    }

    /// the other way to skin: the CPU writes finished positions, the palette holds one identity
    pub fn upload_skinned(&self, m: &Model, s: &Scene, sk: &[Vec<(Vec3, Vec3)>], tmp: &mut Vec<Vert>) {
        for ((p, g), o) in m.prims.iter().zip(&s.prims).zip(sk) {
            tmp.clear();
            tmp.extend(p.verts.iter().zip(o).map(|(v, (a, n))| Vert { pos: a.to_array(), nrm: n.to_array(), joint: [0; 4], weight: [65535, 0, 0, 0], ..*v }));
            self.ctx.q.write_buffer(&g.v, 0, bytemuck::cast_slice(tmp));
        }
    }

    pub fn targets(&self, w: u32, h: u32, ss: u32) -> Targets {
        let d = &self.ctx.dev;
        let ra = TextureUsages::RENDER_ATTACHMENT;
        let tb = TextureUsages::TEXTURE_BINDING;
        let (fw, fh) = (w * ss, h * ss);
        let (mw, mh) = ((w / 2).max(1), (h / 2).max(1));
        let v = |w, h, s, f, u| texture(d, w, h, s, 1, f, u).create_view(&Default::default());
        let (ms, dp, rs) = (v(fw, fh, 4, COL, ra), v(fw, fh, 4, DEP, ra), v(fw, fh, 1, COL, ra | tb));
        let (mms, mdp, mrs) = (v(mw, mh, 4, COL, ra), v(mw, mh, 4, DEP, ra), v(mw, mh, 1, COL, ra | tb));
        let out = texture(d, w, h, 1, 1, TextureFormat::Rgba8Unorm, ra | tb | TextureUsages::COPY_SRC);
        let out_v = out.create_view(&Default::default());
        let comp = d.create_bind_group(&BindGroupDescriptor { label: None, layout: &self.lc, entries: &[
            BindGroupEntry { binding: 0, resource: self.cu.as_entire_binding() },
            BindGroupEntry { binding: 1, resource: BindingResource::TextureView(&rs) },
            BindGroupEntry { binding: 2, resource: BindingResource::TextureView(&mrs) },
            BindGroupEntry { binding: 3, resource: BindingResource::Sampler(&self.fsamp) },
        ] });
        let px = (fw * fh) as u64;
        let bytes = px * (16 + 16 + 4) + (mw * mh) as u64 * 36 + (w * h) as u64 * 4;
        Targets { w, h, ss, ms, dp, rs, mms, mdp, mrs, out, out_v, comp, bytes }
    }

    /// records and submits one picture
    pub fn frame(&self, s: &Scene, t: &Targets, f: &Shot, pal: &[[f32; 12]], timed: bool) -> SubmissionIndex {
        let q = &self.ctx.q;
        q.write_buffer(&self.ju, 0, bytemuck::cast_slice(pal));
        let l = &f.light;
        let texel = 1.0 / SHADOW as f32;
        let mk = |vp: Mat4, mir: [f32; 4], shadow: f32| FrameU {
            vp: vp.to_cols_array(),
            light_vp: f.light_vp.to_cols_array(),
            v: [
                [l.key_dir.x, l.key_dir.y, l.key_dir.z, texel],
                [l.key.x, l.key.y, l.key.z, shadow],
                [l.fill_dir.x, l.fill_dir.y, l.fill_dir.z, 0.0],
                [l.fill.x, l.fill.y, l.fill.z, 0.0],
                [l.sky.x, l.sky.y, l.sky.z, 0.0],
                [l.ground.x, l.ground.y, l.ground.z, 0.0],
                [l.rim.x, l.rim.y, l.rim.z, l.rim_soft],
                [f.eye.x, f.eye.y, f.eye.z, 0.0],
                [l.rim_dir.x, l.rim_dir.y, l.rim_dir.z, l.rim_back],
                [l.rim_left.x, l.rim_left.y, l.rim_left.z, 0.0],
                mir,
            ],
        };
        let mirror = f.mirror > 0.0;
        q.write_buffer(&self.fu, 0, bytemuck::bytes_of(&mk(f.vp, [0.0, 1.0, 0.0, 0.0], l.shadow)));
        if mirror {
            let flip = Mat4::from_scale(Vec3::new(1.0, -1.0, 1.0));
            q.write_buffer(&self.fm, 0, bytemuck::bytes_of(&mk(f.vp * flip, [f.mirror, f.mirror_len, 0.0, 0.0], 0.0)));
        }
        q.write_buffer(&self.cu, 0, bytemuck::bytes_of(&CompU { inv: f.vp.inverse().to_cols_array(), eye: [f.eye.x, f.eye.y, f.eye.z, 0.0], blob: f.blobs, opt: [if mirror { 1.0 } else { 0.0 }, 1.6 / t.w as f32 * 2.0, 1.6 / t.h as f32 * 2.0, 0.0] }));
        let ts = |a: u32| self.qs.as_ref().filter(|_| timed).map(|s| RenderPassTimestampWrites { query_set: s, beginning_of_pass_write_index: Some(a), end_of_pass_write_index: Some(a + 1) });
        let mut e = self.ctx.dev.create_command_encoder(&Default::default());
        if l.shadow > 0.0 {
            let mut rp = e.begin_render_pass(&RenderPassDescriptor { label: None, color_attachments: &[], depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: &self.shadow, depth_ops: Some(Operations { load: LoadOp::Clear(1.0), store: StoreOp::Store }), stencil_ops: None }), timestamp_writes: ts(0), occlusion_query_set: None, multiview_mask: None });
            rp.set_pipeline(&self.p_shadow);
            rp.set_bind_group(0, &self.b0s, &[]);
            for (p, hide) in s.prims.iter().zip(&s.hidden) {
                if !*hide && !p.blend {
                    rp.set_vertex_buffer(0, p.v.slice(..));
                    rp.set_index_buffer(p.i.slice(..), IndexFormat::Uint32);
                    rp.draw_indexed(0..p.n, 0, 0..1);
                }
            }
        }
        for pass in 0..if mirror { 2 } else { 1 } {
            let (cv, dv, rv, b) = if pass == 0 { (&t.ms, &t.dp, &t.rs, &self.b0) } else { (&t.mms, &t.mdp, &t.mrs, &self.b0m) };
            let mut rp = e.begin_render_pass(&RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(RenderPassColorAttachment { view: cv, depth_slice: None, resolve_target: Some(rv), ops: Operations { load: LoadOp::Clear(Color::TRANSPARENT), store: StoreOp::Discard } })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: dv, depth_ops: Some(Operations { load: LoadOp::Clear(1.0), store: StoreOp::Discard }), stencil_ops: None }),
                timestamp_writes: ts(2 + pass * 2),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            rp.set_bind_group(0, b, &[]);
            let (mut lp, mut lm) = (usize::MAX, usize::MAX);
            for (k, p) in s.prims.iter().enumerate() {
                if s.hidden[k] {
                    continue;
                }
                let pi = pass as usize * 4 + f.double[p.mat] as usize * 2 + p.blend as usize;
                if pi != lp { rp.set_pipeline(&self.pipes[pi]); lp = pi; }
                if p.mat != lm { rp.set_bind_group(1, &s.mats[p.mat].b, &[]); lm = p.mat; }
                rp.set_vertex_buffer(0, p.v.slice(..));
                rp.set_index_buffer(p.i.slice(..), IndexFormat::Uint32);
                rp.draw_indexed(0..p.n, 0, 0..1);
            }
        }
        {
            let mut rp = e.begin_render_pass(&RenderPassDescriptor { label: None, color_attachments: &[Some(RenderPassColorAttachment { view: &t.out_v, depth_slice: None, resolve_target: None, ops: Operations { load: LoadOp::Clear(Color::TRANSPARENT), store: StoreOp::Store } })], depth_stencil_attachment: None, timestamp_writes: ts(6), occlusion_query_set: None, multiview_mask: None });
            rp.set_pipeline(&self.p_comp);
            rp.set_bind_group(0, &t.comp, &[]);
            rp.draw(0..3, 0..1);
        }
        // Skia reads the picture behind wgpu's back, in the sampled layout (slint-3d.md section 8)
        e.transition_resources(std::iter::empty(), std::iter::once(TextureTransition { texture: &t.out, selector: None, state: TextureUses::RESOURCE }));
        if timed {
            if let Some(s) = &self.qs {
                e.resolve_query_set(s, 0..8, &self.qr, 0);
                e.copy_buffer_to_buffer(&self.qr, 0, &self.qm, 0, 64);
            }
        }
        q.submit([e.finish()])
    }

    pub fn wait(&self) {
        self.ctx.dev.poll(PollType::wait_indefinitely()).unwrap();
    }

    /// microseconds: shadow map, figure, mirror image, last pass
    pub fn times(&self, f: &Shot) -> [f32; 4] {
        if self.qs.is_none() {
            return [0.0; 4];
        }
        self.qm.slice(..).map_async(MapMode::Read, |r| r.unwrap());
        self.wait();
        let per = self.ctx.q.get_timestamp_period();
        let r = {
            let m = self.qm.slice(..).get_mapped_range().unwrap();
            let t: Vec<u64> = m.chunks(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect();
            let d = |i: usize| t[i + 1].wrapping_sub(t[i]) as f32 * per / 1e3;
            [if f.light.shadow > 0.0 { d(0) } else { 0.0 }, d(2), if f.mirror > 0.0 { d(4) } else { 0.0 }, d(6)]
        };
        self.qm.unmap();
        r
    }

    pub fn read_buffer(&self, t: &Targets) -> Buffer {
        let row = (t.w * 4 + 255) & !255;
        self.ctx.dev.create_buffer(&BufferDescriptor { label: None, size: (row * t.h) as u64, usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ, mapped_at_creation: false })
    }
    pub fn read(&self, t: &Targets, rb: &Buffer, px: &mut Vec<u8>) {
        let row = (t.w * 4 + 255) & !255;
        let mut e = self.ctx.dev.create_command_encoder(&Default::default());
        e.copy_texture_to_buffer(t.out.as_image_copy(), TexelCopyBufferInfo { buffer: rb, layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } }, Extent3d { width: t.w, height: t.h, depth_or_array_layers: 1 });
        self.ctx.q.submit([e.finish()]);
        rb.slice(..).map_async(MapMode::Read, |r| r.unwrap());
        self.wait();
        {
            let m = rb.slice(..).get_mapped_range().unwrap();
            let w = t.w as usize * 4;
            px.resize(w * t.h as usize, 0);
            for y in 0..t.h as usize {
                px[y * w..(y + 1) * w].copy_from_slice(&m[y * row as usize..y * row as usize + w]);
            }
        }
        rb.unmap();
    }
}
