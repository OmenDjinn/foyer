// Figure, shadow map, mirror image on the floor and the last pass (straight alpha for Slint's Skia). Colours are linear inside.
struct Frame {
  vp: mat4x4<f32>,
  light_vp: mat4x4<f32>,
  key_dir: vec4<f32>,   // xyz, shadow texel
  key: vec4<f32>,       // rgb, shadow strength
  fill_dir: vec4<f32>,
  fill: vec4<f32>,
  sky: vec4<f32>,
  ground: vec4<f32>,
  rim: vec4<f32>,       // rgb, how soft the inner border of the bright edges is
  eye: vec4<f32>,
  rimd: vec4<f32>,      // where the right light from behind comes from, strength of the left one
  riml: vec4<f32>,      // where the left one comes from
  mir: vec4<f32>,       // strength (0 = the figure itself), height at which the mirror image is gone, -, -
};
struct Part {
  color: vec4<f32>,
  uv: vec4<f32>,        // offset, scale
  flags: vec4<f32>,     // picture, cut-off (<0 none), unlit, COLOR_0 is shade
  p: vec4<f32>,         // gloss, gloss power, skin, rim
  shade: vec4<f32>,     // MToon shade colour, toony (<0 none)
  q: vec4<f32>,         // sheen, MToon shift, emissive, -
};
@group(0) @binding(0) var<uniform> fr: Frame;
@group(0) @binding(1) var<uniform> joints: array<mat3x4<f32>, 340>;
@group(0) @binding(2) var smap: texture_depth_2d;
@group(0) @binding(3) var scmp: sampler_comparison;
@group(1) @binding(0) var<uniform> pt: Part;
@group(1) @binding(1) var tex: texture_2d<f32>;
@group(1) @binding(2) var smp: sampler;

