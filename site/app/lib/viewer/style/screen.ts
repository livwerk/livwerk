import * as T from 'three/webgpu'
import { float, renderOutput, screenCoordinate, uniform, vec3, vec4, wgslFn } from 'three/tsl'
import { AT, type Color, type Frame, type Step } from '../live/steps'
import { type StyleSpec, type Values, num, tint } from './pack'
import { marks, noises, tones } from './tones.wgsl'

const ink = wgslFn(`fn ink_draw(tex: texture_2d<f32>, nrm: texture_2d<f32>, color: vec4f, at0: vec2f, u: f32, a: vec4f, pen: vec3f) -> vec4f {
  let at = floor(at0);
  let here = ink_px(tex, at);
  let id = ink_id(here.a);
  let n = ink_px(nrm, at).xyz;
  let wide = a.x * u * (1.0 + a.w * ink_wave(at / (34.0 * u), 5.0));
  let reach = max(wide * 0.62, 0.8);
  var best = 99.0;
  var own = here.rgb;
  for (var k = 0; k < 8; k++) {
    let t = f32(k) * 0.7853982 + 0.2;
    let d = vec2f(cos(t), sin(t));
    for (var s = 1; s <= 3; s++) {
      let r = reach * f32(s) / 3.0;
      let o = ink_px(tex, at + d * r);
      let oid = ink_id(o.a);
      var k2 = 0.0;
      if (max(oid, id) < 1.5) { continue; }
      if (oid != id) { k2 = select(a.y + 0.2, 1.0, min(oid, id) < 1.5); }
      else if (id > 1.5 && dot(ink_px(nrm, at + d * r).xyz, n) < a.z) { k2 = a.y * 0.8; }
      if (k2 > 0.0) {
        let far = r / max(k2, 0.05);
        if (far < best) { best = far; if (oid > 1.5 && id < 1.5) { own = o.rgb; } }
        break;
      }
    }
  }
  let k = 1.0 - smoothstep(reach - 0.6, reach + 0.6, best);
  return vec4f(mix(color.rgb, mix(pen, own * 0.07, 0.6), k), 1.0);
}
${marks('ink')}${noises('ink')}`)

