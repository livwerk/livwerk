import * as T from 'three/webgpu'
import { cameraPosition, float, mix, normalView, normalWorld, output, positionWorld, smoothstep, texture, uniform, vec3, vec4, wgslFn } from 'three/tsl'
import { type StyleSpec, direction, num, tint } from './pack'
import { thickness } from '../cutout'
import { tones } from './tones.wgsl'

type Node<X extends string> = T.Node<X>
type Source = T.MeshPhysicalMaterial

const head = 'alb: vec3f, n: vec3f, v: vec3f, key: vec3f, lit0: f32, rough: f32, metal: f32, wet: f32, glow: vec3f, a: vec4f, b: vec4f, c: vec4f, cool: vec3f, warm: vec3f'

const cel = wgslFn(`fn cel_shade(${head}) -> vec3f {
  var q = cel_lab(alb);
  let much = length(q.yz);
  let k = a.x * (1.0 - 0.5 * smoothstep(0.13, 0.28, much));
  q = vec3f(q.x + 0.05 * (1.0 - q.x) + 0.02, q.yz * k);
  let hot = max(glow.x, max(glow.y, glow.z));
  if (hot > 0.02) { let g = cel_lab(glow / hot); return cel_rgb(vec3f(min(g.x + (0.97 - g.x) * 0.55 * min(hot, 1.0), 0.99), g.yz)); }
  let nl = dot(n, key);
  let lit = smoothstep(a.y - a.z, a.y + a.z, nl) * smoothstep(0.35, 0.65, lit0);
  let w = b.y * (1.0 - 0.45 * smoothstep(0.04, 0.18, length(q.yz))) * (1.0 - lit);
  var c0 = vec3f(q.x * (b.x + (1.0 - b.x) * lit) + a.w * lit * (1.0 - q.x), q.yz * (1.0 + 0.16 * (1.0 - lit)));
  c0 = vec3f(c0.x, mix(c0.yz, cool.yz, w));
  if (metal > 0.5) {
    let r = 2.0 * dot(n, v) * n - v;
    let e = r.y + 0.07 * sin(r.x * 5.0 + r.z * 3.0);
    let s = 0.012 + rough * 0.16;
    var l = 0.96 - 0.5 * smoothstep(-0.52 - s, -0.52 + s, e) - 0.1 * smoothstep(-0.2 - s, -0.2 + s, e) + 0.56 * smoothstep(0.06 - s, 0.06 + s, e) + 0.28 * smoothstep(0.34 - s, 0.34 + s, e) - 0.22 * smoothstep(0.72 - s, 0.72 + s, e);
    l = 1.0 + (l - 1.0) * b.w;
    let pale = clamp((l - 1.0) * 1.7, 0.0, 0.5);
    c0 = vec3f(min(c0.x * l, 0.985), c0.yz * (1.0 - pale) * (0.92 + 0.3 * max(1.0 - l, 0.0)));
  }
  let slick = max(1.0 - rough, wet * 0.9);
  if (slick > 0.42 && lit > 0.5) {
    let wide = 0.055 + 0.22 * rough;
    let s = smoothstep(cos(wide * 1.08), cos(wide * 0.94), dot(n, normalize(key + v))) * b.z * smoothstep(0.42, 0.6, slick);
    c0 = mix(c0, vec3f(0.985, c0.yz * 0.12), s);
  }
  let out = cel_rgb(c0);
  let rim = smoothstep(0.74, 0.78, 1.0 - dot(n, v)) * smoothstep(0.0, 0.5, nl) * c.x;
  return mix(out, mix(warm, out, 0.25), rim * (0.45 + 0.55 * lit));
}
${tones('cel')}`)

