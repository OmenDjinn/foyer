// Figure, shadow map, mirror image on the floor and the last pass (straight alpha for Slint's Skia). Colours are linear inside.
struct Frame {
  vp: mat4x4<f32>,
  light_vp: mat4x4<f32>,
  key_dir: vec4<f32>,   // xyz
  key: vec4<f32>,       // rgb, shadow strength
  fill_dir: vec4<f32>,
  fill: vec4<f32>,
  sky: vec4<f32>,
  ground: vec4<f32>,
  rim: vec4<f32>,       // rgb, how soft the inner border of the bright edges is
  eye: vec4<f32>,
  rimd: vec4<f32>,      // where the right light from behind comes from, strength of the left one
  riml: vec4<f32>,      // where the left one comes from
  mir: vec4<f32>,       // strength (0 = the figure itself), height at which the mirror image is gone, shadow taps each way, their spacing
};
struct Part {
  color: vec4<f32>,
  uv: vec4<f32>,        // offset, scale
  flags: vec4<f32>,     // picture, cut-off (0 opaque, <0 blended), unlit, COLOR_0 is shade
  p: vec4<f32>,         // gloss, gloss power, skin, rim
  shade: vec4<f32>,     // MToon shade colour, toony (<0 none)
  q: vec4<f32>,         // sheen, MToon shift, emissive, one flat tone (the outline)
  g: vec4<f32>,         // how far the iris moved in its cell (x, y), 1 where the picture keeps to its cell, the eye's highlight (above 0: an iris, the x of its catch-light in the cell; -1: a lid picture)
  r: vec4<f32>,         // a pattern on the cloth: its second colour, its kind (0 none, else pattern.rs, KINDS counted from 1)
  s: vec4<f32>,         // where the arm or the leg begins in the rest pose, what the garment is made of (0 trunk and sleeves, 0.25 one with its hood up, 0.5 a long coat, 1 legs, 2 a skirt, -1 a poncho)
  own: vec4<f32>,       // the pattern's first colour, how high the hem ends
  front: vec4<f32>,     // the plain patch behind a print on the chest: its middle, half its size (none: no print)
  rear: vec4<f32>,      // and the one on the back (height, half size); where the cuffs or the waistband begin
};
@group(0) @binding(0) var<uniform> fr: Frame;
@group(0) @binding(1) var<uniform> joints: array<mat3x4<f32>, 256>;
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
  @location(2) col: vec4<f32>, @location(3) wp: vec3<f32>, @location(4) q: vec3<f32>,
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
  // (a long coat counts its pattern from where it is worn: pattern.rs, COAT)
  o.q = v.pos + select(vec3<f32>(0.0), vec3<f32>(v.uv.x, 0.0, v.uv.y), pt.s.w == 0.5);
  return o;
}
@vertex fn vs_shadow(v: V) -> @builtin(position) vec4<f32> {
  return fr.light_vp * vec4<f32>(vec4<f32>(v.pos, 1.0) * bones(v), 1.0);
}
fn lit(wp: vec3<f32>, n: vec3<f32>) -> f32 {
  if (fr.key.w <= 0.0) { return 1.0; }
  let q = fr.light_vp * vec4<f32>(wp + n * 0.012, 1.0);
  let uv = q.xy * vec2<f32>(0.5, -0.5) + 0.5;
  let t = fr.mir.w;
  let r = i32(fr.mir.z);
  var s = 0.0;
  for (var y = -r; y <= r; y++) {
    for (var x = -r; x <= r; x++) {
      s += textureSampleCompareLevel(smap, scmp, uv + vec2<f32>(f32(x), f32(y)) * t, q.z - 0.0035);
    }
  }
  return mix(1.0, s / f32((2 * r + 1) * (2 * r + 1)), fr.key.w);
}
fn knee(c: vec3<f32>) -> vec3<f32> {
  // straight up to 0.75, then bends softly so that bright clothes keep their colour
  let k = 0.75;
  let x = max(c - k, vec3<f32>(0.0)) / (1.0 - k);
  return min(c, vec3<f32>(k)) + (1.0 - k) * (x / (1.0 + x * 0.62));
}

