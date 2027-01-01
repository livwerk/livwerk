export const tones = (p: string) => `
fn ${p}_lab(c0: vec3f) -> vec3f {
  let c = max(c0, vec3f(0.0));
  let q = pow(vec3f(dot(c, vec3f(0.41222147, 0.53633254, 0.051445995)), dot(c, vec3f(0.2119035, 0.68069955, 0.10739696)), dot(c, vec3f(0.08830246, 0.28171884, 0.6299787))), vec3f(1.0 / 3.0));
  return vec3f(dot(q, vec3f(0.21045426, 0.7936178, -0.004072047)), dot(q, vec3f(1.9779985, -2.4285922, 0.4505937)), dot(q, vec3f(0.025904037, 0.78277177, -0.80867577)));
}
fn ${p}_rgb(l: vec3f) -> vec3f {
  let r = vec3f(l.x + 0.39633778 * l.y + 0.21580376 * l.z, l.x - 0.105561346 * l.y - 0.06385417 * l.z, l.x - 0.08948418 * l.y - 1.2914855 * l.z);
  let q = r * r * r;
  return max(vec3f(dot(q, vec3f(4.0767417, -3.3077116, 0.23096994)), dot(q, vec3f(-1.268438, 2.6097574, -0.3413194)), dot(q, vec3f(-0.0041960863, -0.7034186, 1.7076147))), vec3f(0.0));
}
`

export const noises = (p: string) => `
fn ${p}_rand(q: vec2f, k: f32) -> f32 {
  var h = (bitcast<u32>(i32(q.x)) * 0x8da6b343u) ^ (bitcast<u32>(i32(q.y)) * 0xd8163841u) ^ (u32(k + 1.0) * 0x9e3779b9u);
  h ^= h >> 16u; h *= 0x7feb352du; h ^= h >> 15u; h *= 0x846ca68bu; h ^= h >> 16u;
  return f32(h >> 8u) / 16777216.0;
}
fn ${p}_wave(q: vec2f, k: f32) -> f32 {
  let i = floor(q);
  let f = q - i;
  let u = f * f * (3.0 - 2.0 * f);
  return mix(mix(${p}_rand(i, k), ${p}_rand(i + vec2f(1.0, 0.0), k), u.x), mix(${p}_rand(i + vec2f(0.0, 1.0), k), ${p}_rand(i + vec2f(1.0, 1.0), k), u.x), u.y) * 2.0 - 1.0;
}
fn ${p}_cloud(q: vec2f, k: f32) -> f32 {
  return (${p}_wave(q, k) + 0.5 * ${p}_wave(q * 2.03, k + 1.0) + 0.25 * ${p}_wave(q * 4.1, k + 2.0)) / 1.75;
}
`

export const marks = (p: string) => `
fn ${p}_id(a: f32) -> f32 { return floor(round(a) / 64.0); }
fn ${p}_normal(a: f32) -> vec3f {
  let k = round(a) % 64.0;
  let n = vec2f(floor(k / 8.0), k % 8.0) / 3.5 - 1.0;
  return vec3f(n, sqrt(max(0.0, 1.0 - dot(n, n))));
}
fn ${p}_px(t: texture_2d<f32>, at: vec2f) -> vec4f {
  let s = vec2f(textureDimensions(t));
  return textureLoad(t, vec2i(clamp(at, vec2f(0.0), s - 1.0)), 0);
}
`
