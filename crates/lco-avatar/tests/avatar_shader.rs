//! The shader and the numbers that are handed to it, without a card: naga (which wgpu uses itself)
//! reads and checks `shade.wgsl`, and what it says about the layout of the uniforms has to be what
//! the Rust side writes.
use lco_avatar::gpu::{CompU, FrameU, JOINTS, PART, SHADER};
use lco_avatar::limits;
use lco_avatar::model::Vert;
use naga::valid::{Capabilities, ModuleInfo, ValidationFlags, Validator};
use naga::{AddressSpace, Binding, Module, ShaderStage, TypeInner};

fn shader() -> (Module, ModuleInfo) {
    let m = naga::front::wgsl::parse_str(SHADER)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(SHADER)));
    let i = Validator::new(ValidationFlags::all(), Capabilities::empty())
        .validate(&m)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(SHADER)));
    (m, i)
}

fn uniform(m: &Module, name: &str) -> (u32, u32, naga::Handle<naga::Type>) {
    let (_, v) = m
        .global_variables
        .iter()
        .find(|(_, v)| v.name.as_deref() == Some(name))
        .unwrap_or_else(|| panic!("no {name}"));
    let b = v.binding.expect("a binding");
    assert_eq!(v.space, AddressSpace::Uniform, "{name}");
    (b.group, b.binding, v.ty)
}

fn size(m: &Module, t: naga::Handle<naga::Type>) -> u64 {
    m.types[t].inner.size(m.to_ctx()) as u64
}

/// name and byte of every member
fn members(m: &Module, t: naga::Handle<naga::Type>) -> Vec<(String, u32)> {
    match &m.types[t].inner {
        TypeInner::Struct { members, .. } => members
            .iter()
            .map(|x| (x.name.clone().unwrap_or_default(), x.offset))
            .collect(),
        x => panic!("{x:?}"),
    }
}

#[test]
fn avatar_shader_is_sound() {
    let (m, _) = shader();
    let mut have: Vec<(&str, ShaderStage)> = m
        .entry_points
        .iter()
        .map(|e| (e.name.as_str(), e.stage))
        .collect();
    have.sort_by_key(|e| e.0);
    assert_eq!(
        have,
        [
            ("fs", ShaderStage::Fragment),
            ("qfs", ShaderStage::Fragment),
            ("qvs", ShaderStage::Vertex),
            ("vs", ShaderStage::Vertex),
            ("vs_shadow", ShaderStage::Vertex)
        ]
    );
}

#[test]
fn avatar_shader_uniforms_are_those_the_crate_writes() {
    let (m, _) = shader();
    let (g, b, t) = uniform(&m, "fr");
    assert_eq!((g, b, size(&m, t)), (0, 0, size_of::<FrameU>() as u64));
    // two matrices and eleven rows of four, in the order of `FrameU::v`
    let want = [
        ("vp", 0),
        ("light_vp", 64),
        ("key_dir", 128),
        ("key", 144),
        ("fill_dir", 160),
        ("fill", 176),
        ("sky", 192),
        ("ground", 208),
        ("rim", 224),
        ("eye", 240),
        ("rimd", 256),
        ("riml", 272),
        ("mir", 288),
    ];
    assert_eq!(members(&m, t), want.map(|(n, o)| (n.to_string(), o)));
    let (g, b, t) = uniform(&m, "joints");
    assert_eq!((g, b, size(&m, t)), (0, 1, JOINTS));
    assert_eq!(
        JOINTS,
        limits::JOINTS as u64 * size_of::<[f32; 12]>() as u64
    );
    let (g, b, t) = uniform(&m, "pt");
    assert_eq!((g, b, size(&m, t)), (1, 0, PART));
    assert_eq!(
        PART,
        size_of::<[f32; lco_avatar::look::PART_FLOATS]>() as u64
    );
    assert_eq!(
        members(&m, t),
        [
            ("color", 0),
            ("uv", 16),
            ("flags", 32),
            ("p", 48),
            ("shade", 64),
            ("q", 80),
            ("g", 96),
            ("r", 112),
            ("s", 128),
            ("own", 144),
            ("front", 160),
            ("rear", 176)
        ]
        .map(|(n, o)| (n.to_string(), o))
    );
    let (g, b, t) = uniform(&m, "cm");
    assert_eq!((g, b, size(&m, t)), (0, 0, size_of::<CompU>() as u64));
    assert_eq!(
        members(&m, t),
        [("inv_vp", 0), ("eye", 64), ("blob", 80), ("opt", 240)].map(|(n, o)| (n.to_string(), o))
    );
}