const gouache = wgslFn(`fn gou_shade(${head}) -> vec3f {
  let q0 = gou_lab(alb);
  let q = vec3f(0.13 + 0.87 * q0.x, q0.yz);
  let hot = max(glow.x, max(glow.y, glow.z));
  if (hot > 0.02) { let g = gou_lab(glow / hot); return gou_rgb(vec3f(g.x + (0.95 - g.x) * 0.5, g.yz)); }
  let raw = clamp(0.64 * smoothstep(-0.3, 0.9, dot(n, key)) * lit0 + 0.36 * (0.72 + 0.28 * n.y), 0.0, 1.0);
  let stair = (floor(raw * b.z) + smoothstep(0.32, 0.68, fract(raw * b.z))) / b.z;
  var k = mix(raw, stair, 0.8);
  if (metal > 0.5) {
    let r = 2.0 * dot(n, v) * n - v;
    let e = r.y + 0.1 * sin(r.x * 4.0);
    k = clamp(0.34 * k + 0.66 * (0.62 + 0.5 * smoothstep(0.12, 0.6, e) - 0.5 * smoothstep(-0.4, 0.02, e) * (1.0 - smoothstep(0.02, 0.2, e))), 0.0, 1.15);
  }
  var out = vec3f(q.x * (b.x + (1.04 - b.x) * k) + 0.05 * k * (1.0 - q.x), q.yz * a.x);
  out = vec3f(out.x, out.yz + (cool.yz - out.yz) * clamp(1.0 - k, 0.0, 1.0) * 0.42 + (warm.yz - out.yz) * (k * 0.064 + b.w));
  let slick = max(1.0 - rough, wet * 0.9);
  let s = smoothstep(cos(0.1 + 0.3 * rough), cos(0.04 + 0.2 * rough), dot(n, normalize(key + v))) * smoothstep(0.4, 0.7, slick) * lit0;
  return gou_rgb(mix(out, vec3f(0.97, 0.0, 0.015), s * 0.9));
}
${tones('gou')}`)

const simplify = wgslFn(`fn flat_tone(c: vec3f, a: vec4f, b: vec4f, d: vec4f) -> vec3f {
  let q = flat_lab(c);
  var best = a;
  if (b.w > 0.5 && distance(q, b.xyz) < distance(q, best.xyz)) { best = b; }
  if (d.w > 0.5 && distance(q, d.xyz) < distance(q, best.xyz)) { best = d; }
  return flat_rgb(best.xyz);
}
${tones('flat')}`)

const glassy = wgslFn(`fn glass_look(n: vec3f, v: vec3f, key: vec3f, tintc: vec3f, much: f32) -> vec4f {
  let edge = 1.0 - abs(dot(n, v));
  let wall = smoothstep(0.6, 0.78, edge);
  let half = normalize(key + v);
  let turn = normalize(vec2f(half.x, half.z) + vec2f(1e-5, 0.0));
  let face = normalize(vec2f(n.x, n.z) + vec2f(1e-5, 0.0));
  let side = vec2f(turn.x * 0.956 + turn.y * 0.292, turn.y * 0.956 - turn.x * 0.292);
  let bar = max(smoothstep(0.986, 0.989, dot(face, turn)), smoothstep(0.9975, 0.9982, dot(face, side))) * (1.0 - smoothstep(0.45, 0.6, abs(n.y)));
  let shine = max(max(smoothstep(0.985, 0.99, dot(n, half)), bar * 0.92), smoothstep(0.86, 0.93, edge) * 0.7);
  let body = mix(vec3f(0.62, 0.82, 0.88), vec3f(0.18, 0.34, 0.42), wall) * tintc;
  return vec4f(mix(body, vec3f(1.0), shine), max(much * mix(0.24, 0.6, wall), shine));
}`)

const mark = wgslFn(`fn mark_pack(id: f32, n: vec3f) -> f32 {
  let k = round((clamp(n.xy, vec2f(-1.0), vec2f(1.0)) + 1.0) * 3.5);
  return id * 64.0 + k.x * 8.0 + k.y;
}`)

const toLab = ([r, g, b]: number[]) => {
  const q = [0.41222147 * r! + 0.53633254 * g! + 0.051445995 * b!, 0.2119035 * r! + 0.68069955 * g! + 0.10739696 * b!, 0.08830246 * r! + 0.28171884 * g! + 0.6299787 * b!].map(x => Math.cbrt(Math.max(x, 0)))
  return [0.21045426 * q[0]! + 0.7936178 * q[1]! - 0.004072047 * q[2]!, 1.9779985 * q[0]! - 2.4285922 * q[1]! + 0.4505937 * q[2]!, 0.025904037 * q[0]! + 0.78277177 * q[1]! - 0.80867577 * q[2]!]
}