// ---- patterns on cloth. The same sums as in pattern.rs, which explains them; q is the cloth's place in the rest pose
const TAU = 6.2831853;
fn wave(x: f32, f: f32) -> f32 {
  let d = 0.25 - abs(fract(x) - 0.5);
  let c = clamp(d / max(f, 1e-4) + 0.5, 0.0, 1.0);
  return mix(c, 0.5, smoothstep(0.25, 0.5, f));
}
fn slope(a: f32, b: f32, x: f32) -> f32 {
  let t = clamp((x - a) / (b - a), 0.0, 1.0);
  return 6.0 * t * (1.0 - t) / (b - a);
}
struct Tube { s: f32, v: f32, gs: vec3<f32>, gv: vec3<f32>, wide: f32 };
fn sign1(x: f32) -> f32 { return select(1.0, -1.0, x < 0.0); }
// what a raised hood's heights are counted from (pattern.rs, Print::high)
fn high() -> f32 { return pt.s.y + select(0.0, 10.0, pt.s.w == 0.0 || pt.s.w == 0.5); }
fn trunk(q: vec3<f32>, dots: bool) -> Tube {
  let at = pt.s.xyz;
  let to = select(12.0, 8.0, dots) / TAU;
  let side = sign1(q.x);
  let back = sign1(q.z);
  let x = abs(q.x) / 0.160;
  let y = q.z / 0.125;
  let r = max(x * x + y * y, 1e-4);
  let flat = select(x, 0.5 * TAU - x, q.z < 0.0);
  let turned = atan2(x, y);
  let open = 1.0 - smoothstep(high() + 0.09, high() + 0.20, q.y);
  let shut = -slope(high() + 0.09, high() + 0.20, q.y);
  var k = smoothstep(at.y - 0.09, at.y + 0.02, q.y);
  var dk = slope(at.y - 0.09, at.y + 0.02, q.y) * open + k * shut;
  k *= open;
  if (pt.s.w < 0.0) { k = 1.0; dk = 0.0; }
  let up = clamp((q.y - (at.y - 0.05)) / 0.11, 0.0, 1.0);
  let ridge = 0.7 * up * up * (3.0 - 2.0 * up);
  let h = ridge * open;
  let dh = 0.7 * up * (1.0 - up) * 6.0 / 0.11 * open + ridge * shut;
  let deep = 0.115 - abs(q.z);
  let gv = vec3<f32>((y / r + (back - y / r) * k) * side / 0.160, (flat - turned) * dk, -x / r * (1.0 - k) / 0.125) * to;
  return Tube(q.y + deep * h - pt.own.w, (turned + (flat - turned) * k) * to, vec3<f32>(0.0, 1.0 + deep * dh, -back * h), gv, 1.0 / max(length(gv), 1e-3));
}
fn leg(q: vec3<f32>, dots: bool) -> Tube {
  let at = pt.s.xyz;
  let to = select(6.0, 4.0, dots) / TAU;
  let off = abs(q.x) - at.x;
  let turn = sign1(q.x) * sign1(off);
  let back = sign1(q.z - at.z);
  let x = abs(off) / 0.078;
  let y = abs(q.z - at.z) / 0.078;
  let r = max(x * x + y * y, 1e-4);
  let a = atan2(x, y);
  var turned = a;
  var g = vec3<f32>(y / r, 0.0, -x / r);
  if (off < 0.0) {
    let k = smoothstep(at.y - 0.16, at.y - 0.06, q.y);
    let c = at.x / 0.078;
    let f = max(atan2(c, y), 1e-3);
    let t = select(1.0 / 3.0, 0.25, dots) * 0.5 * TAU / f;
    turned += (a * t - a) * k;
    let gf = c / max(c * c + y * y, 1e-4);
    g = vec3<f32>(g.x + (g.x * t - g.x) * k, (a * t - a) * back * slope(at.y - 0.16, at.y - 0.06, q.y), g.z + (g.z * t + a * t * gf / f - g.z) * k);
  }
  let gv = vec3<f32>(back * g.x * turn / 0.078, g.y, g.z / 0.078) * to;
  return Tube(q.y - pt.own.w, select(turned, 0.5 * TAU - turned, back < 0.0) * to, vec3<f32>(0.0, 1.0, 0.0), gv, 1.0 / max(length(gv), 1e-3));
}
fn skirt(q: vec3<f32>, dots: bool) -> Tube {
  let to = select(12.0, 8.0, dots) / TAU;
  let down = clamp(pt.rear.w - q.y, 0.0, 1.0);
  let deep = 0.72 + 5.0 * down * down;
  let x = abs(q.x);
  let y = (q.z + 0.017) / deep;
  let r = max(x * x + y * y, 1e-5);
  let e = (1.0 - deep) / (1.0 + deep);
  let g = vec3<f32>(y * sign1(q.x), -2.0 * x * y * 5.0 * down / deep, -x / deep);
  return Tube(q.y - pt.own.w, (atan2(x, y) + e * x * y / r) * to, vec3<f32>(0.0, 1.0, 0.0), g * ((1.0 + e * (y * y - x * x) / r) * to / r), (0.13 + 0.42 * down) / to);
}
fn sleeve(q: vec3<f32>, dots: bool) -> Tube {
  let to = select(5.0, 4.0, dots) / TAU;
  let y = q.y - pt.s.y;
  let z = q.z - pt.s.z;
  let r = max(y * y + z * z, 1e-5);
  return Tube(pt.rear.w - abs(q.x), atan2(abs(z), y) * to + 0.5, vec3<f32>(-sign1(q.x), 0.0, 0.0), vec3<f32>(0.0, -abs(z), y * sign1(z)) * (to / r), sqrt(r) / to);
}
// how far beyond the armhole (x), and how fast the hole goes outwards on the way down (y; -1 on the way up beside the neck)
fn hole(q: vec3<f32>) -> vec2<f32> {
  if (pt.s.w < 0.0) { return vec2<f32>(-1.0, 0.0); }
  let l = pt.s.y - 0.075 + 0.0175 - q.y;
  var d = clamp(l / 0.035, 0.0, 1.0);
  let low = 0.0175 * d * d + max(l - 0.035, 0.0);
  let over = max(q.y - high() - 0.085, 0.0);
  if (over > 0.0) { d = -1.0; }
  return vec2<f32>((abs(q.x) - pt.s.x - 2.0 * (low + over)) / sqrt(1.0 + 4.0 * d * d), d);
}
fn patched(q: vec3<f32>) -> f32 {
  let mid = select(pt.front.xy, vec2<f32>(0.0, pt.rear.x), q.z < 0.0);
  let size = select(pt.front.zw, pt.rear.yz, q.z < 0.0);
  if (size.x <= 0.0) { return 1.0; }
  let d = abs(q.xy - mid) - size + 0.014;
  return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0) - 0.014;
}
fn share(q: vec3<f32>, t: Tube, arm: f32, dx: vec3<f32>, dy: vec3<f32>) -> vec2<f32> {
  let kind = pt.r.w;
  let fs = length(vec2<f32>(dot(dx, t.gs), dot(dy, t.gs)));
  let fv = length(vec2<f32>(dot(dx, t.gv), dot(dy, t.gv)));
  if (kind < 3.5) {
    let v = wave(t.v, fv);
    let s = wave(t.s / 0.072 - 0.25, fs / 0.072);
    if (kind < 1.5) { return vec2<f32>(0.0, v); }
    if (kind < 2.5) { return vec2<f32>(0.0, s); }
    return vec2<f32>(v + s - 2.0 * v * s, v * s);
  }
  let one = vec2<f32>(t.wide, 0.112);
  let p = vec2<f32>(t.v, (t.s - 0.035) / 0.112);
  let e = (p - floor(p + 0.5)) * one;
  let g = (p + 0.5 - floor(p + 1.0)) * one;
  let near = select(g, e, dot(e, e) < dot(g, g));
  let mid = q - t.gv * (near.x / t.wide / max(dot(t.gv, t.gv), 1e-6)) - t.gs * (near.y / max(dot(t.gs, t.gs), 1e-6));
  var room = pt.rear.w - mid.y;
  if (arm != 0.0) { room = min(arm * hole(mid).x, patched(mid)); }
  let size = 0.0235 * clamp(5.0 * room / 0.0235 - 4.0, 0.0, 1.0);
  let far = length(near);
  let f = length(near * vec2<f32>(fv * t.wide, fs)) / max(far, 1e-5);
  let c = clamp((size - far) / max(f, 1e-5) + 0.5, 0.0, 1.0) * min(size / max(f, 1e-5), 1.0);
  return vec2<f32>(0.0, mix(c, min(TAU * size * size / (t.wide * 0.112), 1.0), smoothstep(0.25, 0.5, max(fv, fs / 0.112))));
}
fn knot(p: vec3<i32>) -> vec3<f32> {
  let u = vec3<u32>(p) * vec3<u32>(0x8da6b343u, 0xd8163841u, 0xcb1ab31fu);
  var h = u.x ^ u.y ^ u.z;
  h = (h ^ (h >> 15u)) * 0x2c1b3c6du;
  h = (h ^ (h >> 12u)) * 0x297a2d39u;
  h ^= h >> 15u;
  return vec3<f32>(vec3<u32>(h, h >> 10u, h >> 20u) & vec3<u32>(1023u)) / 1023.0;
}
fn noise(p: vec3<f32>) -> vec3<f32> {
  let c = floor(p);
  var f = p - c;
  f = f * f * (3.0 - 2.0 * f);
  let k = vec3<i32>(c);
  let a = mix(knot(k), knot(k + vec3<i32>(1, 0, 0)), f.x);
  let b = mix(knot(k + vec3<i32>(0, 1, 0)), knot(k + vec3<i32>(1, 1, 0)), f.x);
  let d = mix(knot(k + vec3<i32>(0, 0, 1)), knot(k + vec3<i32>(1, 0, 1)), f.x);
  let e = mix(knot(k + vec3<i32>(0, 1, 1)), knot(k + vec3<i32>(1, 1, 1)), f.x);
  return mix(mix(a, b, f.y), mix(d, e, f.y), f.z);
}
fn pattern(q: vec3<f32>, dx: vec3<f32>, dy: vec3<f32>) -> vec3<f32> {
  let a = pt.own.rgb;
  let b = pt.r.rgb;
  let kind = pt.r.w;
  if (kind > 5.5) { return b; }
  let root = (sqrt(max(a, vec3<f32>(0.0))) + sqrt(max(b, vec3<f32>(0.0)))) * 0.5;
  let mid = root * root;
  var c = a;
  if (kind > 4.5) {
    let m = vec3<f32>(19.5, 25.5, 19.5);
    let f = max(length(dx * m), length(dy * m));
    let n = noise(q * m) * 0.8 + noise(q * m * 2.3 + 17.0) * 0.2;
    let w = clamp((n - vec3<f32>(0.60, 0.60, 0.56)) / clamp(f * 0.6, 0.004, 0.5) + 0.5, vec3<f32>(0.0), vec3<f32>(1.0));
    c = mix(mix(mix(a, mid, w.x), a * 0.42, w.y), b, w.z);
    c = mix(c, a * 0.424 + mid * 0.124 + b * 0.352, smoothstep(0.5, 1.0, f));
  } else {
    let dots = kind > 3.5;
    var t = vec2<f32>(0.0);
    if (pt.s.w > 1.5) {
      t = share(q, skirt(q, dots), 0.0, dx, dy);
    } else if (pt.s.w > 0.5) {
      t = share(q, leg(q, dots), 0.0, dx, dy);
    } else {
      let h = hole(q);
      let g = vec3<f32>(sign1(q.x), 2.0 * h.y, 0.0) / sqrt(1.0 + 4.0 * h.y * h.y);
      let f = max(length(vec2<f32>(dot(dx, g), dot(dy, g))), 1e-6);
      let on = clamp(h.x / f + 0.5, 0.0, 1.0);
      if (on < 1.0) { t = share(q, trunk(q, dots), -1.0, dx, dy); }
      if (on > 0.0) { t = mix(t, share(q, sleeve(q, dots), 1.0, dx, dy), on); }
      t *= 1.0 - clamp((min(h.x + 0.5 * f, 0.005) - max(h.x - 0.5 * f, -0.005)) / f, 0.0, 1.0);
    }
    c = a * (1.0 - t.x - t.y) + mid * t.x + b * t.y;
  }
  return mix(c, a, clamp(0.5 - patched(q) / max(max(length(dx.xy), length(dy.xy)), 1e-6), 0.0, 1.0));
}
@fragment fn fs(i: O, @builtin(front_facing) ff: bool) -> @location(0) vec4<f32> {
  let gx = cross(dpdx(i.wp), dpdy(i.wp));
  let own = gx / max(length(gx), 1e-12);   // the triangle's own normal
  var t = vec4<f32>(1.0);
  var at = i.uv;
  if (pt.g.z > 0.5) {
    // an iris that has moved shows nothing of the cells beside its own: the picture is held inside
    // the cell, half a texel in
    let lo = pt.uv.xy - pt.g.xy;
    // (a negative scale turns the cell round, so the corners are put in order)
    let hi = lo + pt.uv.zw;
    at = clamp(at, min(lo, hi) + vec2<f32>(0.0005), max(lo, hi) - vec2<f32>(0.0005));
  }
  if (pt.flags.x > 0.5) { t = textureSample(tex, smp, at); }
  if (pt.q.w > 0.5) { t = vec4<f32>(1.0, 1.0, 1.0, t.a); }
  // where in its own cell (shares, picture orientation) the texel lies
  let cs = abs(pt.uv.zw);
  let cl = select(pt.uv.xy, pt.uv.xy - pt.g.xy, pt.g.z > 0.5);
  let tf = (at - min(cl, cl + pt.uv.zw)) / cs;
  if (pt.g.w < -0.5) {
    // a lid picture's own light dot is taken out: what is lighter than its lines (look.rs, LID_LIGHT)
    t.a *= 1.0 - smoothstep(0.025, 0.05, dot(t.rgb, vec3<f32>(0.3, 0.59, 0.11)));
  }
  var a = pt.color.a * t.a;
  if (pt.flags.y >= 0.0 && a < pt.flags.y) { discard; }
  if (pt.flags.y >= 0.0) { a = 1.0; }
  var ink = pt.color.rgb;
  if (pt.r.w > 0.5) {
    let dx = dpdx(i.q);
    let dy = dpdy(i.q);
    // (COLOR_0.g: not on ribs, waistbands and hems; cloth.rs)
    if (i.col.g > 0.5) { ink = pattern(i.q, dx, dy); }
  }
  var base = ink * t.rgb;
  var ao = 1.0;
  if (pt.flags.w > 0.5) {
    ao = i.col.r;
    if (pt.q.w < 0.5) { base *= i.col.a; }
  } else {
    base *= i.col.rgb;
  }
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
    // the bright edges: two lights from behind, for what is open to the side (COLOR_0.b against COLOR_0.r: not inside the face) and not in
    // a fold, and not for triangles whose stretched normals do not lie about the way they face (armpits, crotch)
    let side = select(1.0, clamp(i.col.b / max(i.col.r, 0.04), 0.0, 1.0), pt.flags.w > 0.5);
    let open = side * smoothstep(0.40, 0.85, ao) * (1.0 - smoothstep(0.30, 0.60, abs(dot(own, v)) - ndv));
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
  if (pt.g.w > 0.0) {
    // the catch-light: a small fixed highlight on the iris, held in the iris's own picture so it moves with the iris. Where its middle is in
    // the cell comes with the material (look.rs, catch_x): on the key light's side in both eyes, and with the pupil in the cell of a glance
    let dd = (tf - vec2<f32>(pt.g.w, 0.398)) * vec2<f32>(128.0, 64.0);
    c = mix(c, vec3<f32>(1.0), (1.0 - smoothstep(1.7, 3.1, length(dd))) * 0.85 * t.a);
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
  eye: vec4<f32>,              // xyz, 1: the picture ends softly
  blob: array<vec4<f32>, 10>,   // pairs: centre x z, half length, half width | direction x z, strength, how far out the flat middle goes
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
    for (var k = 0; k < 5; k++) {
      let b = cm.blob[k * 2]; let e = cm.blob[k * 2 + 1];
      let r = h.xz - b.xy;
      let x = vec2<f32>(dot(r, e.xy) / b.z, dot(r, vec2<f32>(-e.y, e.x)) / b.w);
      let s = clamp(1.0 - dot(x, x), 0.0, 1.0);
      // a round hill, or (the disc) a flat middle with a soft border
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
  // nor of the figure, at the sides and above
  let soft = smoothstep(0.0, 0.03, q.uv.x) * smoothstep(0.0, 0.03, 1.0 - q.uv.x) * smoothstep(0.0, 0.015, q.uv.y);
  let c = over(f * mix(1.0, soft, cm.eye.w), under);
  if (c.a < 0.003) { return vec4<f32>(0.0); }
  let s = enc(c.rgb / c.a);
  if (cm.opt.w > 0.5) { return vec4<f32>(s * c.a, c.a); }
  return vec4<f32>(s, c.a);
}
