import * as T from 'three/webgpu'
import { Fn, attribute, bumpMap, cameraPosition, float, materialColor, materialRoughness, max, mix, modelWorldMatrix, mrt, mx_noise_float, normalWorld, normalWorldGeometry, output, positionGeometry, positionLocal, positionWorld, smoothstep, uniform, varying, vec3, vec4 } from 'three/tsl'
import { falling, shining } from './fall'
import type { Live } from './live'
import { pane } from './pane'
import { sunlit } from './shadow'
import { swept } from './steps'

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
  const sway = !!mesh.geometry.attributes._sway, leaf = through(source), { heaven } = live, rain = !!live.setting.rain && !source.transparent, soil = source.name === 'terrain', water = ({ waterfall: falling, 'light beam': shining } as Record<string, typeof falling>)[source.name]
  const glass = !!heaven && source.transparent && source.name.includes('glass') && (!!live.setting.rain || heaven.fog.value.x > 0)
  if (!sway && !(leaf && heaven) && !rain && !soil && !water && !glass) return undefined
  const library = live.renderer.library as unknown as { fromMaterial(m: T.Material): T.MeshStandardNodeMaterial | null }
  const made = library.fromMaterial(source)
  if (!made) return undefined
  made.name = source.name
  if (glass) pane(live, made, once)
  if (water) {
    water(made, live)
    return made
  }
  if (sway) {
    const wind = live.wind, way = vec3(wind.x, 0, wind.y)
    const blown = Fn(([at, t]: [Tri, Num]) => {
      const s = attribute<'vec3'>('_sway', 'vec3'), tall = positionGeometry.y.max(0).mul(0.1)
      const wide = at.x.mul(wind.x).add(at.z.mul(wind.y)), phase = s.z.mul(6.2831853)
      const gust = wide.mul(0.12).sub(t.mul(1.1)).sin().mul(0.5).add(wide.mul(0.047).sub(t.mul(0.53)).add(at.x.mul(0.05)).sin().mul(0.5)).add(1.1)
      const lean = tall.mul(tall).mul(0.05).mul(gust)
      const limb = s.x.mul(t.mul(1.9).add(phase).sin().mul(0.6).add(gust)).mul(0.1)
      const flap = s.y.mul(t.mul(7.3).add(phase.mul(3)).add(at.y.mul(4)).sin()).mul(0.018).mul(gust)
      return way.mul(lean.add(limb)).add(vec3(wind.y.negate(), 0.5, wind.x).mul(flap)).mul(wind.z)
    }), moved = (clock: T.Node) => blown(positionLocal, (clock as Num).mul(wind.w)) as unknown as Tri
    made.positionNode = once(live, 'sway', () => positionLocal.add(moved(live.clock)) as unknown as Tri)
    made.mrtNode = once(live, 'sway speed', () => mrt({ velocity: swept(live, positionWorld, modelWorldMatrix.mul(vec4(varying(moved(live.clock).sub(moved(live.past))), 0)).xyz) })) as unknown as T.MRTNode
  }
  if (leaf && heaven) {
    const color = new T.Color(...(leaf.diffuseTransmissionColorFactor ?? [1, 1, 1])), amount = (leaf.diffuseTransmissionFactor ?? 0.4) * 2
    made.outputNode = once(live, ['leaf', amount, ...color.toArray()].join(), () => {
      const view = cameraPosition.sub(positionWorld).normalize(), sun = heaven.toward as unknown as Tri
      const back = normalWorld.dot(sun).negate().max(0).mul(0.6).add(max(view.dot(sun.negate()), 0).pow(4).mul(0.9)).add(0.06)
      const glow = (materialColor as unknown as T.Node<'vec4'>).rgb.mul(uniform(color) as unknown as Tri).mul(heaven.beam as unknown as Tri).mul(back).mul(sunlit).mul(amount * 0.5)
      return vec4(output.rgb.add(glow), output.a)
    })
  }
  if (soil) {
    const p = positionWorld, far = smoothstep(260, 20, cameraPosition.sub(p).length()), steep = smoothstep(0.82, 0.62, normalWorldGeometry.y)
    const layer = p.y.mul(2.3).add(mx_noise_float(p.mul(0.23)).mul(3)).sin().mul(0.5).add(0.5)
    const coarse = mx_noise_float(p.mul(vec3(0.9, 1.7, 0.9))), fine = mx_noise_float(p.mul(5.3)), dust = mx_noise_float(p.mul(21))
    const rock = coarse.mul(0.5).add(layer.mul(0.35)).add(fine.mul(0.28)), ripple = live.setting.sea ? p.z.mul(8.5).add(mx_noise_float(p.mul(0.7)).mul(5)).sin().mul(smoothstep(live.setting.sea.level, live.setting.sea.level - 2, p.y)) : float(0), dirt = fine.mul(0.3).add(dust.mul(0.25)).add(ripple.mul(0.6))
    const shade = mix(dirt, rock, steep).mul(far.mul(0.75).add(0.25))
    made.colorNode = once(live, 'soil', () => vec4((materialColor as unknown as T.Node<'vec4'>).rgb.mul(shade.mul(0.75).add(1)), 1))
    made.normalNode = once(live, 'soil normal', () => bumpMap(mix(dirt.mul(0.035), rock.mul(0.32), steep).mul(far), float(1)) as unknown as Tri)
  }
  if (rain) {
    const wet = live.wet as unknown as Num, up = smoothstep(0.1, 0.9, normalWorld.y), pool = smoothstep(0.05, 0.4, mx_noise_float(positionWorld.xz.mul(0.35))).mul(soil ? smoothstep(0.985, 0.999, normalWorldGeometry.y).mul(0.3) : up), key = soil ? 'wet soil' : 'wet'
    const dry = (made.colorNode ?? materialColor) as unknown as T.Node<'vec4'>
    const much = wet.mul(up.mul(0.6).add(0.4))
    made.roughnessNode = once(live, key + ' rough', () => mix(materialRoughness, mix(float(soil ? 0.5 : 0.22), float(0.04), pool), much.mul(0.85)) as unknown as Num)
    made.colorNode = once(live, key + ' color', () => vec4(dry.rgb.mul(mix(float(1), float(0.58), much)), 1))
  }
  return made
}