const palettes = new WeakMap<T.Texture, number[][] | null>()

function palette(map: T.Texture) {
  const had = palettes.get(map)
  if (had !== undefined) return had
  let out: number[][] | null = null
  try {
    const pen = new OffscreenCanvas(48, 48).getContext('2d', { willReadFrequently: true })!
    pen.drawImage(map.image as CanvasImageSource, 0, 0, 48, 48)
    const px = pen.getImageData(0, 0, 48, 48).data, list: number[][] = []
    const line = (x: number) => x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4
    for (let i = 0; i < px.length; i += 4) list.push(toLab([px[i]!, px[i + 1]!, px[i + 2]!].map(x => line(x / 255))))
    const order = [...list].sort((a, b) => a[0]! - b[0]!)
    let mid = [0.16, 0.5, 0.84].map(k => order[Math.floor(k * order.length)]!)
    for (let turn = 0; turn < 8; turn++) {
      const sum = mid.map(() => [0, 0, 0, 0])
      for (const c of list) {
        const far = mid.map(m => Math.hypot(m[0]! - c[0]!, m[1]! - c[1]!, m[2]! - c[2]!)), s = sum[far.indexOf(Math.min(...far))]!
        s[0]! += c[0]!; s[1]! += c[1]!; s[2]! += c[2]!; s[3]!++
      }
      mid = mid.map((m, i) => sum[i]![3] ? [0, 1, 2].map(k => sum[i]![k]! / sum[i]![3]!) : m)
    }
    const near = (a: number[], b: number[]) => Math.hypot(a[0]! - b[0]!, a[1]! - b[1]!, a[2]! - b[2]!) < 0.055
    out = mid.filter((m, i) => !mid.slice(0, i).some(o => near(o, m)))
  } catch { out = null }
  palettes.set(map, out)
  return out
}

class Model extends T.LightingModel {
  constructor(private shade: (lit: Node<'float'>) => Node<'vec3'>) { super() }

  override direct(data: Parameters<T.LightingModel['direct']>[0]) {
    const { lightColor, reflectedLight } = data as unknown as { lightColor: { x: Node<'float'> }; reflectedLight: { directDiffuse: { addAssign(x: Node<'vec3'>): void } } }
    reflectedLight.directDiffuse.addAssign(this.shade(lightColor.x))
  }
}

class FlatMaterial extends T.NodeMaterial {
  shade!: (lit: Node<'float'>) => Node<'vec3'>

  constructor() {
    super()
    this.lights = true
  }

  override setupLightingModel() {
    return new Model(this.shade) as never
  }
}

export type Extra = (parts: { albedo: Node<'vec3'>; normal: Node<'vec3'>; view: Node<'vec3'>; key: Node<'vec3'>; lit: Node<'float'>; rough: Node<'float'>; metal: Node<'float'>; color: Node<'vec3'> }) => Node<'vec3'>

export interface Ground { mid: T.Vector3; reach: number; far: [number, number, number] }

