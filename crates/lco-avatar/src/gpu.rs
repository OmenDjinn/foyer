//! The figures on the card, with wgpu on Slint's own device: shadow map, figure (4x MSAA), mirror
//! image (half size), last pass to straight alpha. Pipelines, meshes, targets and everything a
//! place owns are made on the worker; the window's thread writes a few uniforms, records, and
//! submits once a frame.
//!
//! The worker creates and records writes; it never submits, never maps and never waits. Skia
//! submits to the same Vulkan queue behind wgpu's back, from the window's thread
//! (i-slint-renderer-skia, wgpu_30_surface.rs), so no other thread may touch that queue. In
//! wgpu-core 30.0.2 only `Queue::submit`, `on_submitted_work_done`, presenting, and mapping a
//! buffer that has pending writes get there (read, not run).
use crate::figure::Dress;
use crate::host::{PlaceId, Play, Ready, Renderer, StillId};
use crate::live::{Changed, Live};
use crate::loaded::{FileKey, Loaded};
use crate::look::{self, Effects, Fx, Shot, Stage, View};
use crate::model::{Alpha, Vert};
use crate::plan::ClipInfo;
use crate::refused::{Refused, Stop};
use crate::still::{Spec, Still};
use crate::worker::{Made, Task, Tools, Work, Worker};
use crate::{face, limits, soft};
use glam::{Mat4, Vec3};
use std::collections::HashMap;
use std::future::Future;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::pin::pin;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::task::{Context, Poll, Waker};
use wgpu::*;