struct V {
  @location(0) pos: vec3<f32>, @location(1) nrm: vec3<f32>, @location(2) uv: vec2<f32>,
  @location(3) col: vec4<f32>, @location(4) j: vec4<u32>, @location(5) w: vec4<f32>,
};
struct O {
  @builtin(position) p: vec4<f32>, @location(0) n: vec3<f32>, @location(1) uv: vec2<f32>,
  @location(2) col: vec4<f32>, @location(3) wp: vec3<f32>,
};
fn bones(v: V) -> mat3x4<f32> {
  return joints[v.j.x] * v.w.x + joints[v.j.y] * v.w.y + joints[v.j.z] * v.w.z + joints[v.j.w] * v.w.w;
}
@vertex fn vs(v: V) -> O {
  let m = bones(v);
  let p = vec4<f32>(v.pos, 1.0) * m;
  var o: O;
  o.wp = p;
  o.p = fr.vp * vec4<f32>(p, 1.0);
  o.n = vec4<f32>(v.nrm, 0.0) * m;
  o.uv = v.uv * pt.uv.zw + pt.uv.xy;
  o.col = v.col;
  return o;
}
@vertex fn vs_shadow(v: V) -> @builtin(position) vec4<f32> {
  return fr.light_vp * vec4<f32>(vec4<f32>(v.pos, 1.0) * bones(v), 1.0);
}
fn lit(wp: vec3<f32>, n: vec3<f32>) -> f32 {
  if (fr.key.w <= 0.0) { return 1.0; }
  let q = fr.light_vp * vec4<f32>(wp + n * 0.012, 1.0);
  let uv = q.xy * vec2<f32>(0.5, -0.5) + 0.5;
  let t = fr.key_dir.w;
  var s = 0.0;
  for (var y = -2; y <= 2; y++) {
    for (var x = -2; x <= 2; x++) {
      s += textureSampleCompareLevel(smap, scmp, uv + vec2<f32>(f32(x), f32(y)) * t * 3.2, q.z - 0.0035);
    }
  }
  return mix(1.0, s / 25.0, fr.key.w);
}
fn knee(c: vec3<f32>) -> vec3<f32> {
  // straight up to 0.75, then bends softly so that bright clothes keep their colour
  let k = 0.75;
  let x = max(c - k, vec3<f32>(0.0)) / (1.0 - k);
  return min(c, vec3<f32>(k)) + (1.0 - k) * (x / (1.0 + x * 0.62));
}
@fragment fn fs(i: O, @builtin(front_facing) ff: bool) -> @location(0) vec4<f32> {
  let gx = cross(dpdx(i.wp), dpdy(i.wp));
  let gn = gx / max(length(gx), 1e-12);      // the triangle's own normal
  var t = vec4<f32>(1.0);
  if (pt.flags.x > 0.5) { t = textureSample(tex, smp, i.uv); }
  var a = pt.color.a * t.a;
  if (pt.flags.y >= 0.0 && a < pt.flags.y) { discard; }
  if (pt.flags.y >= 0.0) { a = 1.0; }
  var base = pt.color.rgb * t.rgb;
  var ao = 1.0;
  if (pt.q.w > 0.5) { } else if (pt.flags.w > 0.5) { ao = i.col.r; base *= i.col.a; } else { base *= i.col.rgb; }
  var c = base;
  let v = normalize(fr.eye.xyz - i.wp);
  var n = normalize(i.n);
  if (dot(n, v) < 0.0 && !ff) { n = -n; }
  let l = fr.key_dir.xyz;
  let ndl = dot(n, l);
  if (pt.shade.w >= 0.0) {
    let k = smoothstep(-1.0 + pt.shade.w, 1.0 - pt.shade.w + 0.001, ndl + pt.q.y);
    c = mix(pt.shade.rgb * t.rgb, base, k);
  } else if (pt.flags.z < 0.5) {
    let ndv = min(abs(dot(n, v)), 1.0);      // abs: a normal in a crease that looks away must not light up as a rim
    let w = mix(vec3<f32>(0.26), vec3<f32>(0.44, 0.31, 0.26), pt.p.z);
    var d = clamp((vec3<f32>(ndl) + w) / (1.0 + w), vec3<f32>(0.0), vec3<f32>(1.0));
    let sh = lit(i.wp, n);
    let dk = d * mix(vec3<f32>(1.0), mix(vec3<f32>(sh), vec3<f32>(min(sh + 0.10, 1.0), sh, sh), pt.p.z), smoothstep(-0.5, 0.15, ndl));
    let df = clamp((dot(n, fr.fill_dir.xyz) + 0.4) / 1.4, 0.0, 1.0);
    let hemi = mix(fr.ground.rgb, fr.sky.rgb, n.y * 0.5 + 0.5);
    // the bright edges: two lights from behind, for what is open to the side (COLOR_0.b against COLOR_0.r: not inside the face) and not in a fold, and for
    // triangles whose stretched normals do not lie about the way they face (armpits, crotch)
    let open = select(1.0, clamp(i.col.b / max(i.col.r, 0.04), 0.0, 1.0), pt.flags.w > 0.5) * smoothstep(0.40, 0.85, ao) * (1.0 - smoothstep(0.30, 0.60, abs(dot(gn, v)) - ndv));
    let rim = open * (smoothstep(0.0, fr.rim.w, dot(n, fr.rimd.xyz)) + fr.rimd.w * smoothstep(0.0, fr.rim.w, dot(n, fr.riml.xyz)));
    let h = normalize(l + v);
    let gloss = pow(clamp(dot(n, h), 0.0, 1.0), pt.p.y) * pt.p.x * mix(0.25, 1.0, sh) * ao;
    let up = normalize(vec3<f32>(0.25, 0.9, 0.45) + v * 0.6);
    let gloss2 = pow(clamp(dot(n, up), 0.0, 1.0), pt.p.y * 0.5) * pt.p.x * 0.5 * ao;
    // shade pushes warm colours towards red and everything else towards its own darker tone, so corners do not turn grey
    let aoc = mix(vec3<f32>(ao), vec3<f32>(pow(ao, 0.62), pow(ao, 1.05), pow(ao, 1.2)), pt.p.z);
    c = base * (hemi * aoc + fr.key.rgb * dk * mix(vec3<f32>(1.0), aoc, 0.45) + fr.fill.rgb * df * aoc);
    c += fr.rim.rgb * rim * pt.p.w * (base * 0.72 + 0.28) + base * pow(1.0 - ndv, 2.5) * pt.q.x * ao;
    c += fr.key.rgb * gloss + fr.sky.rgb * gloss2;
    c += base * pt.q.z;
    c = knee(c);
  }
  if (fr.mir.x > 0.0) {
    if (i.wp.y < -0.02) { discard; }
    let k = clamp(1.0 - i.wp.y / fr.mir.y, 0.0, 1.0);
    a *= fr.mir.x * k * k * (3.0 - 2.0 * k);
  }
  return vec4<f32>(c * a, a);
}

