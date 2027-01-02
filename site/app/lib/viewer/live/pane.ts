import { cameraPosition, materialColor, materialOpacity, materialRoughness, mix, mx_noise_float, normalWorldGeometry, positionWorld, smoothstep, transformNormalToView, vec4, wgslFn } from 'three/tsl'
import type * as T from 'three/webgpu'
import type { Live } from './live'

const beads = wgslFn(`fn pane_beads(p: vec3f, n0: vec3f, time: f32, rain: f32, damp: f32, far: f32) -> vec4f {
  let n = normalize(n0);
  let across = normalize(cross(vec3f(0.0, 1.0, 0.0001), n));
  let down = cross(across, n) * select(1.0, -1.0, cross(across, n).y > 0.0);
  let q = vec2f(dot(p, across), dot(p, down));
  var push = vec2f(0.0);
  var wet = 0.0;
  for (var k = 0; k < 2; k++) {
    let size = select(0.013, 0.03, k == 1);
    let id = floor(q / size);
    let h = fract(sin(vec3f(dot(id, vec2f(127.1, 311.7)), dot(id, vec2f(269.5, 183.3)), dot(id, vec2f(419.2, 371.9))) + f32(k) * 17.0) * 43758.5453);
    let v = fract(q / size) - 0.5 - (h.xy - 0.5) * 0.5;
    let r = 0.12 + 0.2 * h.z;
    let inside = (1.0 - smoothstep(r * 0.55, r, length(v))) * step(h.x * 0.9 + 0.1, max(rain, damp * 0.3));
    push += v / r * inside;
    wet = max(wet, inside);
  }
  let lane = vec2f(0.055, 0.5);
  let col = floor(q.x / lane.x);
  let a = fract(sin(vec2f(col * 127.1, col * 311.7)) * 43758.5453);
  let y = q.y / lane.y - time * (0.1 + 0.35 * a.x) * rain + a.y * 7.0;
  let row = floor(y);
  let b = fract(sin(dot(vec2f(col, row), vec2f(12.9898, 78.233))) * 43758.5453);
  let u = vec2f((fract(q.x / lane.x) - 0.5) * lane.x + sin(q.y * 23.0 + a.x * 20.0) * 0.006, (fract(y) - 0.8) * lane.y);
  let on = step(b, rain * 0.8);
  let drop = (1.0 - smoothstep(0.005, 0.009, length(u * vec2f(1.0, 0.55)))) * on;
  let trail = (1.0 - smoothstep(0.002, 0.006, abs(u.x))) * step(u.y, 0.0) * smoothstep(-0.4, -0.05, u.y) * on;
  push += vec2f(u.x, u.y * 0.4) / 0.008 * drop + vec2f(u.x / 0.005, 0.0) * trail * 0.5;
  wet = max(wet, max(drop, trail * 0.7));
  let near = 1.0 - smoothstep(3.0, 14.0, far);
  return vec4f((across * push.x + down * push.y) * near, wet * near);
}`)

export function pane(live: Live, made: T.MeshStandardNodeMaterial, once: <X extends T.Node>(live: Live, key: string, make: () => X) => X) {
  const rain = live.setting.rain ?? 0, sky = live.setting.sky, damp = Math.min(1, sky.kind === 'air' ? sky.fog.density * 20 : 0)
  const key = `pane ${rain} ${damp} `, drops = once(live, key, () => (beads({ p: positionWorld, n0: normalWorldGeometry, time: live.clock, rain, damp, far: cameraPosition.sub(positionWorld).length() }) as unknown as T.Node<'vec4'>).toVar())
  const haze = once(live, key + 'haze', () => smoothstep(-0.25, 0.75, mx_noise_float(positionWorld.mul(0.9)).add(mx_noise_float(positionWorld.mul(4.3)).mul(0.4))).mul(damp * 0.3).mul(drops.w.oneMinus()))
  made.normalNode = once(live, key + 'normal', () => transformNormalToView(normalWorldGeometry.add(drops.xyz.mul(0.8)).normalize()))
  made.opacityNode = once(live, key + 'opacity', () => materialOpacity.add(haze).add(drops.w.mul(0.5)).min(0.9))
  made.emissiveNode = once(live, key + 'light', () => live.heaven!.even.mul(smoothstep(-0.5, 0.9, drops.y.negate()).mul(1.5).add(0.15)).mul(drops.w))
  made.roughnessNode = once(live, key + 'rough', () => mix(materialRoughness.add(haze.mul(1.6)), 0.03, drops.w))
  made.colorNode = once(live, key + 'color', () => vec4((materialColor as unknown as T.Node<'vec4'>).rgb.mul(mix(1, 0.75, drops.w)), 1))
}