/// What the Rust side writes to `FrameU::v` in order, read from its source: key_dir, key, fill_dir,
/// ...
#[test]
fn avatar_shader_frame_is_written_in_the_shaders_order() {
    let src = include_str!("../src/gpu.rs");
    let at = src
        .find("let frame = |vp: Mat4")
        .expect("where the frame is written");
    let body = &src[at..at + src[at..].find("};").expect("its end")];
    let mut last = 0;
    for s in [
        "four(l.key_dir, 0.0)",
        "four(l.key, shadow)",
        "four(l.fill_dir",
        "four(l.fill,",
        "four(l.sky",
        "four(l.ground",
        "four(l.rim, l.rim_soft)",
        "four(f.eye",
        "four(l.rim_dir, l.rim_back)",
        "four(l.rim_left, 0.0)",
        "mir,",
    ] {
        let i = body.find(s).unwrap_or_else(|| panic!("{s} is not written"));
        assert!(i > last, "{s} is not where the shader reads it");
        last = i;
    }
}

#[test]
fn avatar_shader_reads_the_vertices_as_they_are() {
    let (m, _) = shader();
    for name in ["vs", "vs_shadow"] {
        let e = m
            .entry_points
            .iter()
            .find(|e| e.name == name)
            .expect("the entry point");
        let v = e
            .function
            .arguments
            .iter()
            .find(|a| matches!(m.types[a.ty].inner, TypeInner::Struct { .. }))
            .expect("the vertex");
        let TypeInner::Struct { members, .. } = &m.types[v.ty].inner else {
            unreachable!()
        };
        let have: Vec<(u32, u32)> = members
            .iter()
            .map(|x| match x.binding {
                Some(Binding::Location { location, .. }) => {
                    (location, m.types[x.ty].inner.size(m.to_ctx()))
                }
                _ => panic!("no place"),
            })
            .collect();
        // pos, normal, picture, colour, joints, weights: 3, 3, 2, 4, 4, 4 numbers once they are
        // unpacked
        assert_eq!(have, [(0, 12), (1, 12), (2, 8), (3, 16), (4, 16), (5, 16)]);
    }
    assert_eq!(size_of::<Vert>(), 52);
    let v = Vert::default();
    let at = |p: *const u8| p as usize - (&raw const v) as usize;
    // Float32x3, Float32x3, Float32x2, Unorm8x4, Uint16x4, Unorm16x4, one behind the other
    let have = [
        at((&raw const v.pos).cast()),
        at((&raw const v.nrm).cast()),
        at((&raw const v.uv).cast()),
        at((&raw const v.col).cast()),
        at((&raw const v.joint).cast()),
        at((&raw const v.weight).cast()),
    ];
    assert_eq!(have, [0, 12, 24, 32, 36, 44]);
}