// ---- last pass
struct Comp {
  inv_vp: mat4x4<f32>,
  eye: vec4<f32>,
  blob: array<vec4<f32>, 6>,   // pairs: centre x z, half length, half width | direction x z, strength, how far out the flat middle goes
  opt: vec4<f32>,              // mirror on, blur in u, blur in v, alpha kind (0 straight, 1 premultiplied)
};
@group(0) @binding(0) var<uniform> cm: Comp;
@group(0) @binding(1) var fig: texture_2d<f32>;
@group(0) @binding(2) var mir: texture_2d<f32>;
@group(0) @binding(3) var fsmp: sampler;
struct Q { @builtin(position) p: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex fn qvs(@builtin(vertex_index) i: u32) -> Q {
  let xy = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
  return Q(vec4<f32>(xy * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0), xy);
}
fn over(a: vec4<f32>, b: vec4<f32>) -> vec4<f32> { return a + b * (1.0 - a.a); }
fn enc(c: vec3<f32>) -> vec3<f32> {
  return select(1.055 * pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3<f32>(0.0031308));
}
@fragment fn qfs(q: Q) -> @location(0) vec4<f32> {
  let f = textureSampleLevel(fig, fsmp, q.uv, 0.0);
  var under = vec4<f32>(0.0);
  // the floor: where does the ray through this pixel meet y = 0, and how much light do the soles and the body take away there
  let ndc = vec2<f32>(q.uv.x * 2.0 - 1.0, 1.0 - q.uv.y * 2.0);
  let far = cm.inv_vp * vec4<f32>(ndc, 1.0, 1.0);
  let dir = far.xyz / far.w - cm.eye.xyz;
  if (dir.y < -1e-5) {
    let h = cm.eye.xyz + dir * (cm.eye.y / -dir.y);
    var light = 1.0;
    for (var k = 0; k < 3; k++) {
      let b = cm.blob[k * 2]; let e = cm.blob[k * 2 + 1];
      let r = h.xz - b.xy;
      let x = vec2<f32>(dot(r, e.xy) / b.z, dot(r, vec2<f32>(-e.y, e.x)) / b.w);
      // a round hill, or (the disc) a flat middle with a soft border
      let s = clamp(1.0 - dot(x, x), 0.0, 1.0);
      let d = clamp((1.0 - length(x)) / (1.0 - e.w), 0.0, 1.0);
      light *= 1.0 - e.z * select(s * s, d * d * (3.0 - 2.0 * d), e.w > 0.0);
    }
    under = vec4<f32>(0.0, 0.0, 0.0, 1.0 - light);
  }
  if (cm.opt.x > 0.0) {
    var r = textureSampleLevel(mir, fsmp, q.uv, 0.0) * 0.28;
    let o = cm.opt.yz;
    r += textureSampleLevel(mir, fsmp, q.uv + vec2<f32>(o.x, 0.0), 0.0) * 0.18 + textureSampleLevel(mir, fsmp, q.uv - vec2<f32>(o.x, 0.0), 0.0) * 0.18;
    r += textureSampleLevel(mir, fsmp, q.uv + vec2<f32>(0.0, o.y), 0.0) * 0.18 + textureSampleLevel(mir, fsmp, q.uv - vec2<f32>(0.0, o.y), 0.0) * 0.18;
    under = over(r, under);
  }
  // nothing of the floor may end in a hard line at the picture's border
  under *= smoothstep(0.0, 0.10, q.uv.x) * smoothstep(0.0, 0.10, 1.0 - q.uv.x) * smoothstep(0.0, 0.06, 1.0 - q.uv.y);
  let c = over(f, under);
  if (c.a < 0.003) { return vec4<f32>(0.0); }
  let s = enc(c.rgb / c.a);
  if (cm.opt.w > 0.5) { return vec4<f32>(s * c.a, c.a); }
  return vec4<f32>(s, c.a);
}