const gouache = wgslFn(`fn gou_paint(tex: texture_2d<f32>, nrm: texture_2d<f32>, at0: vec2f, u: f32, mid: vec4f, paper: vec3f, wash: vec3f, wash2: vec3f, pen: vec3f, a: vec4f, b: vec4f) -> vec4f {
  let at = floor(at0);
  let tooth = clamp(0.55 * gop_wave(at / (2.6 * u), 1.0) + 0.4 * gop_wave(at / (5.0 * u) + 9.0, 2.0) + 0.3 * gop_wave(at / (1.3 * u), 3.0), -1.0, 1.0);
  let p = (at - mid.xy) / mid.zw;
  let q = at / (150.0 * u);
  let r = pow(pow(abs(p.x), 2.6) + pow(abs(p.y), 2.6), 1.0 / 2.6) + 0.26 * gop_cloud(q, 2.0) + 0.05 * gop_cloud(q * 6.0, 3.0);
  let cover = 1.0 - smoothstep(0.96 + 0.04 * tooth, 1.0 + 0.05 * tooth, r);
  let much = clamp(cover * (0.34 + 0.4 * (0.5 + 0.5 * gop_cloud(q * 0.9 + 7.0, 4.0)) + 0.22 * (0.5 + 0.5 * gop_cloud(q * vec2f(0.7, 4.5), 5.0)) + 0.3 * smoothstep(0.84, 0.985, r)) * a.y * (1.0 - 0.1 * tooth), 0.0, 1.0);
  let hue = mix(wash, wash2, smoothstep(0.35, 0.8, 0.5 + 0.5 * gop_cloud(q * 0.5 + 3.0, 6.0) + 0.25 * p.y));
  var c = paper * (1.0 - much * (1.0 - hue));
  let here = gop_px(tex, at);
  let id = gop_id(here.a);
  if (id == 1.0) { c *= mix(vec3f(1.0), here.rgb, smoothstep(0.05, 0.3, 1.0 - here.g)); }
  if (id > 1.5) { c = mix(c, here.rgb, 0.86); }
  for (var l = 0; l < 3; l++) {
    let size = u * a.x * array<f32, 3>(21.0, 11.0, 5.5)[l];
    let cell = size * 0.62;
    let g = floor(at / cell);
    var top = -1.0;
    var ink = vec4f(0.0);
    for (var j = -2; j <= 2; j++) {
      for (var i = -2; i <= 2; i++) {
        let s = g + vec2f(f32(i), f32(j));
        let key = f32(l) * 10.0;
        let mid2 = (s + vec2f(gop_rand(s, key + 1.0), gop_rand(s, key + 2.0))) * cell;
        let dab = gop_px(tex, mid2);
        let own = gop_id(dab.a);
        if (own < 1.5 || own != id) { continue; }
        let n = gop_px(nrm, mid2).xyz;
        let w = length(n.xy);
        let lean = gop_rand(s, key + 3.0) - 0.5;
        var dir = mix(normalize(vec2f(0.55 + lean, 0.8)), vec2f(n.y, n.x) / max(w, 1e-3), step(0.28, w));
        dir = normalize(dir + lean * 0.3 * vec2f(-dir.y, dir.x));
        let d = at - mid2;
        let x = dot(d, dir) / (size * 1.3);
        let y = dot(d, vec2f(-dir.y, dir.x)) / (size * 0.46);
        let far = length(vec2f(x, y));
        if (far >= 1.0) { continue; }
        let order = gop_rand(s, key + 4.0);
        let hair = gop_wave(vec2f(y * 4.0 + order * 40.0, x * 1.5), key + 5.0);
        let k = (1.0 - smoothstep(0.66 + 0.24 * hair, 1.0, far)) * smoothstep(-0.9, 0.1, tooth + hair + 0.6);
        if (order > top && k > 0.15) {
          top = order;
          let tone = 1.0 + 0.1 * hair + 0.16 * (gop_rand(s, key + 6.0) - 0.5);
          ink = vec4f(dab.rgb * tone, k);
        }
      }
    }
    let body = select(0.9, 0.88 * smoothstep(0.03, 0.12, distance(ink.rgb, c)), l > 0);
    c = mix(c, ink.rgb, ink.a * body);
  }
  let wob = a.w * u * 1.5 * vec2f(gop_cloud(at / (46.0 * u), 31.0), gop_cloud(at / (46.0 * u), 32.0));
  let o = at + wob;
  let m = gop_px(tex, o);
  let mi = gop_id(m.a);
  var line = 0.0;
  for (var k = 0; k < 8; k++) {
    let t = f32(k) * 0.7853982;
    let e = gop_px(tex, o + vec2f(cos(t), sin(t)) * max(b.x * u * 0.6, 0.8));
    let ei = gop_id(e.a);
    if (ei != mi && max(ei, mi) > 1.5) { line += 1.0; }
    else if (mi > 1.5 && dot(gop_px(nrm, o + vec2f(cos(t), sin(t)) * max(b.x * u * 0.6, 0.8)).xyz, gop_px(nrm, o).xyz) < b.y) { line += 0.7; }
  }
  let run = smoothstep(-0.55, 0.1, gop_cloud(at / (60.0 * u), 35.0));
  line = smoothstep(0.5, 3.0, line) * (0.55 + 0.45 * run) * smoothstep(-0.95, 0.1, tooth + 0.5) * a.z;
  c = mix(c, pen, clamp(line, 0.0, 1.0));
  let dark = 1.0 - clamp(dot(c, vec3f(0.3, 0.6, 0.1)), 0.0, 1.0);
  return vec4f(clamp(c * (1.0 + b.z * (0.16 * dark * tooth + 0.05 * tooth)), vec3f(0.0), vec3f(1.0)), 1.0);
}
${marks('gop')}${noises('gop')}`)