export function flatMaterial(spec: StyleSpec, source: T.Material, extra?: Extra, ground?: Ground): T.Material {
  const from = source as Source, paint = spec.shade?.model === 'paint'
  const { shade = {}, shadow = {} } = spec
  const key = uniform(new T.Vector3(...direction(spec.light?.lamps?.[0]?.from)))
  const view = cameraPosition.sub(positionWorld).normalize()
  const clear = from.transmission > 0.35 || from.transparent && from.opacity < 0.9
  if (clear) {
    const glass = new T.MeshBasicNodeMaterial({ transparent: true, side: from.side, depthWrite: false })
    const look = glassy(normalWorld, view, key, vec3(...from.color.toArray()), float(num(shade.glass, 0.75))) as unknown as Node<'vec4'>
    glass.colorNode = look
    Object.assign(glass, { blending: T.CustomBlending, blendSrc: T.SrcAlphaFactor, blendDst: T.OneMinusSrcAlphaFactor, blendSrcAlpha: T.ZeroFactor, blendDstAlpha: T.OneFactor })
    glass.name = source.name
    return glass
  }
  const made = new FlatMaterial()
  Object.assign(made, { name: source.name, side: from.side, vertexColors: from.vertexColors, alphaTest: from.alphaTest })
  let albedo = vec3(...from.color.toArray()) as unknown as Node<'vec3'>
  if (from.map) {
    const soft = Math.log2(Math.max(1, num(shade.simplify, paint ? 3 : 5)))
    const sample = texture(from.map).bias(float(soft)) as unknown as Node<'vec4'> & { rgb: Node<'vec3'>; a: Node<'float'> }
    const own = palette(from.map), tone = (i: number) => vec4(...(own?.[i] ? [...own[i], 1] : [0, 0, 0, 0]) as [number, number, number, number])
    const plain = own?.length ? simplify(sample.rgb, tone(0), tone(1), tone(2)) as unknown as Node<'vec3'> : sample.rgb
    albedo = (albedo as unknown as { mul(x: Node<'vec3'>): Node<'vec3'> }).mul(plain)
    if (from.alphaTest) made.opacityNode = (texture(from.map) as unknown as { a: { mul(x: unknown): Node<'float'> } }).a.mul(thickness(from.map))
  }
  made.colorNode = albedo
  const glow = from.emissive?.clone().multiplyScalar(from.emissiveIntensity ?? 1) ?? new T.Color(0)
  const orm = from.metalnessMap ?? from.roughnessMap, data = orm && texture(orm).bias(float(3)) as unknown as { g: Node<'float'>; b: Node<'float'> }
  const times = (x: Node<'float'> | undefined, k: number) => x ? (x as unknown as { mul(k: number): Node<'float'> }).mul(k) : float(k) as unknown as Node<'float'>
  const rough = times(data?.g, from.roughness ?? 0.6), metal = times(data?.b, from.metalness ?? 0), wet = from.clearcoat ?? 0
  const a = uniform(new T.Vector4(num(shade.chroma, 1.1), num(shadow.edge, 0.1), Math.max(0.02, num(shadow.soft, 0.02)), num(shade.light, 0.04)))
  const b = uniform(paint
    ? new T.Vector4(num(shadow.dark, 0.46), 0, num(shade.steps, 3), num(shade.unify, 0.07))
    : new T.Vector4(num(shadow.dark, 0.72), num(shadow.tint, 0.3), num(shade.gloss, 1), num(shade.metal, 1)))
  const c = uniform(new T.Vector4(num(shade.rim, 0), 0, 0, 0))
  const cool = vec3(...toLab(tint(shadow.color, paint ? '#4d5386' : '#5b57d6')) as [number, number, number])
  const warm = paint ? vec3(...toLab(tint(shade.warm, '#f2c883')) as [number, number, number]) : vec3(...tint(shade.rim_color, '#fffaf0'))
  made.shade = lit => {
    const color = (paint ? gouache : cel)(albedo, normalWorld, view, key, lit, rough, metal, float(wet), vec3(...glow.toArray()), a, b, c, cool, warm) as unknown as Node<'vec3'>
    return extra ? extra({ albedo, normal: normalWorld as unknown as Node<'vec3'>, view: view as unknown as Node<'vec3'>, key: key as unknown as Node<'vec3'>, lit, rough, metal, color }) : color
  }
  const id = ground ? uniform(1) : uniform(0).onObjectUpdate(({ object }) => 2 + (object!.id * 7) % 29)
  const away = ground && smoothstep(0.35, 1, positionWorld.sub(uniform(ground.mid)).mul(vec3(1, 0, 1)).length().div(ground.reach))
  const seen = ground ? mix(output.rgb, vec3(...ground.far), away!) : output.rgb
  made.outputNode = vec4(seen, mark(id, normalView) as unknown as Node<'float'>)
  return made
}