/// Slint makes its device with few limits when the app says nothing else (`WGPUSettings`: those of
/// WebGL 2, with the card's own sizes of pictures). Everything here has to fit even into those.
#[test]
fn avatar_shader_fits_the_smallest_device() {
    let l = wgpu::Limits::downlevel_webgl2_defaults();
    assert!(
        JOINTS <= l.max_uniform_buffer_binding_size,
        "{}",
        l.max_uniform_buffer_binding_size
    );
    assert!((size_of::<FrameU>() as u64) <= l.max_uniform_buffer_binding_size);
    assert!(size_of::<Vert>() as u32 <= l.max_vertex_buffer_array_stride);
    assert!(l.max_bind_groups >= 2 && l.max_vertex_attributes >= 6 && l.max_vertex_buffers >= 1);
    let (m, _) = shader();
    for stage in [ShaderStage::Vertex, ShaderStage::Fragment] {
        for e in m.entry_points.iter().filter(|e| e.stage == stage) {
            let info = shader().1;
            let i = m
                .entry_points
                .iter()
                .position(|x| x.name == e.name)
                .expect("it");
            let used = |f: &dyn Fn(&naga::GlobalVariable) -> bool| {
                m.global_variables
                    .iter()
                    .filter(|(h, v)| !info.get_entry_point(i)[*h].is_empty() && f(v))
                    .count() as u32
            };
            assert!(
                used(&|v| v.space == AddressSpace::Uniform)
                    <= l.max_uniform_buffers_per_shader_stage,
                "{}",
                e.name
            );
            assert!(
                used(&|v| matches!(m.types[v.ty].inner, TypeInner::Image { .. }))
                    <= l.max_sampled_textures_per_shader_stage,
                "{}",
                e.name
            );
            assert!(
                used(&|v| matches!(m.types[v.ty].inner, TypeInner::Sampler { .. }))
                    <= l.max_samplers_per_shader_stage,
                "{}",
                e.name
            );
        }
    }
    let between: u32 = m
        .entry_points
        .iter()
        .filter(|e| e.name == "vs")
        .map(
            |e| match &m.types[e.function.result.as_ref().expect("a result").ty].inner {
                TypeInner::Struct { members, .. } => members
                    .iter()
                    .filter(|x| matches!(x.binding, Some(Binding::Location { .. })))
                    .count() as u32,
                _ => 0,
            },
        )
        .sum();
    assert!(
        between <= 8,
        "{between} numbers go from the vertices to the pixels"
    );
}

