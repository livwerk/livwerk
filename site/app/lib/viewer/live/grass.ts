import { cameraPosition, instanceIndex, int, mix, normalize, positionGeometry, texture, transformNormalToView, uniform, varying, vec2, vec3, wgsl, wgslFn } from 'three/tsl'
import * as T from 'three/webgpu'
import { drift } from './air/air'
import code from './grass.wgsl?raw'
import type { Live } from './live'

export interface Patch { x: number; z: number; step: number; n: number }
export interface Turf {
  fill(at: Patch, out: { height: Float32Array; cover: Float32Array; tint: Uint8Array }): void
  height?: number
  reach?: number
}

const parts = code.trim().split(/\n(?=fn )/), units = parts.map(p => wgsl(p))
const place = wgslFn(parts[3]!, [units[0]!, units[1]!, units[2]!]), tone = wgslFn(parts[4]!, [units[0]!, units[1]!])
const SIDE = 160
const rings = [
  { cell: 0.05, n: 240, size: [1, 0.0045], rows: 3 },
  { cell: 0.14, n: 320, size: [1.1, 0.011], rows: 2 },
  { cell: 0.5, n: 360, size: [1.25, 0.05], rows: 1 },
] as const

function blade(rows: number, many: number) {
  const g = new T.InstancedBufferGeometry(), at: number[] = [], index: number[] = []
  for (let r = 0; r < rows; r++) at.push(-1, r / rows, 0, 1, r / rows, 0)
  at.push(0, 1, 0)
  for (let r = 0; r < rows - 1; r++) index.push(r * 2, r * 2 + 1, r * 2 + 2, r * 2 + 1, r * 2 + 3, r * 2 + 2)
  index.push(rows * 2 - 2, rows * 2 - 1, rows * 2)
  g.setAttribute('position', new T.Float32BufferAttribute(at, 3))
  g.setIndex(index)
  g.instanceCount = many
  return g
}

class Ring {
  readonly mesh: T.Mesh<T.InstancedBufferGeometry, T.MeshStandardNodeMaterial>
  private land: T.DataTexture
  private tint: T.DataTexture
  private area = uniform(new T.Vector3())
  private middle = new T.Vector2(Infinity, 0)
  private half: number
  private height = new Float32Array(SIDE * SIDE)
  private cover = new Float32Array(SIDE * SIDE)
  private colors = new Uint8Array(SIDE * SIDE * 4)
  private pairs = new Float32Array(SIDE * SIDE * 4)

  constructor(private turf: Turf, spec: typeof rings[number], inner: number, share: number, wind: T.UniformNode<'vec4', T.Vector4>) {
    const n = Math.round(spec.n * Math.sqrt(share)), cell = spec.cell / Math.sqrt(share), tall = turf.height ?? 0.16
    this.half = n * cell / 2
    this.land = new T.DataTexture(this.pairs, SIDE, SIDE, T.RGBAFormat, T.FloatType)
    this.tint = new T.DataTexture(this.colors, SIDE, SIDE)
    this.tint.colorSpace = T.SRGBColorSpace
    const mat = new T.MeshStandardNodeMaterial({ side: T.DoubleSide, roughness: 0.78, metalness: 0 })
    mat.name = 'grass'
    const common = { i: instanceIndex, n: int(n), eye: cameraPosition, cell: uniform(cell), area: this.area }
    const size = vec3(spec.size[0] * tall, spec.size[1] / Math.sqrt(share), 0)
    mat.positionNode = place({ ...common, side: positionGeometry.xy, reach: vec2(inner, this.half), blade: size, wind, land: texture(this.land) }) as unknown as T.Node<'vec3'>
    mat.colorNode = varying(tone({ ...common, t: positionGeometry.y, tint: texture(this.tint) }) as unknown as T.Node<'vec3'>)
    mat.normalNode = transformNormalToView(normalize(mix(vec3(0, 1, 0), vec3(positionGeometry.x.mul(0.6), 0.7, 0.3), 0.35)))
    this.mesh = new T.Mesh(blade(spec.rows, n * n), mat)
    Object.assign(this.mesh, { name: 'grass', frustumCulled: false, receiveShadow: true, castShadow: false, raycast: () => {} })
    this.mesh.userData.still = true
  }

  get outer() { return this.half }

  move(x: number, z: number) {
    if (Math.max(Math.abs(x - this.middle.x), Math.abs(z - this.middle.y)) < this.half * 0.12) return false
    const step = this.half * 2.3 / (SIDE - 1)
    this.middle.set(x, z)
    const at = { x: Math.round(x / step) * step - step * SIDE / 2, z: Math.round(z / step) * step - step * SIDE / 2, step, n: SIDE }
    this.turf.fill(at, { height: this.height, cover: this.cover, tint: this.colors })
    for (let i = 0; i < SIDE * SIDE; i++) {
      this.pairs[i * 4] = this.height[i]!
      this.pairs[i * 4 + 1] = this.cover[i]!
    }
    this.land.needsUpdate = this.tint.needsUpdate = true
    this.area.value.set(at.x, at.z, step)
    return true
  }

  renew() {
    this.middle.x = Infinity
  }

  dispose() {
    this.mesh.removeFromParent()
    this.mesh.geometry.dispose()
    this.mesh.material.dispose()
    this.land.dispose()
    this.tint.dispose()
  }
}

export class Meadow {
  private rings: Ring[] = []
  private wind = uniform(new T.Vector4())
  private stop: () => void

  constructor(live: Live, turf: Turf) {
    let inner = 0
    for (const spec of rings) {
      if (turf.reach && inner > turf.reach) break
      const ring = new Ring(turf, spec, inner, live.grade.grass, this.wind)
      inner = ring.outer * 0.9
      this.rings.push(ring)
      live.scene.add(ring.mesh)
    }
    this.stop = live.every(() => {
      const sky = live.setting.sky, [x, z] = sky.kind === 'air' ? drift(sky.wind) : [0.7, 0.7], long = Math.hypot(x, z) || 1
      this.wind.value.set(x / long, z / long, Math.min(2.5, long * 0.25), live.time)
      if (!this.visible) return false
      let one = false
      for (const r of this.rings) one = one || r.move(live.camera.position.x, live.camera.position.z)
      return live.playing && live.alive
    }, 80)
  }

  renew() {
    for (const r of this.rings) r.renew()
  }

  get visible() {
    return this.rings.some(r => r.mesh.visible)
  }

  set visible(on: boolean) {
    for (const r of this.rings) r.mesh.visible = on
  }

  dispose() {
    this.stop()
    for (const r of this.rings) r.dispose()
  }
}