const grade = wgslFn(`fn grd_all(c: vec3f, at: vec2f, size: vec2f, a: vec4f, b: vec4f, low: vec3f, high: vec3f) -> vec3f {
  var q = grd_lab(c);
  q.x = (0.55 + (pow(max(q.x, 0.0), b.z) - 0.55) * a.x) * (1.0 - a.z) + a.z;
  q = vec3f(q.x, q.yz * a.y + low.yz * max(1.0 - q.x, 0.0) * a.w + high.yz * max(q.x, 0.0) * a.w);
  var out = grd_rgb(q);
  let p = (at * 2.0 - size) / size;
  out *= 1.0 - b.x * smoothstep(0.45, 1.7, dot(p, p));
  let n = grd_rand(floor(at), 71.0) + grd_rand(floor(at), 72.0) - 1.0;
  return max(out + n * b.y * 0.15, vec3f(0.0));
}
${tones('grd')}${noises('grd')}`)

const dots = wgslFn(`fn dot_screen(c: vec3f, at: vec2f, cell: f32, turn: f32, much: f32, ink: vec3f) -> vec3f {
  let r0 = radians(turn);
  let g = vec2f(at.x * cos(r0) + at.y * sin(r0), at.y * cos(r0) - at.x * sin(r0)) / cell;
  let r = 0.72 * sqrt(clamp(1.0 - pow(dot(c, vec3f(0.21, 0.72, 0.07)), 0.3333), 0.0, 1.0));
  return mix(c, ink, much * (1.0 - smoothstep(r - 0.6 / cell, r + 0.6 / cell, length(fract(g) - 0.5))));
}`)

const sheet = wgslFn(`fn she_paper(c: vec3f, at: vec2f, cell: f32, much: f32) -> vec3f {
  let t = clamp(0.55 * she_wave(at / (2.6 * cell), 1.0) + 0.4 * she_wave(at / (5.0 * cell) + 9.0, 2.0) + 0.3 * she_wave(at / (1.3 * cell), 3.0), -1.0, 1.0);
  let dark = 1.0 - clamp(dot(c, vec3f(0.3, 0.6, 0.1)), 0.0, 1.0);
  return max(c * (1.0 + much * (0.16 * dark * t + 0.05 * t)), vec3f(0.0));
}
${noises('she')}`)

type V4 = T.Node<'vec4'>
const unit = (frame: Frame) => {
  const u = uniform(1)
  frame.sync(() => { u.value = frame.live.canvas.height / 720 })
  return u
}

export const plain: Step = { order: AT.tone, make: input => renderOutput(input, T.NoToneMapping, T.SRGBColorSpace) as Color }

export function inkStep(spec: StyleSpec): Step {
  const line = spec.line ?? {}
  return {
    order: AT.lens - 50,
    make(input, frame) {
      const a = vec4(num(line.width, 2), num(line.inner, 0.6), Math.cos(num(line.crease, 40) * Math.PI / 180), num(line.wobble, 0.25))
      return ink(frame.color, frame.normal, input, screenCoordinate.xy, unit(frame), a, vec3(...tint(line.color, '#1c1626'))) as unknown as V4 as Color
    },
  }
}