/// The same light on both paths: the numbers that are written down twice (shader and soft.rs) are
/// the same.
#[test]
fn avatar_shader_and_the_cpu_share_their_numbers() {
    // (the numbers of the eyes' highlight are the look's: soft.rs reads them from look.rs)
    let cpu = concat!(
        include_str!("../src/soft.rs"),
        include_str!("../src/look.rs")
    );
    let flat = |s: &str| s.split_whitespace().collect::<String>();
    let (w, c) = (flat(SHADER), flat(cpu));
    for (in_shader, in_cpu) in [
        (
            "vec3<f32>(0.26),vec3<f32>(0.44,0.31,0.26)",
            "Vec3::splat(0.26).lerp(Vec3::new(0.44,0.31,0.26),sk)",
        ),
        ("smoothstep(-0.5,0.15,ndl)", "smooth(-0.5,0.15,ndl)"),
        (
            "clamp((dot(n,fr.fill_dir.xyz)+0.4)/1.4,0.0,1.0)",
            "((n.dot(l.fill_dir)+0.4)/1.4).clamp(0.0,1.0)",
        ),
        (
            "smoothstep(0.0,fr.rim.w,dot(n,fr.rimd.xyz))+fr.rimd.w*smoothstep(0.0,fr.rim.w,dot(n,fr.riml.xyz))",
            "edge(l.rim_dir)+l.rim_back*edge(l.rim_left)",
        ),
        (
            "smoothstep(0.0,fr.rim.w,",
            "smooth(0.0,l.rim_soft,n.dot(d))",
        ),
        (
            "side*smoothstep(0.40,0.85,ao)",
            "mix(&t.open)*smooth(0.40,0.85,ao)",
        ),
        (
            "select(1.0,clamp(i.col.b/max(i.col.r,0.04),0.0,1.0),pt.flags.w>0.5)",
            "(col[2]asf32/(col[0]asf32).max(10.0)).min(1.0)",
        ),
        (
            "select(s*s,d*d*(3.0-2.0*d),e.w>0.0)",
            "ife[3]>0.0{d*d*(3.0-2.0*d)}else{s*s}",
        ),
        (
            "clamp((1.0-length(x))/(1.0-e.w),0.0,1.0)",
            "((1.0-q.length())/(1.0-e[3])).clamp(0.0,1.0)",
        ),
        (
            "pow(ao,0.62),pow(ao,1.05),pow(ao,1.2)",
            "ao.powf(0.62),ao.powf(1.05),ao.powf(1.2)",
        ),
        ("mix(vec3<f32>(1.0),aoc,0.45)", "Vec3::ONE.lerp(aoc,0.45)"),
        ("(base*0.72+0.28)", "(base*0.72+0.28)"),
        (
            "1.0-smoothstep(0.30,0.60,abs(dot(own,v))-ndv)",
            "1.0-smooth(0.30,0.60,t.own.dot(v).abs()-ndv)",
        ),
        ("q.z-0.0035", "q.z-0.0035"),
        // the card's step between two taps comes with the frame: the CPU's step as a share of its
        // map, which gpu.rs reads from soft.rs (below)
        ("*t,q.z-0.0035", "pubconstSOFT:f32=1.6;"),
        ("i32(fr.mir.z)", "step=SOFT*2.0/taps"),
        // the light dot that the lid pictures carry and that is taken out
        (
            "t.a*=1.0-smoothstep(0.025,0.05,dot(t.rgb,vec3<f32>(0.3,0.59,0.11)));",
            "tx.w*=lid_kept(tx.truncate());",
        ),
        ("smoothstep(0.025,0.05,", "LID_LIGHT:[f32;2]=[0.025,0.05];"),
        (
            "dot(t.rgb,vec3<f32>(0.3,0.59,0.11))",
            "rgb.dot(Vec3::new(0.3,0.59,0.11))",
        ),
        // the catch-light: where it is comes with the material, on both paths
        (
            "(tf-vec2<f32>(pt.g.w,0.398))*vec2<f32>(128.0,64.0)",
            "(tf-Vec2::new(u[27],CATCH[1]))*Vec2::from(CELL)",
        ),
        (
            "(1.0-smoothstep(1.7,3.1,length(dd)))*0.85*t.a",
            "(1.0-smooth(CATCH[2],CATCH[3],dd.length()))*CATCH[4]*tx.w",
        ),
        ("if(pt.g.w>0.0){", "ifu[27]>0.0{"),
        ("if(pt.g.w<-0.5){", "ifu[27]<-0.5{"),
        (
            "vec2<f32>(pt.g.w,0.398))*vec2<f32>(128.0,64.0)",
            "CATCH:[f32;5]=[0.0412,0.398,1.7,3.1,0.85];",
        ),
        ("vec2<f32>(128.0,64.0)", "CELL:[f32;2]=[128.0,64.0];"),
        ("s/f32((2*r+1)*(2*r+1))", "s/((2*taps+1)*(2*taps+1))"),
        ("pow(1.0-ndv,2.5)", "(1.0-ndv).powf(2.5)"),
        (
            "vec3<f32>(0.25,0.9,0.45)+v*0.6",
            "Vec3::new(0.25,0.9,0.45)+v*0.6",
        ),
        ("mix(0.25,1.0,sh)", "(0.25+0.75*sh)"),
        ("min(sh+0.10,1.0)", "(sh+0.10).min(1.0)"),
        ("(1.0+x*0.62)", "(Vec3::ONE+x*0.62)"),
        ("wp+n*0.012", "wp+n*0.012"),
        (
            "smoothstep(0.0,0.10,q.uv.x)*smoothstep(0.0,0.10,1.0-q.uv.x)*smoothstep(0.0,0.06,1.0-q.uv.y)",
            "edge(0.10,ux)*edge(0.10,1.0-ux)*edge(0.06,1.0-uy)",
        ),
        (
            "smoothstep(0.0,0.03,q.uv.x)*smoothstep(0.0,0.03,1.0-q.uv.x)*smoothstep(0.0,0.015,q.uv.y)",
            "edge(0.03,ux)*edge(0.03,1.0-ux)*edge(0.015,uy)",
        ),
        ("over(f*mix(1.0,soft,cm.eye.w),under)", "iff.soft{"),
        (
            "smoothstep(-1.0+pt.shade.w,1.0-pt.shade.w+0.001,ndl+pt.q.y)",
            "smooth(-1.0+u[19],1.0-u[19]+0.001,ndl+u[21])",
        ),
    ] {
        assert!(
            w.contains(in_shader),
            "the shader has another number: {in_shader}"
        );
        assert!(c.contains(in_cpu), "soft.rs has another number: {in_cpu}");
    }
    // The card takes what the level of effects means from the same places as the CPU path: the
    // picture's numbers at the level its place was made for (not at the full one: then the mirror
    // image and the shadow's 25 tests stayed on in the light level), and the step between two tests
    // of the shadow from soft.rs.
    let card = flat(include_str!("../src/gpu.rs"));
    for has in [
        "let(fx,view)=(self.pipes.fx,self.want.view);",
        ".shot_in(fx,&l,&self.dress,view,stage,play,size);",
        "letspread=soft::SOFT*2.0/soft::SMasf32/taps;",
        "[0.0,1.0,taps,spread]",
        "[f.mirror,f.mirror_len,taps,spread]",
    ] {
        assert!(card.contains(has), "gpu.rs: {has}");
    }
    assert!(!card.contains(".shot(&l"), "gpu.rs draws at the full level");
}

