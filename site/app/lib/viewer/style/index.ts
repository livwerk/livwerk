import * as T from 'three/webgpu'
import { positionWorld, smoothstep, uniform, vec3 } from 'three/tsl'
import { AT, type Step } from '../live/steps'
import type { Live } from '../live/live'
import type { Style } from '../live/looks'
import type { Patch, Setting } from '../live/setting'
import { type StyleSpec, direction, num, tint } from './pack'
import { flatMaterial } from './flat'
import { inkStep, paintStep, passStep, plain } from './screen'
import { prepare } from './shader'

export { builtinStyle, styleIn, styleNames } from './pack'
export type { StyleSpec } from './pack'

const hex = (v: unknown, or: string) => new T.Color().setRGB(...tint(v, or)).getHex()

function rig(spec: StyleSpec, live: Live): Patch<Setting> {
  const { sun } = live.setting, lamps = spec.light?.lamps ?? [], light = spec.light as Record<string, Record<string, unknown>> | undefined
  const way = direction(lamps[0]?.from), far = sun.depth * 0.4
  const at = sun.target.map((x, i) => x + way[i]! * far) as [number, number, number]
  const flat = spec.shade?.model === 'cel' || spec.shade?.model === 'paint'
  if (!flat) {
    const back = light?.back ?? {}, show = light?.display ?? {}, sky = light?.sky ?? {}
    return {
      sky: { kind: 'gradient', low: hex(back.horizon ?? sky.horizon, '#575049'), high: hex(back.top ?? sky.top, '#26262a'), ground: hex(light?.floor?.color, '#5d564f') },
      environment: 1.1 * num(sky.strength, 0.6) + 0.35, sun: { at, color: hex(lamps[0]?.color, '#ffffff'), power: 1.5 * num((lamps[0] as Record<string, unknown>)?.power, 2), soft: 6 },
      fill: { sky: hex(lamps[1]?.color, '#a9c4f0'), power: 0.5 }, floor: { color: hex(light?.floor?.color, '#5d564f'), rough: num(light?.floor?.rough, 0.5) },
      glow: { power: 0.3 + 3 * num(show.bloom, 0), radius: 0.5, from: 1 }, tone: 'agx', exposure: 1.1 * num(show.exposure, 1),
    }
  }
  const back = spec.back ?? {}, bloom = spec.post?.find(p => p.pass === 'bloom')
  return {
    sky: { kind: 'gradient', low: hex(back.horizon ?? back.paper, '#cfeefa'), high: hex(back.top ?? back.paper, '#3f8fe0'), ground: hex(back.floor ?? back.horizon ?? back.paper, '#f6efe2') },
    environment: 0, sun: { at, color: 0xffffff, power: 1, soft: spec.shade?.model === 'paint' ? 6 : 1 }, fill: { power: 0 }, bounce: { power: 0 }, lamps: [], haze: { density: 0 }, floor: null,
    occlusion: { amount: 0 }, glow: { power: bloom ? num(bloom.amount, 0.2) * 0.8 : 0, radius: 0.5, from: num(bloom?.at, 0.75) }, exposure: 1,
  }
}

function ground(spec: StyleSpec, live: Live) {
  const box = live.blocks.bounds()
  if (box.isEmpty()) return null
  const size = box.getSize(new T.Vector3()).length(), mid = box.getCenter(new T.Vector3()), paint = spec.shade?.model === 'paint'
  const mat = flatMaterial({ ...spec, shade: { ...spec.shade, rim: 0, gloss: 0 } }, new T.MeshPhysicalMaterial({ color: paint ? 0xffffff : hex(spec.back?.floor, '#f6efe2'), roughness: 1, name: 'floor' })) as T.NodeMaterial & { opacityNode: unknown }
  mat.transparent = true
  mat.opacityNode = smoothstep(1, 0.35, positionWorld.sub(uniform(mid)).mul(vec3(1, 0, 1)).length().div(size * 4))
  Object.assign(mat, { blending: T.CustomBlending, blendSrc: T.SrcAlphaFactor, blendDst: T.OneMinusSrcAlphaFactor })
  const mesh = new T.Mesh(new T.CircleGeometry(size * 4, 64).rotateX(-Math.PI / 2), mat)
  mesh.position.set(mid.x, box.min.y - size * 0.0004, mid.z)
  mesh.receiveShadow = true
  mesh.renderOrder = -2
  mesh.name = 'style floor'
  return mesh
}

export async function makeStyle(spec: StyleSpec, live: Live): Promise<{ style: Style; notes: string[] }> {
  const model = spec.shade?.model ?? 'trace', flat = model === 'cel' || model === 'paint'
  const ready = await prepare(spec), notes: string[] = [], steps: Record<string, Step | null> = {}
  for (const [name, why] of ready.failed) notes.push(`${name}: ${why}`)
  if (flat) {
    steps.tone = plain
    steps.ink = model === 'paint' ? paintStep(spec, () => live.blocks.bounds()) : inkStep(spec)
  }
  ;(spec.post ?? []).forEach((p, i) => {
    const name = p.shader ? String(p.shader) : '', own = name && spec.shaders?.[name], order = (flat ? AT.lens + 20 : AT.tone + 20) + i
    if (own && own.stage === 'surface' && ready.surface && !ready.failed.has(name) && flat) return
    const custom = ready.posts.get(name)
    const made = custom ? custom(p, order) : own ? (own.fallback === 'skip' ? null : passStep(own.fallback, order)) : passStep(p, order)
    if (own && own.stage === 'surface' && !flat) notes.push(`${name}: surface shaders need the cel or paint model in the realtime view`)
    if (made) steps['style ' + i] = made
  })
  const style: Style = { name: spec.name, setting: rig(spec, live), steps, dispose: ready.dispose }
  if (!flat) return { style, notes }
  style.material = source => flatMaterial(spec, source, ready.surface)
  let floor: T.Mesh | null = null
  const drop = () => { floor?.removeFromParent(); floor?.geometry.dispose(); (floor?.material as T.Material | undefined)?.dispose(); floor = null }
  steps.floor = {
    order: 0,
    make(_, frame) {
      drop()
      floor = ground(spec, live)
      if (floor) live.scene.add(floor)
      frame.keep({ dispose: drop })
      return null
    },
  }
  return { style, notes }
}