export function paintStep(spec: StyleSpec, box: () => T.Box3): Step {
  const { back = {}, line = {}, shade = {} } = spec
  return {
    order: AT.lens - 50,
    make(_, frame) {
      const mid = uniform(new T.Vector4(1, 1, 1, 1)), u = unit(frame), p = new T.Vector3()
      let held = false
      frame.sync(() => {
        const { canvas, camera } = frame.live, b = box(), w = canvas.width, h = canvas.height
        const lo = new T.Vector2(1e9, 1e9), hi = new T.Vector2(-1e9, -1e9)
        for (let i = 0; i < 8; i++) {
          p.set(i & 1 ? b.max.x : b.min.x, i & 2 ? b.max.y : b.min.y, i & 4 ? b.max.z : b.min.z).project(camera)
          const q = new T.Vector2((p.x * 0.5 + 0.5) * w, (0.5 - p.y * 0.5) * h)
          lo.min(q); hi.max(q)
        }
        const room = num(back.room, 1.35) * 0.5
        const next = new T.Vector4((lo.x + hi.x) / 2, lo.y * 0.45 + hi.y * 0.55, Math.min(Math.max((hi.x - lo.x) * room, h * 0.3), w), Math.min(Math.max((hi.y - lo.y) * room, h * 0.26), h))
        if (!Number.isFinite(next.x + next.y + next.z + next.w)) return
        if (held) mid.value.lerp(next, 0.08)
        else mid.value.copy(next)
        held = true
      })
      const a = vec4(num(shade.brush, 1), num(back.strength, 0.62), num(line.strength, 0.85), num(line.loose, 1))
      const b = vec4(num(line.width, 1.7), Math.cos(num(line.crease, 34) * Math.PI / 180), num(back.tooth, 1), 0)
      const hue = (v: unknown, or: string) => vec3(...tint(v, or))
      return gouache(frame.color, frame.normal, screenCoordinate.xy, u, mid, hue(back.paper, '#f3ead9'), hue(back.wash, '#b9d0cc'), hue(back.wash2, '#eccba0'), hue(line.color, '#3a2a2b'), a, b) as unknown as Color
    },
  }
}

const lab = (v: unknown) => {
  const [r, g, b] = tint(v, '#808080'), q = [0.41222147 * r + 0.53633254 * g + 0.051445995 * b, 0.2119035 * r + 0.68069955 * g + 0.10739696 * b, 0.08830246 * r + 0.28171884 * g + 0.6299787 * b].map(Math.cbrt) as [number, number, number]
  return vec3(0.21045426 * q[0] + 0.7936178 * q[1] - 0.004072047 * q[2], 1.9779985 * q[0] - 2.4285922 * q[1] + 0.4505937 * q[2], 0.025904037 * q[0] + 0.78277177 * q[1] - 0.80867577 * q[2])
}

export function passStep(p: Values, order: number): Step | null {
  if (p.pass === 'halftone') return {
    order,
    make: (input, frame) => vec4(dots((input as unknown as { rgb: T.Node<'vec3'> }).rgb, screenCoordinate.xy, unit(frame).mul(num(p.size, 7)), float(num(p.turn, 45)), float(num(p.amount, 0.6)), vec3(...tint(p.color, '#0d0a14'))) as unknown as T.Node<'vec3'>, 1) as Color,
  }
  if (p.pass === 'paper') return {
    order,
    make: (input, frame) => vec4(sheet((input as unknown as { rgb: T.Node<'vec3'> }).rgb, screenCoordinate.xy, unit(frame).mul(num(p.size, 1)), float(num(p.amount, 1))) as unknown as T.Node<'vec3'>, 1) as Color,
  }
  if (!['grade', 'vignette', 'grain'].includes(String(p.pass))) return null
  const on = p.pass === 'grade', size = uniform(new T.Vector2(1, 1))
  return {
    order,
    make(input, frame) {
      frame.sync(() => { size.value.set(frame.live.canvas.width, frame.live.canvas.height) })
      const a = vec4(on ? num(p.contrast, 1) : 1, on ? num(p.saturation, 1) : 1, on ? num(p.lift, 0) : 0, on ? num(p.split, 0) : 0)
      const b = vec4(p.pass === 'vignette' ? num(p.amount, 0.25) : 0, p.pass === 'grain' ? num(p.amount, 0.05) : 0, on ? num(p.gamma, 1) : 1, 0)
      return vec4(grade((input as unknown as { rgb: T.Node<'vec3'> }).rgb, screenCoordinate.xy, size, a, b, lab(p.shadows), lab(p.highlights)) as unknown as T.Node<'vec3'>, 1) as Color
    },
  }
}