/// The same patterns on both paths: every number that pattern.rs has by name stands in the shader as well.
#[test]
fn avatar_shader_and_the_cpu_draw_the_same_patterns() {
    let flat = |s: &str| s.split_whitespace().collect::<String>();
    let (w, c) = (flat(SHADER), flat(include_str!("../src/pattern.rs")));
    for (in_shader, in_cpu) in [
        (
            "letto=select(12.0,8.0,dots)/TAU;letside=",
            "ROUND:[[f32;3];2]=[[12.0,5.0,6.0],[8.0,4.0,4.0]];",
        ),
        (
            "letto=select(12.0,8.0,dots)/TAU;letdown=",
            "[[12.0,5.0,6.0],[8.0,4.0,4.0]]",
        ),
        (
            "letto=select(6.0,4.0,dots)/TAU;",
            "[[12.0,5.0,6.0],[8.0,4.0,4.0]]",
        ),
        (
            "letto=select(5.0,4.0,dots)/TAU;",
            "[[12.0,5.0,6.0],[8.0,4.0,4.0]]",
        ),
        (
            "wave(t.s/0.072-0.25,fs/0.072)",
            "ALONG:[f32;2]=[0.072,0.112];",
        ),
        (
            "wave(t.s/0.072-0.25,fs/0.072)",
            "wave(t.s/ALONG[0]-0.25,fs/ALONG[0])",
        ),
        ("vec2<f32>(t.wide,0.112)", "[0.072,0.112]"),
        ("(t.s-0.035)/0.112", "FIRST:f32=0.035;"),
        (
            "letx=abs(q.x)/0.160;lety=q.z/0.125;",
            "TRUNK:[f32;2]=[0.160,0.125];",
        ),
        (
            "letx=abs(off)/0.078;lety=abs(q.z-at.z)/0.078;",
            "LEG:f32=0.078;",
        ),
        (
            "letdeep=0.115-abs(q.z);",
            "letdeep=TRUNK[1]-0.01-q.z.abs();",
        ),
        (
            "smoothstep(at.y-0.09,at.y+0.02,q.y)",
            "(lo,hi)=(at.y-0.09,at.y+0.02);",
        ),
        (
            "slope(at.y-0.09,at.y+0.02,q.y)",
            "(lo,hi)=(at.y-0.09,at.y+0.02);",
        ),
        ("letridge=0.7*up*up*(3.0-2.0*up);", "RIDGE:f32=0.7;"),
        (
            "letdh=0.7*up*(1.0-up)*6.0/0.11*open+ridge*shut;",
            "RIDGE*up*(1.0-up)*6.0/0.11*open+ridge*shut;",
        ),
        // a hood that is up, a long coat and a poncho
        (
            "smoothstep(high()+0.09,high()+0.20,q.y)",
            "HOOD:[f32;2]=[0.09,0.20];",
        ),
        (
            "slope(high()+0.09,high()+0.20,q.y)",
            "HOOD:[f32;2]=[0.09,0.20];",
        ),
        ("high()-0.085", "NECK:f32=0.085;"),
        (
            "select(0.0,10.0,pt.s.w==0.0||pt.s.w==0.5)",
            "self.at.y+ifnone{10.0}else{0.0}",
        ),
        ("vec3<f32>(v.uv.x,0.0,v.uv.y),pt.s.w==0.5)", "COAT:f32=0.5;"),
        (
            "if(pt.s.w<0.0){k=1.0;dk=0.0;}",
            "ifself.form<0.0{(1.0,0.0)}",
        ),
        ("(at.y-0.05))/0.11", "(at.y-0.05))/0.11"),
        (
            "smoothstep(at.y-0.16,at.y-0.06,q.y)",
            "(lo,hi)=(at.y-0.16,at.y-0.06);",
        ),
        (
            "slope(at.y-0.16,at.y-0.06,q.y)",
            "(lo,hi)=(at.y-0.16,at.y-0.06);",
        ),
        (
            "select(1.0/3.0,0.25,dots)*0.5*TAU/f",
            "ifself.kind>3.5{0.25}else{1.0/3.0}*PI/f",
        ),
        ("0.72+5.0*down*down", "FLARE:[f32;2]=[0.72,5.0];"),
        ("-2.0*x*y*5.0*down/deep", "-2.0*x*y*FLARE[1]*down/deep"),
        ("(q.z+0.017)/deep", "HANG:f32=0.017;"),
        ("(0.13+0.42*down)/to", "GIRTH:[f32;2]=[0.13,0.42];"),
        ("*to+0.5,", "*to+0.5,"),
        ("pt.s.y-0.075+0.0175-q.y", "PIT:f32=0.075;"),
        ("l/0.035", "BEND:f32=0.035;"),
        (
            "0.0175*d*d+max(l-0.035,0.0)",
            "0.5*BEND*d*d+(l-BEND).max(0.0)",
        ),
        (
            "min(h.x+0.5*f,0.005)-max(h.x-0.5*f,-0.005)",
            "SEAM:f32=0.005;",
        ),
        ("-size+0.014;", "CORNER:f32=0.014;"),
        (
            "min(max(d.x,d.y),0.0)-0.014;",
            "d.max_element().min(0.0)-CORNER",
        ),
        (
            "0.0235*clamp(5.0*room/0.0235-4.0,0.0,1.0)",
            "DOT:f32=0.0235;",
        ),
        (
            "0.0235*clamp(5.0*room/0.0235-4.0,0.0,1.0)",
            "DOT*(5.0*room/DOT-4.0).clamp(0.0,1.0)",
        ),
        (
            "clamp((size-far)/max(f,1e-5)+0.5,0.0,1.0)*min(size/max(f,1e-5),1.0)",
            "((dot-far)/f.max(1e-5)+0.5).clamp(0.0,1.0)*(dot/f.max(1e-5)).min(1.0)",
        ),
        (
            "min(TAU*size*size/(t.wide*0.112),1.0)",
            "(TAU*dot*dot/(t.wide*ALONG[1])).min(1.0)",
        ),
        ("vec2<f32>(v+s-2.0*v*s,v*s)", "Vec2::new(v+s-2.0*v*s,v*s)"),
        (
            "mix(c,0.5,smoothstep(0.25,0.5,f))",
            "c+(0.5-c)*smooth(0.25,0.5,f)",
        ),
        (
            "letm=vec3<f32>(19.5,25.5,19.5);",
            "BLOTCH:[f32;3]=[19.5,25.5,19.5];",
        ),
        (
            "noise(q*m)*0.8+noise(q*m*2.3+17.0)*0.2",
            "noise(p)*0.8+noise(p*2.3+17.0)*0.2",
        ),
        (
            "n-vec3<f32>(0.60,0.60,0.56)",
            "PATCH:[f32;3]=[0.60,0.60,0.56];",
        ),
        (
            "mix(mix(mix(a,mid,w.x),a*0.42,w.y),b,w.z)",
            ".lerp(mid,edge(n.x,PATCH[0])).lerp(a*0.42,edge(n.y,PATCH[1])).lerp(b,edge(n.z,PATCH[2]))",
        ),
        ("clamp(f*0.6,0.004,0.5)", "(f*0.6).clamp(0.004,0.5)"),
        (
            "a*0.424+mid*0.124+b*0.352,smoothstep(0.5,1.0,f)",
            "MEAN:[f32;3]=[0.424,0.124,0.352];",
        ),
        (
            "a*0.424+mid*0.124+b*0.352,smoothstep(0.5,1.0,f)",
            "c.lerp(mean,smooth(0.5,1.0,f))",
        ),
        (
            "vec3<u32>(0x8da6b343u,0xd8163841u,0xcb1ab31fu)",
            "0x8da6_b343",
        ),
        (
            "vec3<u32>(0x8da6b343u,0xd8163841u,0xcb1ab31fu)",
            "0xd816_3841",
        ),
        (
            "vec3<u32>(0x8da6b343u,0xd8163841u,0xcb1ab31fu)",
            "0xcb1a_b31f",
        ),
        ("*0x2c1b3c6du;", "0x2c1b_3c6d"),
        ("*0x297a2d39u;", "0x297a_2d39"),
        ("if(kind<1.5)", "k<1.5"),
        ("if(kind<2.5)", "k<2.5"),
        ("if(kind<3.5)", "self.kind<3.5"),
        ("if(kind>4.5)", "ifp.kind>4.5"),
        ("if(kind>5.5){returnb;}", "ifp.kind>5.5{returnb;}"),
        ("letdots=kind>3.5;", "ROUND[(self.kind>3.5)asusize]"),
        ("if(pt.s.w>1.5)", "ifp.form>1.5"),
        ("}elseif(pt.s.w>0.5)", "ifp.form>0.5"),
        (
            "0.5-patched(q)/max(max(length(dx.xy),length(dy.xy)),1e-6)",
            "0.5-p.patch(q)/f.max(1e-6)",
        ),
    ] {
        assert!(
            w.contains(in_shader),
            "the shader has another number: {in_shader}"
        );
        assert!(
            c.contains(in_cpu),
            "pattern.rs has another number: {in_cpu}"
        );
    }
    // where in the uniform each number is (pattern.rs, `Numbers`): 28 is `r`
    for (in_shader, in_cpu) in [
        (
            "leta=pt.own.rgb;letb=pt.r.rgb;letkind=pt.r.w;",
            "(Vec3::from_slice(&n[8..]),Vec3::from_slice(n))",
        ),
        ("letat=pt.s.xyz;", "at:Vec3::from_slice(&n[4..]),"),
        ("-pt.own.w", "-self.n[11]"),
        ("pt.rear.w-abs(q.x)", "self.n[19]-q.x.abs()"),
        (
            "clamp(pt.rear.w-q.y,0.0,1.0)",
            "(self.n[19]-q.y).clamp(0.0,1.0)",
        ),
        (
            "select(pt.front.xy,vec2<f32>(0.0,pt.rear.x),q.z<0.0)",
            "Vec2::new(0.0,n[16])",
        ),
        (
            "select(pt.front.zw,pt.rear.yz,q.z<0.0)",
            "Vec2::new(n[14],n[15])",
        ),
    ] {
        assert!(w.contains(in_shader), "the shader: {in_shader}");
        assert!(c.contains(in_cpu), "pattern.rs: {in_cpu}");
    }
    // a plain material costs one compare on either path, and a hem takes none of the pattern
    assert!(w.contains("if(pt.r.w>0.5){"));
    assert!(w.contains("if(i.col.g>0.5){ink=pattern(i.q,dx,dy);}"));
    let soft = flat(include_str!("../src/soft.rs"));
    assert!(
        soft.contains("<=0.5{returnNone;}"),
        "soft.rs leaves the hems out"
    );
    assert!(flat(include_str!("../src/soft.rs")).contains("us[p.mat][PATTERN+3]>0.5"));
}