/// side of the shadow map at full effects (`Fx::map`)
pub const SHADOW: u32 = 1024;
pub const SHADER: &str = include_str!("shade.wgsl");
/// bytes of a material's uniform, and of the joints'
pub const PART: u64 = look::PART_FLOATS as u64 * 4;
pub const JOINTS: u64 = limits::JOINTS as u64 * 48;
/// Bytes of one write to a texture. wgpu holds the lock of its queue while it copies them, and the
/// window's thread may want it.
const BAND: usize = 1 << 20;
/// meshes that stay on the card while nobody shows them (until `clear`)
const SPARE: usize = 2;
const COL: TextureFormat = TextureFormat::Rgba8UnormSrgb;
const DEP: TextureFormat = TextureFormat::Depth32Float;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct FrameU {
    vp: [f32; 16],
    light_vp: [f32; 16],
    v: [[f32; 4]; 11],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct CompU {
    inv: [f32; 16],
    eye: [f32; 4],
    blob: [[f32; 4]; 10],
    opt: [f32; 4],
}

// ---- small helpers

fn texture(
    d: &Device,
    w: u32,
    h: u32,
    s: u32,
    mips: u32,
    f: TextureFormat,
    u: TextureUsages,
) -> Texture {
    d.create_texture(&TextureDescriptor {
        label: Some("figure"),
        size: Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: mips,
        sample_count: s,
        dimension: TextureDimension::D2,
        format: f,
        usage: u,
        view_formats: &[],
    })
}

fn view_of(d: &Device, w: u32, h: u32, s: u32, f: TextureFormat, u: TextureUsages) -> TextureView {
    texture(d, w, h, s, 1, f, u).create_view(&Default::default())
}

fn buffer(d: &Device, size: u64, u: BufferUsages) -> Buffer {
    d.create_buffer(&BufferDescriptor {
        label: Some("figure"),
        size: (size.max(16) + 3) & !3,
        usage: u | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// the answer of one of wgpu's own futures: on a real device it is there at once
fn now<T>(f: impl Future<Output = T>) -> Option<T> {
    match pin!(f).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(t) => Some(t),
        Poll::Pending => None,
    }
}

/// Everything that is made, drawn, submitted or looked for goes through here: what goes wrong (no
/// memory, a limit of the device, a mistake of ours) comes back in wgpu's own words and never reaches
/// the handler of the app's device, which would end the program. wgpu itself panics where a device
/// that is gone is looked at (`Device::poll`, read): that ends here too.
fn guarded<T>(d: &Device, f: impl FnOnce() -> T) -> Result<T, String> {
    let scopes = [
        ErrorFilter::Internal,
        ErrorFilter::OutOfMemory,
        ErrorFilter::Validation,
    ]
    .map(|k| d.push_error_scope(k));
    let out = catch_unwind(AssertUnwindSafe(f)).map_err(|_| "wgpu has panicked".to_string());
    let mut wrong = None;
    for s in scopes.into_iter().rev() {
        match now(s.pop()) {
            Some(None) => {}
            Some(Some(e)) => wrong = Some(e.to_string()),
            None => wrong = Some("no answer".into()),
        }
    }
    wrong.map_or(out, Err)
}

/// What went wrong on the card, in wgpu's own words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// something could not be made: its place has a still, the others go on
    Place(String),
    /// a frame was refused: nothing more should be drawn on this card
    Card(String),
}

fn entry(binding: u32, resource: BindingResource<'_>) -> BindGroupEntry<'_> {
    BindGroupEntry { binding, resource }
}

fn row_bytes(w: u32) -> u32 {
    (w * 4 + 255) & !255
}

// ---- what does not depend on a figure

/// Layouts, pipelines, samplers, the shadow map. One set for all figures.
pub struct Pipes {
    l0: BindGroupLayout,
    l0s: BindGroupLayout,
    l1: BindGroupLayout,
    lc: BindGroupLayout,
    /// [double][blend], then the same again for the mirror image
    pipes: Vec<RenderPipeline>,
    shadow: RenderPipeline,
    comp: RenderPipeline,
    map: TextureView,
    cmp: Sampler,
    samp: Sampler,
    edge: Sampler,
    white: TextureView,
    /// the level of effects it was made for
    fx: Fx,
}

impl Pipes {
    fn new(d: &Device, q: &Queue, fx: Fx) -> Pipes {
        let sh = d.create_shader_module(ShaderModuleDescriptor {
            label: Some("figure"),
            source: ShaderSource::Wgsl(SHADER.into()),
        });
        let ub = |b: u32, vis| BindGroupLayoutEntry {
            binding: b,
            visibility: vis,
            ty: BindingType::Buffer {
                ty: BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let tx = |b: u32, t| BindGroupLayoutEntry {
            binding: b,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Texture {
                sample_type: t,
                view_dimension: TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let sm = |b: u32, t| BindGroupLayoutEntry {
            binding: b,
            visibility: ShaderStages::FRAGMENT,
            ty: BindingType::Sampler(t),
            count: None,
        };
        let vf = ShaderStages::VERTEX_FRAGMENT;
        let fl = TextureSampleType::Float { filterable: true };
        let layout = |e: &[BindGroupLayoutEntry]| {
            d.create_bind_group_layout(&BindGroupLayoutDescriptor {
                label: Some("figure"),
                entries: e,
            })
        };
        let l0 = layout(&[
            ub(0, vf),
            ub(1, ShaderStages::VERTEX),
            tx(2, TextureSampleType::Depth),
            sm(3, SamplerBindingType::Comparison),
        ]);
        let l0s = layout(&[ub(0, vf), ub(1, ShaderStages::VERTEX)]);
        let l1 = layout(&[ub(0, vf), tx(1, fl), sm(2, SamplerBindingType::Filtering)]);
        let lc = layout(&[
            ub(0, ShaderStages::FRAGMENT),
            tx(1, fl),
            tx(2, fl),
            sm(3, SamplerBindingType::Filtering),
        ]);
        let pipe = |g: &[Option<&BindGroupLayout>]| {
            d.create_pipeline_layout(&PipelineLayoutDescriptor {
                label: Some("figure"),
                bind_group_layouts: g,
                immediate_size: 0,
            })
        };
        let (pl, pls, plc) = (
            pipe(&[Some(&l0), Some(&l1)]),
            pipe(&[Some(&l0s)]),
            pipe(&[Some(&lc)]),
        );
        let va = vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Unorm8x4, 4 => Uint16x4, 5 => Unorm16x4];
        let vbl = [Some(VertexBufferLayout {
            array_stride: size_of::<Vert>() as u64,
            step_mode: VertexStepMode::Vertex,
            attributes: &va,
        })];
        let depth = |write: bool, bias: i32| {
            Some(DepthStencilState {
                format: DEP,
                depth_write_enabled: Some(write),
                depth_compare: Some(CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: DepthBiasState {
                    constant: bias,
                    slope_scale: if bias != 0 { 1.5 } else { 0.0 },
                    clamp: 0.0,
                },
            })
        };
        let mut pipes = vec![];
        for mirror in [false, true] {
            for double in [false, true] {
                for blend in [false, true] {
                    let cull = match (double, mirror) {
                        (true, _) => None,
                        (_, true) => Some(Face::Front),
                        _ => Some(Face::Back),
                    };
                    pipes.push(d.create_render_pipeline(&RenderPipelineDescriptor {
                        label: Some("figure"),
                        layout: Some(&pl),
                        vertex: VertexState {
                            module: &sh,
                            entry_point: Some("vs"),
                            compilation_options: Default::default(),
                            buffers: &vbl,
                        },
                        primitive: PrimitiveState {
                            cull_mode: cull,
                            ..Default::default()
                        },
                        depth_stencil: depth(!blend, 0),
                        multisample: MultisampleState {
                            count: fx.msaa,
                            mask: !0,
                            alpha_to_coverage_enabled: false,
                        },
                        fragment: Some(FragmentState {
                            module: &sh,
                            entry_point: Some("fs"),
                            compilation_options: Default::default(),
                            // in the mirror image the fade makes opaque parts see-through: they
                            // must replace, not add up
                            targets: &[Some(ColorTargetState {
                                format: COL,
                                blend: blend.then_some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                                write_mask: ColorWrites::ALL,
                            })],
                        }),
                        multiview_mask: None,
                        cache: None,
                    }));
                }
            }
        }
        let shadow = d.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("figure shadow"),
            layout: Some(&pls),
            vertex: VertexState {
                module: &sh,
                entry_point: Some("vs_shadow"),
                compilation_options: Default::default(),
                buffers: &vbl,
            },
            primitive: PrimitiveState {
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: depth(true, 2),
            multisample: Default::default(),
            fragment: None,
            multiview_mask: None,
            cache: None,
        });
        let comp = d.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("figure last pass"),
            layout: Some(&plc),
            vertex: VertexState {
                module: &sh,
                entry_point: Some("qvs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(FragmentState {
                module: &sh,
                entry_point: Some("qfs"),
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format: TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let map = view_of(
            d,
            fx.map,
            fx.map,
            1,
            DEP,
            TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
        );
        let smooth = SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        };
        let cmp = d.create_sampler(&SamplerDescriptor {
            compare: Some(CompareFunction::LessEqual),
            ..smooth.clone()
        });
        let samp = d.create_sampler(&SamplerDescriptor {
            mipmap_filter: MipmapFilterMode::Linear,
            anisotropy_clamp: 8,
            address_mode_u: AddressMode::Repeat,
            address_mode_v: AddressMode::Repeat,
            ..smooth.clone()
        });
        let edge = d.create_sampler(&smooth);
        let wt = texture(
            d,
            1,
            1,
            1,
            1,
            COL,
            TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        );
        level(q, &wt, 0, 1, 1, &[255; 4]);
        let white = wt.create_view(&Default::default());
        Pipes {
            l0,
            l0s,
            l1,
            lc,
            pipes,
            shadow,
            comp,
            map,
            cmp,
            samp,
            edge,
            white,
            fx,
        }
    }
}

/// writes one level of a texture, in bands
fn level(q: &Queue, t: &Texture, mip: u32, w: u32, h: u32, px: &[u8]) {
    let row = w as usize * 4;
    let rows = (BAND / row.max(1)).max(1);
    for (k, band) in px.chunks(rows * row).enumerate() {
        let origin = Origin3d {
            x: 0,
            y: (k * rows) as u32,
            z: 0,
        };
        let size = Extent3d {
            width: w,
            height: (band.len() / row) as u32,
            depth_or_array_layers: 1,
        };
        debug_assert!(origin.y + size.height <= h);
        q.write_texture(
            TexelCopyTextureInfo {
                texture: t,
                mip_level: mip,
                origin,
                aspect: TextureAspect::All,
            },
            band,
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row as u32),
                rows_per_image: None,
            },
            size,
        );
    }
}

// ---- a model on the card

struct GPart {
    v: Buffer,
    i: Buffer,
    n: u32,
    mat: usize,
    blend: bool,
}

/// Geometry and pictures of a model: shared by every place that shows it.
pub struct Mesh {
    loaded: Arc<Loaded>,
    parts: Vec<GPart>,
    views: Vec<TextureView>,
    bytes: u64,
}

impl Mesh {
    fn new(d: &Device, q: &Queue, l: Arc<Loaded>, stop: &Stop) -> Result<Mesh, Refused> {
        let m = &l.model;
        let smaller = l.mips(stop)?;
        let mut bytes = 0;
        let mut views = vec![];
        for (i, lv) in m.images.iter().zip(smaller) {
            stop.ok()?;
            let t = texture(
                d,
                i.w,
                i.h,
                1,
                lv.len() as u32 + 1,
                COL,
                TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            );
            level(q, &t, 0, i.w, i.h, &i.px);
            bytes += i.px.len() as u64;
            for (k, (w, h, px)) in lv.iter().enumerate() {
                level(q, &t, k as u32 + 1, *w, *h, px);
                bytes += px.len() as u64;
            }
            views.push(t.create_view(&Default::default()));
        }
        let mut parts = vec![];
        for p in &m.parts {
            stop.ok()?;
            let v = buffer(
                d,
                (p.verts.len() * size_of::<Vert>()) as u64,
                BufferUsages::VERTEX,
            );
            q.write_buffer(&v, 0, bytemuck::cast_slice(&p.verts));
            let i = buffer(d, p.idx.len() as u64 * 4, BufferUsages::INDEX);
            q.write_buffer(&i, 0, bytemuck::cast_slice(&p.idx));
            bytes += v.size() + i.size();
            parts.push(GPart {
                v,
                i,
                n: p.idx.len() as u32,
                mat: p.mat,
                blend: m.mats[p.mat].alpha == Alpha::Blend,
            });
        }
        Ok(Mesh {
            loaded: l,
            parts,
            views,
            bytes,
        })
    }
}

/// What is drawn into on the way to a picture: shared by every place of the same size.
pub struct Targets {
    /// the colour with several samples a pixel; none where there is one sample: the picture is then
    /// drawn straight into `rs`
    ms: Option<TextureView>,
    dp: TextureView,
    rs: TextureView,
    mms: Option<TextureView>,
    mdp: TextureView,
    mrs: TextureView,
    bytes: u64,
}

impl Targets {
    fn new(d: &Device, w: u32, h: u32, fx: Fx) -> Targets {
        let ra = TextureUsages::RENDER_ATTACHMENT;
        let tb = TextureUsages::TEXTURE_BINDING;
        let (mw, mh) = ((w / 2).max(1), (h / 2).max(1));
        let v = |w, h, s, f, u| view_of(d, w, h, s, f, u);
        let many = fx.msaa > 1;
        Targets {
            ms: many.then(|| v(w, h, fx.msaa, COL, ra)),
            dp: v(w, h, fx.msaa, DEP, ra),
            rs: v(w, h, 1, COL, ra | tb),
            mms: many.then(|| v(mw, mh, fx.msaa, COL, ra)),
            mdp: v(mw, mh, fx.msaa, DEP, ra),
            mrs: v(mw, mh, 1, COL, ra | tb),
            bytes: (w as u64 * h as u64 + mw as u64 * mh as u64) * Targets::pixel(fx),
        }
    }

    /// Bytes of one pixel: depth at each sample and the resolved colour, and with several samples a
    /// pixel the colour at each of them.
    pub fn pixel(fx: Fx) -> u64 {
        let samples = fx.msaa.max(1) as u64;
        4 * samples + 4 + if samples > 1 { 4 * samples } else { 0 }
    }
}

// ---- a place on the card

/// which picture a place shows
#[derive(Clone, Debug, PartialEq)]
struct Want {
    spec: Spec,
    view: View,
    w: u32,
    h: u32,
}

/// Everything one place owns.
struct Kit {
    want: Want,
    pipes: Arc<Pipes>,
    mesh: Arc<Mesh>,
    targets: Arc<Targets>,
    dress: Dress,
    live: Live,
    out: Texture,
    out_view: TextureView,
    frame: Buffer,
    mirrored: Buffer,
    joints: Buffer,
    last: Buffer,
    groups: [BindGroup; 3],
    comp: BindGroup,
    mats: Vec<(Buffer, BindGroup)>,
    /// parts whose vertices a face has moved
    shaped: Vec<Option<Buffer>>,
    drawn: bool,
}

impl Kit {
    fn new(
        d: &Device,
        pipes: Arc<Pipes>,
        mesh: Arc<Mesh>,
        targets: Arc<Targets>,
        want: Want,
    ) -> Kit {
        let l = &mesh.loaded;
        let uniform = |n: u64| buffer(d, n, BufferUsages::UNIFORM);
        let frame = uniform(size_of::<FrameU>() as u64);
        let mirrored = uniform(size_of::<FrameU>() as u64);
        let joints = uniform(JOINTS);
        let last = uniform(size_of::<CompU>() as u64);
        let group = |layout: &BindGroupLayout, e: &[BindGroupEntry]| {
            d.create_bind_group(&BindGroupDescriptor {
                label: Some("figure"),
                layout,
                entries: e,
            })
        };
        let full = |u: &Buffer| {
            group(
                &pipes.l0,
                &[
                    entry(0, u.as_entire_binding()),
                    entry(1, joints.as_entire_binding()),
                    entry(2, BindingResource::TextureView(&pipes.map)),
                    entry(3, BindingResource::Sampler(&pipes.cmp)),
                ],
            )
        };
        let groups = [
            full(&frame),
            full(&mirrored),
            group(
                &pipes.l0s,
                &[
                    entry(0, frame.as_entire_binding()),
                    entry(1, joints.as_entire_binding()),
                ],
            ),
        ];
        let comp = group(
            &pipes.lc,
            &[
                entry(0, last.as_entire_binding()),
                entry(1, BindingResource::TextureView(&targets.rs)),
                entry(2, BindingResource::TextureView(&targets.mrs)),
                entry(3, BindingResource::Sampler(&pipes.edge)),
            ],
        );
        let mats = l
            .model
            .mats
            .iter()
            .map(|mt| {
                let u = uniform(PART);
                let tex = mt
                    .tex
                    .and_then(|t| mesh.views.get(t))
                    .unwrap_or(&pipes.white);
                let g = group(
                    &pipes.l1,
                    &[
                        entry(0, u.as_entire_binding()),
                        entry(1, BindingResource::TextureView(tex)),
                        entry(2, BindingResource::Sampler(&pipes.samp)),
                    ],
                );
                (u, g)
            })
            .collect();
        let out = texture(
            d,
            want.w,
            want.h,
            1,
            1,
            TextureFormat::Rgba8Unorm,
            TextureUsages::RENDER_ATTACHMENT
                | TextureUsages::TEXTURE_BINDING
                | TextureUsages::COPY_SRC,
        );
        let dress = want.spec.dress(l);
        Kit {
            live: Live::new_in(l, &dress, pipes.fx.sway),
            dress,
            out_view: out.create_view(&Default::default()),
            out,
            frame,
            mirrored,
            joints,
            last,
            groups,
            comp,
            mats,
            shaped: mesh.parts.iter().map(|_| None).collect(),
            drawn: false,
            want,
            pipes,
            mesh,
            targets,
        }
    }

    /// Poses the figure, writes its uniforms and records its passes. False: the pose is not fit to
    /// be drawn.
    fn draw(
        &mut self,
        d: &Device,
        q: &Queue,
        e: &mut CommandEncoder,
        stage: &Stage,
        play: &Play,
    ) -> bool {
        let l = self.mesh.loaded.clone();
        let m = &l.model;
        let changed = self.live.play(&l, &self.dress, self.want.view, play);
        if changed == Changed::Unfit {
            return false;
        }
        let size = (self.want.w, self.want.h);
        // at the level the place was made for: the mirror image and the shadow's tests follow it too
        let (fx, view) = (self.pipes.fx, self.want.view);
        let shot = self
            .live
            .shot_in(fx, &l, &self.dress, view, stage, play, size);
        if changed == Changed::Face {
            for (i, (u, _)) in self.mats.iter().enumerate() {
                q.write_buffer(
                    u,
                    0,
                    bytemuck::cast_slice(&look::material(
                        m,
                        i,
                        &self.live.face,
                        &self.dress,
                        shot.flat,
                    )),
                );
            }
            for ((p, s), moved) in m
                .parts
                .iter()
                .zip(&mut self.shaped)
                .zip(face::shape(m, &self.live.face))
            {
                *s = moved.map(|v| {
                    let verts: Vec<Vert> = p
                        .verts
                        .iter()
                        .zip(v)
                        .map(|(a, pos)| Vert { pos, ..*a })
                        .collect();
                    let b = s.take().unwrap_or_else(|| {
                        buffer(
                            d,
                            (p.verts.len() * size_of::<Vert>()) as u64,
                            BufferUsages::VERTEX,
                        )
                    });
                    q.write_buffer(&b, 0, bytemuck::cast_slice(&verts));
                    b
                });
            }
        }
        self.uniforms(q, &shot);
        self.record(e, &l, &shot);
        true
    }

    fn uniforms(&self, q: &Queue, f: &Shot) {
        q.write_buffer(&self.joints, 0, bytemuck::cast_slice(&self.live.rig.pal));
        let l = &f.light;
        // the shadow is tested (2 n + 1)^2 times, as far apart that the edge is as wide at each level
        // and as wide as the CPU path's: its step, as a share of its map
        let taps = f.fx.taps as f32;
        let spread = soft::SOFT * 2.0 / soft::SM as f32 / taps;
        let four = |v: Vec3, w: f32| [v.x, v.y, v.z, w];
        let frame = |vp: Mat4, mir: [f32; 4], shadow: f32| FrameU {
            vp: vp.to_cols_array(),
            light_vp: f.light_vp.to_cols_array(),
            v: [
                four(l.key_dir, 0.0),
                four(l.key, shadow),
                four(l.fill_dir, 0.0),
                four(l.fill, 0.0),
                four(l.sky, 0.0),
                four(l.ground, 0.0),
                four(l.rim, l.rim_soft),
                four(f.eye, 0.0),
                four(l.rim_dir, l.rim_back),
                four(l.rim_left, 0.0),
                mir,
            ],
        };
        q.write_buffer(
            &self.frame,
            0,
            bytemuck::bytes_of(&frame(f.vp, [0.0, 1.0, taps, spread], l.shadow)),
        );
        if f.mirror > 0.0 {
            let flip = Mat4::from_scale(Vec3::new(1.0, -1.0, 1.0));
            q.write_buffer(
                &self.mirrored,
                0,
                bytemuck::bytes_of(&frame(
                    f.vp * flip,
                    [f.mirror, f.mirror_len, taps, spread],
                    0.0,
                )),
            );
        }
        let mut blobs = [[0.0, 0.0, 1.0, 1.0]; 10];
        blobs[..6].copy_from_slice(&f.blobs);
        blobs[6..].copy_from_slice(&f.cores);
        let blur = [
            if f.mirror > 0.0 { 1.0 } else { 0.0 },
            3.2 / self.want.w as f32,
            3.2 / self.want.h as f32,
            0.0,
        ];
        q.write_buffer(
            &self.last,
            0,
            bytemuck::bytes_of(&CompU {
                inv: f.vp.inverse().to_cols_array(),
                eye: four(f.eye, f.soft as u8 as f32),
                blob: blobs,
                opt: blur,
            }),
        );
    }

    fn record(&self, e: &mut CommandEncoder, l: &Loaded, f: &Shot) {
        let (t, parts) = (&self.targets, &self.mesh.parts);
        let vertices = |k: usize| self.shaped[k].as_ref().unwrap_or(&parts[k].v).slice(..);
        let shown = |k: &usize| !self.dress.hidden.get(*k).copied().unwrap_or(false);
        if f.light.shadow > 0.0 && f.flat.is_none() {
            let mut rp = e.begin_render_pass(&RenderPassDescriptor {
                label: Some("figure shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &self.pipes.map,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.0),
                        store: StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            rp.set_pipeline(&self.pipes.shadow);
            rp.set_bind_group(0, &self.groups[2], &[]);
            for k in (0..parts.len()).filter(shown).filter(|k| !parts[*k].blend) {
                rp.set_vertex_buffer(0, vertices(k));
                rp.set_index_buffer(parts[k].i.slice(..), IndexFormat::Uint32);
                rp.draw_indexed(0..parts[k].n, 0, 0..1);
            }
        }
        for pass in 0..if f.mirror > 0.0 { 2 } else { 1 } {
            let (color, depth, done) = if pass == 0 {
                (&t.ms, &t.dp, &t.rs)
            } else {
                (&t.mms, &t.mdp, &t.mrs)
            };
            // without multisampling there is nothing to resolve: the picture is drawn straight into
            // the target that is read
            let mut rp = e.begin_render_pass(&RenderPassDescriptor {
                label: Some("figure"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: color.as_ref().unwrap_or(done),
                    depth_slice: None,
                    resolve_target: color.as_ref().map(|_| done),
                    ops: Operations {
                        load: LoadOp::Clear(Color::TRANSPARENT),
                        store: if color.is_some() {
                            StoreOp::Discard
                        } else {
                            StoreOp::Store
                        },
                    },
                })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: depth,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.0),
                        store: StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            rp.set_bind_group(0, &self.groups[pass], &[]);
            let (mut pipe, mut mat) = (usize::MAX, usize::MAX);
            for k in (0..parts.len()).filter(shown) {
                let p = &parts[k];
                let want = pass * 4 + l.model.mats[p.mat].double as usize * 2 + p.blend as usize;
                if want != pipe {
                    rp.set_pipeline(&self.pipes.pipes[want]);
                    pipe = want;
                }
                if p.mat != mat {
                    rp.set_bind_group(1, &self.mats[p.mat].1, &[]);
                    mat = p.mat;
                }
                rp.set_vertex_buffer(0, vertices(k));
                rp.set_index_buffer(p.i.slice(..), IndexFormat::Uint32);
                rp.draw_indexed(0..p.n, 0, 0..1);
            }
        }
        {
            let mut rp = e.begin_render_pass(&RenderPassDescriptor {
                label: Some("figure last pass"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &self.out_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::TRANSPARENT),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            rp.set_pipeline(&self.pipes.comp);
            rp.set_bind_group(0, &self.comp, &[]);
            rp.draw(0..3, 0..1);
        }
        sampled(e, &self.out);
    }

    fn bytes(&self) -> u64 {
        let shaped: u64 = self.shaped.iter().flatten().map(|b| b.size()).sum();
        self.want.w as u64 * self.want.h as u64 * 4
            + size_of::<FrameU>() as u64 * 2
            + JOINTS
            + size_of::<CompU>() as u64
            + PART * self.mats.len() as u64
            + shaped
    }
}

/// Skia reads the picture behind wgpu's back, in the sampled layout (slint-3d.md, section 8).
fn sampled(e: &mut CommandEncoder, t: &Texture) {
    e.transition_resources(
        std::iter::empty(),
        std::iter::once(TextureTransition {
            texture: t,
            selector: None,
            state: TextureUses::RESOURCE,
        }),
    );
}

// ---- what the worker and the window's thread share

#[derive(Default)]
struct Stock {
    /// the level of effects what is made now is made for
    fx: Fx,
    pipes: Option<Arc<Pipes>>,
    meshes: Vec<(FileKey, Weak<Mesh>)>,
    spare: Vec<Arc<Mesh>>,
    targets: Vec<((u32, u32), Weak<Targets>)>,
    /// goes up with `clear`: what was begun before it is thrown away when it comes
    generation: u64,
    /// what could not be made, and why
    wrong: Option<String>,
}

impl Stock {
    fn mesh(&mut self, key: &FileKey) -> Option<Arc<Mesh>> {
        self.meshes.retain(|m| m.1.strong_count() > 0);
        self.meshes
            .iter()
            .find(|m| m.0 == *key)
            .and_then(|m| m.1.upgrade())
    }
    fn target(&mut self, size: (u32, u32)) -> Option<Arc<Targets>> {
        self.targets.retain(|t| t.1.strong_count() > 0);
        self.targets
            .iter()
            .find(|t| t.0 == size)
            .and_then(|t| t.1.upgrade())
    }
}

fn lock(s: &Mutex<Stock>) -> MutexGuard<'_, Stock> {
    s.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Everything a place needs, made on the worker: what is there already is used, what is missing is
/// made.
fn make(
    d: &Device,
    q: &Queue,
    stock: &Mutex<Stock>,
    want: Want,
    generation: u64,
    t: &mut Tools,
) -> Result<Kit, Refused> {
    let loaded = t.load(&want.spec.file)?;
    let failed = |why: String| {
        lock(stock).wrong = Some(why);
        Refused::Failed
    };
    let (pipes, mesh, targets, fx) = {
        let mut s = lock(stock);
        if s.generation != generation {
            return Err(Refused::Stopped);
        }
        (
            s.pipes.clone(),
            s.mesh(&want.spec.file),
            s.target((want.w, want.h)),
            s.fx,
        )
    };
    let pipes = match pipes {
        Some(p) => p,
        None => Arc::new(guarded(d, || Pipes::new(d, q, fx)).map_err(failed)?),
    };
    t.stop.ok()?;
    let mesh = match mesh {
        Some(m) => m,
        None => Arc::new(guarded(d, || Mesh::new(d, q, loaded, &t.stop)).map_err(failed)??),
    };
    let targets = match targets {
        Some(x) => x,
        None => Arc::new(guarded(d, || Targets::new(d, want.w, want.h, fx)).map_err(failed)?),
    };
    t.stop.ok()?;
    {
        let mut s = lock(stock);
        if s.generation != generation {
            return Err(Refused::Stopped);
        }
        s.pipes = Some(pipes.clone());
        if s.mesh(&want.spec.file).is_none() {
            s.meshes
                .push((want.spec.file.clone(), Arc::downgrade(&mesh)));
            s.spare.insert(0, mesh.clone());
            s.spare.truncate(SPARE);
        }
        if s.target((want.w, want.h)).is_none() {
            s.targets.push(((want.w, want.h), Arc::downgrade(&targets)));
        }
    }
    guarded(d, || Kit::new(d, pipes, mesh, targets, want)).map_err(failed)
}

// ---- the card's half of the host

#[derive(Default)]
struct Seat {
    /// what is drawn
    kit: Option<Box<Kit>>,
    /// what has come from the worker and was not asked for again yet
    made: Option<Box<Kit>>,
    /// The picture that is shown: that of the last kit that has drawn one. A new kit's is empty
    /// until its first picture.
    shown: Option<(u64, Texture)>,
    pending: Option<u64>,
    failed: Option<Want>,
}

enum For {
    Seat(PlaceId, Want),
    Still(StillId),
}

/// a picture on its way back
struct Back {
    id: StillId,
    buf: Buffer,
    w: u32,
    h: u32,
    /// 0 under way, 1 there, 2 failed
    state: Arc<AtomicU8>,
}

/// What the card holds and has done: for the tests and for the app's notes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Holds {
    pub seats: usize,
    pub kits: usize,
    pub meshes: usize,
    pub targets: usize,
    pub pipes: bool,
    /// bytes of buffers and pictures that are ours
    pub bytes: u64,
    /// submits since the beginning
    pub submits: u64,
    /// pictures since the beginning
    pub pictures: u64,
}

pub struct Gpu {
    dev: Device,
    q: Queue,
    worker: Worker,
    stock: Arc<Mutex<Stock>>,
    stage: Stage,
    side: u32,
    seats: HashMap<PlaceId, Seat>,
    at: HashMap<u64, For>,
    backs: Vec<Back>,
    enc: Option<CommandEncoder>,
    fault: Option<Fault>,
    key: u64,
    which: u64,
    submits: u64,
    pictures: u64,
}

impl Gpu {
    /// On Slint's device: `GraphicsAPI::WGPU30 { device, queue, .. }` in
    /// `RenderingState::RenderingSetup`. Makes nothing yet.
    pub fn new(device: Device, queue: Queue, worker: Worker, stage: Stage) -> Gpu {
        let side = device.limits().max_texture_dimension_2d;
        Gpu {
            dev: device,
            q: queue,
            worker,
            stock: Arc::default(),
            stage,
            side,
            seats: HashMap::new(),
            at: HashMap::new(),
            backs: vec![],
            enc: None,
            fault: None,
            key: 0,
            which: 0,
            submits: 0,
            pictures: 0,
        }
    }

    /// Can this device draw figures? Slint asks for few limits; ours are far below them.
    pub fn fits(device: &Device) -> bool {
        let l = device.limits();
        JOINTS <= l.max_uniform_buffer_binding_size
            && size_of::<Vert>() as u32 <= l.max_vertex_buffer_array_stride
            && l.max_texture_dimension_2d >= crate::limits::PICTURE_KEPT
            && l.max_bind_groups >= 2
            && l.max_vertex_attributes >= 6
    }

    pub fn holds(&self) -> Holds {
        let s = lock(&self.stock);
        let meshes: Vec<Arc<Mesh>> = s.meshes.iter().filter_map(|m| m.1.upgrade()).collect();
        let targets: Vec<Arc<Targets>> = s.targets.iter().filter_map(|t| t.1.upgrade()).collect();
        let kits: Vec<&Kit> = self
            .seats
            .values()
            .flat_map(|s| [&s.kit, &s.made])
            .flatten()
            .map(|k| &**k)
            .collect();
        let map = if s.pipes.is_some() {
            s.fx.map as u64 * s.fx.map as u64 * 4
        } else {
            0
        };
        Holds {
            seats: self.seats.len(),
            kits: kits.len(),
            meshes: meshes.len(),
            targets: targets.len(),
            pipes: s.pipes.is_some(),
            bytes: map
                + meshes.iter().map(|m| m.bytes).sum::<u64>()
                + targets.iter().map(|t| t.bytes).sum::<u64>()
                + kits.iter().map(|k| k.bytes()).sum::<u64>(),
            submits: self.submits,
            pictures: self.pictures,
        }
    }

    fn push(&mut self, whom: For, foreign: bool, work: Work) -> u64 {
        self.key += 1;
        self.at.insert(self.key, whom);
        self.worker.push(Task::Work(self.key, foreign, work));
        self.key
    }

    fn submit(&mut self, e: CommandEncoder) {
        if let Err(why) = guarded(&self.dev, || self.q.submit([e.finish()])) {
            self.fault = Some(Fault::Card(why));
        }
        self.submits += 1;
    }

    // ---- what the bridge calls

    /// after `Host::before`: everything that was drawn goes to the card in one go
    pub fn flush(&mut self) {
        if let Some(e) = self.enc.take() {
            self.submit(e);
        }
    }

    /// the picture of a place, and a number that changes when it is another texture
    pub fn picture(&self, p: PlaceId) -> Option<(u64, &Texture)> {
        self.seats.get(&p)?.shown.as_ref().map(|(n, t)| (*n, t))
    }

    pub fn set_stage(&mut self, s: Stage) {
        self.stage = s;
    }

    /// The level of effects: what the card has made at the old one goes (the host asks for the
    /// pictures again). The figures' multisampling, the shadow map and the sway follow it.
    pub fn set_effects(&mut self, e: Effects) {
        self.set_fx(e.fx());
    }

    /// The same for any single knob (the measuring tests turn them one by one).
    pub fn set_fx(&mut self, fx: Fx) {
        if lock(&self.stock).fx == fx {
            return;
        }
        lock(&self.stock).fx = fx;
        self.clear();
    }

    /// what went wrong since the last question
    pub fn fault(&mut self) -> Option<Fault> {
        self.fault.take()
    }

    /// the answer to a piece of work; a still if it was one that was read back
    pub fn answer(
        &mut self,
        key: u64,
        result: Result<Made, Refused>,
    ) -> Option<(StillId, Result<Still, Refused>)> {
        match self.at.remove(&key)? {
            For::Still(id) => {
                let still = result.and_then(|b| b.downcast::<Still>().map_err(|_| Refused::Failed));
                Some((id, still.map(|s| *s)))
            }
            For::Seat(p, want) => {
                let seat = self.seats.get_mut(&p)?;
                if seat.pending != Some(key) {
                    return None;
                }
                seat.pending = None;
                match result.and_then(|b| b.downcast::<Kit>().map_err(|_| Refused::Failed)) {
                    Ok(kit) => seat.made = Some(kit),
                    Err(_) => seat.failed = Some(want),
                }
                if let Some(why) = lock(&self.stock).wrong.take() {
                    self.fault.get_or_insert(Fault::Place(why));
                }
                None
            }
        }
    }

    /// Pictures on their way back: what has come goes to the worker, what failed is named. True
    /// while some are under way: call it again in a few milliseconds.
    pub fn poll(&mut self) -> (bool, Vec<StillId>) {
        if self.backs.is_empty() {
            return (false, vec![]);
        }
        let gone = guarded(&self.dev, || self.dev.poll(PollType::Poll)).err();
        if let Some(why) = gone {
            self.fault = Some(Fault::Card(why));
        }
        let mut lost = vec![];
        for b in std::mem::take(&mut self.backs) {
            match b.state.load(Ordering::Acquire) {
                0 => self.backs.push(b),
                1 => {
                    let Back { id, buf, w, h, .. } = b;
                    let d = self.dev.clone();
                    let work = move |_: &mut Tools| {
                        let s = guarded(&d, || unpack(&buf, w, h));
                        s.map_err(|_| Refused::Failed)?.map(|s| Box::new(s) as Made)
                    };
                    self.push(For::Still(id), false, Box::new(work));
                }
                _ => lost.push(b.id),
            }
        }
        (!self.backs.is_empty(), lost)
    }
}

/// records the copy of a picture into a buffer that can be read
fn copy_of(d: &Device, t: &Texture, w: u32, h: u32) -> (Buffer, CommandEncoder) {
    let row = row_bytes(w);
    let buf = d.create_buffer(&BufferDescriptor {
        label: Some("figure back"),
        size: row as u64 * h as u64,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut e = d.create_command_encoder(&Default::default());
    e.copy_texture_to_buffer(
        t.as_image_copy(),
        TexelCopyBufferInfo {
            buffer: &buf,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    sampled(&mut e, t);
    (buf, e)
}

/// the rows of a picture without the bytes that fill them up to 256
fn unpack(buf: &Buffer, w: u32, h: u32) -> Result<Still, Refused> {
    let row = row_bytes(w) as usize;
    let mut px = Vec::with_capacity(w as usize * h as usize * 4);
    {
        let m = buf
            .slice(..)
            .get_mapped_range()
            .map_err(|_| Refused::Failed)?;
        for y in 0..h as usize {
            px.extend_from_slice(
                m.get(y * row..y * row + w as usize * 4)
                    .ok_or(Refused::Failed)?,
            );
        }
    }
    buf.unmap();
    Ok(Still { w, h, px })
}

impl Renderer for Gpu {
    fn prepare(&mut self, p: PlaceId, spec: &Spec, view: View, w: u32, h: u32) -> Ready {
        if w == 0 || h == 0 || w > self.side || h > self.side {
            return Ready::No;
        }
        let seat = self.seats.entry(p).or_default();
        let is = |k: &Option<Box<Kit>>| {
            k.as_ref().is_some_and(|k| {
                k.want.view == view && (k.want.w, k.want.h) == (w, h) && k.want.spec == *spec
            })
        };
        if is(&seat.kit) {
            return Ready::Yes;
        }
        if is(&seat.made) {
            seat.kit = seat.made.take();
            return Ready::Yes;
        }
        seat.made = None;
        if seat
            .failed
            .as_ref()
            .is_some_and(|f| f.view == view && (f.w, f.h) == (w, h) && f.spec == *spec)
        {
            return Ready::No;
        }
        // one piece of work at a time for a place: a picture that grows step by step does not fill
        // the queue with its steps
        if seat.pending.is_none() {
            let want = Want {
                spec: spec.clone(),
                view,
                w,
                h,
            };
            let foreign = matches!(spec.file, FileKey::User(..));
            let (d, q, stock, generation) = (
                self.dev.clone(),
                self.q.clone(),
                self.stock.clone(),
                lock(&self.stock).generation,
            );
            let mine = want.clone();
            let key = self.push(
                For::Seat(p, want),
                foreign,
                Box::new(move |t| {
                    make(&d, &q, &stock, mine, generation, t).map(|k| Box::new(k) as Made)
                }),
            );
            self.seats.entry(p).or_default().pending = Some(key);
        }
        Ready::Wait
    }

    fn clips(&self, p: PlaceId) -> (Vec<ClipInfo>, Option<usize>) {
        match self.seats.get(&p).and_then(|s| s.kit.as_ref()) {
            Some(k) => k.mesh.loaded.clips_of(&k.dress),
            None => (vec![], None),
        }
    }

    fn draw(&mut self, p: PlaceId, play: &Play) -> bool {
        let Some(seat) = self.seats.get_mut(&p) else {
            return false;
        };
        let Some(k) = seat.kit.as_mut() else {
            return false;
        };
        let (d, enc) = (&self.dev, &mut self.enc);
        match guarded(d, || {
            let e = enc.get_or_insert_with(|| d.create_command_encoder(&Default::default()));
            k.draw(d, &self.q, e, &self.stage, play)
        }) {
            Ok(true) => {}
            Ok(false) => return false,
            Err(why) => {
                self.fault = Some(Fault::Card(why));
                return false;
            }
        }
        if !k.drawn {
            k.drawn = true;
            self.which += 1;
            seat.shown = Some((self.which, k.out.clone()));
        }
        self.pictures += 1;
        true
    }

    fn read_back(&mut self, p: PlaceId, as_still: StillId) -> bool {
        self.flush();
        let Some(k) = self
            .seats
            .get(&p)
            .and_then(|s| s.kit.as_ref())
            .filter(|k| k.drawn)
        else {
            return false;
        };
        let (w, h) = (k.want.w, k.want.h);
        let Ok((buf, e)) = guarded(&self.dev, || copy_of(&self.dev, &k.out, w, h)) else {
            return false;
        };
        self.submit(e);
        let state = Arc::new(AtomicU8::new(0));
        let s = state.clone();
        let mapped = guarded(&self.dev, || {
            buf.slice(..).map_async(MapMode::Read, move |r| {
                s.store(if r.is_ok() { 1 } else { 2 }, Ordering::Release)
            })
        });
        if mapped.is_err() {
            state.store(2, Ordering::Release);
        }
        self.backs.push(Back {
            id: as_still,
            buf,
            w,
            h,
            state,
        });
        true
    }

    fn free(&mut self, p: PlaceId) {
        self.flush();
        self.seats.remove(&p);
        self.at
            .retain(|_, f| !matches!(f, For::Seat(x, _) if *x == p));
    }

    fn clear(&mut self) {
        self.enc = None;
        self.seats.clear();
        self.backs.clear();
        self.at.clear();
        {
            let mut s = lock(&self.stock);
            let generation = s.generation + 1;
            *s = Stock {
                generation,
                fx: s.fx,
                ..Stock::default()
            };
        }
        // what nobody holds any more is given back by the next look at the device; nothing is
        // submitted for it
        let _ = guarded(&self.dev, || self.dev.poll(PollType::Poll));
    }
}
