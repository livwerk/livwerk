import * as T from 'three/webgpu'
import { Fn, attribute, cameraPosition, float, materialColor, materialRoughness, max, mix, mx_noise_float, normalWorld, output, positionGeometry, positionLocal, positionWorld, smoothstep, uniform, vec3, vec4 } from 'three/tsl'
import type { Live } from './live'

type Num = T.Node<'float'>
type Tri = T.Node<'vec3'>
interface Through { diffuseTransmissionFactor?: number; diffuseTransmissionColorFactor?: [number, number, number] }

const through = (m: T.Material) => (m.userData.gltfExtensions as { KHR_materials_diffuse_transmission?: Through } | undefined)?.KHR_materials_diffuse_transmission

const shared = new WeakMap<object, Map<string, T.Node>>()

function once<X extends T.Node>(live: Live, key: string, make: () => X): X {
  const owner = live.cover ?? live
  let all = shared.get(owner)
  if (!all) shared.set(owner, all = new Map())
  let node = all.get(key)
  if (!node) all.set(key, node = make())
  return node as X
}

export function natural(source: T.Material, mesh: T.Mesh, live: Live): T.Material | undefined {
  const sway = !!mesh.geometry.attributes._sway, leaf = through(source), { heaven } = live, rain = !!live.setting.rain && !source.transparent
  if (!sway && !(leaf && heaven) && !rain) return undefined
  const library = live.renderer.library as unknown as { fromMaterial(m: T.Material): T.MeshStandardNodeMaterial | null }
  const made = library.fromMaterial(source)
  if (!made) return undefined
  made.name = source.name
  if (sway) {
    const wind = live.wind, t = live.clock as unknown as Num, way = vec3(wind.x, 0, wind.y)
    made.positionNode = once(live, 'sway', () => Fn(() => {
      const s = attribute<'vec3'>('_sway', 'vec3'), at = positionLocal.toVar(), tall = positionGeometry.y.max(0).mul(0.1)
      const wide = at.x.mul(wind.x).add(at.z.mul(wind.y)), phase = s.z.mul(6.2831853)
      const gust = wide.mul(0.12).sub(t.mul(1.1)).sin().mul(0.5).add(wide.mul(0.047).sub(t.mul(0.53)).add(at.x.mul(0.05)).sin().mul(0.5)).add(1.1)
      const lean = tall.mul(tall).mul(0.05).mul(gust)
      const limb = s.x.mul(t.mul(1.9).add(phase).sin().mul(0.6).add(gust)).mul(0.1)
      const flap = s.y.mul(t.mul(7.3).add(phase.mul(3)).add(at.y.mul(4)).sin()).mul(0.018).mul(gust)
      return at.add(way.mul(lean.add(limb)).add(vec3(wind.y.negate(), 0.5, wind.x).mul(flap)).mul(wind.z))
    })() as unknown as Tri)
  }
  if (leaf && heaven) {
    const color = new T.Color(...(leaf.diffuseTransmissionColorFactor ?? [1, 1, 1])), amount = (leaf.diffuseTransmissionFactor ?? 0.4) * 2
    made.outputNode = once(live, ['leaf', amount, ...color.toArray()].join(), () => {
      const view = cameraPosition.sub(positionWorld).normalize(), sun = heaven.toward as unknown as Tri, shade = (live.cover as unknown as T.Node<'vec4'>).x
      const back = normalWorld.dot(sun).negate().max(0).mul(0.6).add(max(view.dot(sun.negate()), 0).pow(4).mul(0.9)).add(0.06)
      const glow = (materialColor as unknown as T.Node<'vec4'>).rgb.mul(uniform(color) as unknown as Tri).mul(heaven.beam as unknown as Tri).mul(back).mul(shade).mul(amount * 0.5)
      return vec4(output.rgb.add(glow), output.a)
    })
  }
  if (rain) {
    const wet = live.wet as unknown as Num, up = smoothstep(0.1, 0.9, normalWorld.y), pool = smoothstep(0.05, 0.4, mx_noise_float(positionWorld.xz.mul(0.35))).mul(up)
    const much = wet.mul(up.mul(0.6).add(0.4))
    made.roughnessNode = once(live, 'wet rough', () => mix(materialRoughness, mix(float(0.22), float(0.04), pool), much.mul(0.85)) as unknown as Num)
    made.colorNode = once(live, 'wet color', () => vec4((materialColor as unknown as T.Node<'vec4'>).rgb.mul(mix(float(1), float(0.58), much)), 1))
  }
  return made
}