/// Skia submits to the same queue behind wgpu's back, on the window's thread. So there is one line
/// that submits, one that maps, none that waits, and all of them are in `Gpu` itself, which the
/// worker never has in its hands: what it is given is made of clones.
#[test]
fn avatar_shader_only_the_windows_thread_submits() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for e in std::fs::read_dir(dir).expect("the sources").flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".rs") {
            continue;
        }
        let text = std::fs::read_to_string(e.path()).expect("text");
        let code: Vec<&str> = text
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect();
        let own = code
            .iter()
            .position(|l| *l == "impl Gpu {")
            .unwrap_or(usize::MAX);
        for (what, often) in [
            (".submit(", 3),
            ("q.submit(", 1),
            (".map_async(", 1),
            (".poll(PollType::Poll)", 2),
            ("PollType::", 2),
            ("on_submitted_work_done", 0),
            ("block_on", 0),
            (".present(", 0),
        ] {
            let at: Vec<usize> = (0..code.len())
                .filter(|&i| code[i].contains(what))
                .collect();
            let often = if name == "gpu.rs" { often } else { 0 };
            assert_eq!(at.len(), often, "{name}: {what}");
            assert!(at.iter().all(|&i| i > own), "{name}: {what}");
        }
    }
}

/// What wgpu refuses ends the program unless somebody listens, and a device that is gone makes wgpu
/// panic. So everything that makes, draws, submits, maps or looks is called inside `guarded`.
#[test]
fn avatar_shader_nothing_is_unguarded() {
    let src = include_str!("../src/gpu.rs");
    for (call, often) in [
        ("Pipes::new(d", 1),
        ("Mesh::new(d", 1),
        ("Targets::new(d", 1),
        ("Kit::new(d", 1),
        ("copy_of(&self.dev", 1),
        ("unpack(&buf", 1),
        ("k.draw(d", 1),
        ("d.create_command_encoder(&Default::default()));", 1),
        ("self.q.submit(", 1),
        ("buf.slice(..).map_async(", 1),
        ("self.dev.poll(", 2),
    ] {
        let at: Vec<usize> = src.match_indices(call).map(|(i, _)| i).collect();
        assert_eq!(at.len(), often, "{call}");
        for i in at {
            let from = src[..i].rfind("guarded(").expect("a guard before it");
            let between = &src[from..i];
            let inside = between.matches('{').count() >= between.matches('}').count();
            assert!(inside && between.contains("||"), "{call}: {between}");
            // at most what `draw` needs an encoder for lies between
            assert!(between.matches(';').count() <= 1, "{call}: {between}");
        }
    }
    let ends = src.find("fn guarded<T>").expect("the guard");
    let body = &src[ends..ends + 800];
    for what in [
        "ErrorFilter::Internal",
        "ErrorFilter::OutOfMemory",
        "ErrorFilter::Validation",
        "catch_unwind(AssertUnwindSafe(f))",
        "wrong.map_or(out, Err)",
    ] {
        assert!(body.contains(what), "{what}");
    }
}
