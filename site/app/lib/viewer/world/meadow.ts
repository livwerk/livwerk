import * as T from 'three/webgpu'
import { attribute, cameraPosition, cos, float, floor, fract, hash, instanceIndex, mix, mod, positionLocal, sin, smoothstep, step, textureLevel, transformNormalToView, uniform, varying, vec2, vec3 } from 'three/tsl'
import type { Live } from '../live/live'
import type { Grid } from './tile'

const SIDE = 128, GAP = 0.24, EACH = { low: 130, medium: 210, high: 290 } as const

function tuft() {
  const pos: number[] = [], tip: number[] = [], idx: number[] = []
  for (let b = 0; b < 5; b++) {
    const turn = b * 2.4, x = 0.07 * Math.cos(b * 4.1) * (b ? 1 : 0), z = 0.07 * Math.sin(b * 4.1) * (b ? 1 : 0), high = 0.2 + 0.1 * ((b * 7) % 5) / 4, lean = 0.05 + 0.03 * (b % 3), first = pos.length / 3
    for (const [k, w] of [[0, 0.011], [0.5, 0.009], [1, 0]] as const) for (const s of w ? [-1, 1] : [0]) {
      pos.push(x + Math.cos(turn) * w * s - Math.sin(turn) * lean * k * k, high * k, z + Math.sin(turn) * w * s + Math.cos(turn) * lean * k * k)
      tip.push(k)
    }
    idx.push(first, first + 1, first + 2, first + 1, first + 3, first + 2, first + 2, first + 3, first + 4)
  }
  const g = new T.BufferGeometry()
  g.setAttribute('position', new T.Float32BufferAttribute(pos, 3))
  g.setAttribute('tip', new T.Float32BufferAttribute(tip, 1))
  g.setIndex(idx)
  return g
}

export class Meadow {
  private heights = new Float32Array(SIDE * SIDE)
  private tints = new Uint8Array(SIDE * SIDE * 4)
  private high = new T.DataTexture(this.heights, SIDE, SIDE, T.RedFormat, T.FloatType)
  private tint = new T.DataTexture(this.tints, SIDE, SIDE)
  private from = uniform(new T.Vector2())
  private cell = uniform(new T.Vector2())
  private shift = uniform(new T.Vector3())
  private many = uniform(1)
  private mesh: T.Mesh<T.InstancedBufferGeometry, T.MeshStandardNodeMaterial>
  private at = ''
  on = true

  constructor(private live: Live, private pitch: number, private grids: () => Iterable<Grid>) {
    for (const t of [this.high, this.tint]) Object.assign(t, { minFilter: T.LinearFilter, magFilter: T.LinearFilter, generateMipmaps: false })
    const g = new T.InstancedBufferGeometry(), own = tuft()
    g.index = own.index
    for (const [k, a] of Object.entries(own.attributes)) g.setAttribute(k, a)
    const m = new T.MeshStandardNodeMaterial({ roughness: 0.85, metalness: 0, side: T.DoubleSide }), n = this.many, i = float(instanceIndex)
    const spot = this.cell.add(vec2(mod(i, n), floor(i.div(n)))).sub(n.mul(0.5).floor()), seed = mod(spot.x, 2048).add(mod(spot.y, 2048).mul(2048))
    const dice = [0, 1, 2, 3].map(k => hash(seed.add(k * 4194304))), toss = (k: number, by: number) => fract(dice[k]!.mul(by))
    const flat = spot.add(vec2(dice[0]!, dice[1]!)).mul(GAP), span = float(SIDE * pitch), uv = flat.sub(this.from).div(span).add(0.5 / SIDE)
    const y = textureLevel(this.high, uv, float(0)).r, e = 1 / SIDE, tone = textureLevel(this.tint, uv, float(0))
    const rise = vec2(textureLevel(this.high, uv.add(vec2(e, 0)), float(0)).r.sub(y), textureLevel(this.high, uv.add(vec2(0, e)), float(0)).r.sub(y)).div(pitch)
    const away = flat.sub(vec2(cameraPosition.x, cameraPosition.z)).length(), reach = n.mul(GAP * 0.5)
    const green = smoothstep(0.004, 0.03, tone.g.sub(tone.r.mul(0.96))), keep = green.mul(smoothstep(0.75, 0.5, rise.length())).mul(step(dice[2]!, green.mul(0.9).add(0.1)))
    const size = keep.mul(smoothstep(reach, reach.mul(0.55), away)).mul(dice[3]!.mul(0.8).add(0.55)).mul(step(0.05, tone.a))
    const turn = toss(0, 61.7).mul(6.283), c = cos(turn), s = sin(turn), p = positionLocal, tip = attribute<'float'>('tip', 'float')
    const wave = sin(flat.x.mul(0.35).add(live.clock.mul(1.7)).add(sin(flat.y.mul(0.21).add(live.clock.mul(0.6))).mul(2))).mul(0.05).add(sin(live.clock.mul(4.3).add(seed)).mul(0.012)).mul(tip).mul(tip)
    m.positionNode = vec3(p.x.mul(c).sub(p.z.mul(s)).mul(size).add(wave.mul(size)).add(flat.x), p.y.mul(size).add(y).sub(0.02), p.x.mul(s).add(p.z.mul(c)).mul(size).add(flat.y)).sub(this.shift)
    const shade = varying(tone.rgb.mul(mix(float(0.55), float(1.5), tip)).mul(toss(1, 47.3).mul(0.35).add(0.85)))
    m.colorNode = mix(shade, shade.mul(vec3(1.25, 1.08, 0.7)), varying(tip.mul(toss(2, 83.1)).mul(0.6)))
    m.normalNode = transformNormalToView(vec3(0, 1, 0))
    this.mesh = new T.Mesh(g, m)
    Object.assign(this.mesh, { frustumCulled: false, receiveShadow: true, castShadow: false, name: 'meadow', visible: false })
  }

  get root() { return this.mesh }

  update(eye: T.Vector3, floor: number, stamp: number) {
    const n = EACH[this.live.tier], span = SIDE * this.pitch
    this.mesh.visible = this.on && eye.y - floor < 60
    if (!this.mesh.visible) return
    this.many.value = n
    this.mesh.geometry.instanceCount = n * n
    this.cell.value.set(Math.floor(eye.x / GAP), Math.floor(eye.z / GAP))
    this.shift.value.set(Math.round(eye.x / 32) * 32, 0, Math.round(eye.z / 32) * 32)
    if (!this.mesh.position.equals(this.shift.value)) {
      this.mesh.position.copy(this.shift.value)
      this.mesh.updateMatrixWorld(true)
    }
    const x0 = Math.round(eye.x / 32) * 32 - span / 2, z0 = Math.round(eye.z / 32) * 32 - span / 2, key = x0 + ',' + z0 + ',' + stamp
    if (key === this.at) return
    this.at = key
    this.from.value.set(x0, z0)
    this.tints.fill(0)
    for (const g of this.grids()) {
      const i0 = Math.round((g.x - x0) / this.pitch), j0 = Math.round((g.z - z0) / this.pitch)
      for (let j = Math.max(0, -j0); j < g.side && j + j0 < SIDE; j++) for (let i = Math.max(0, -i0); i < g.side && i + i0 < SIDE; i++) {
        const to = (j + j0) * SIDE + i + i0, of = j * g.side + i
        this.heights[to] = g.high[of]!
        for (let k = 0; k < 4; k++) this.tints[to * 4 + k] = g.tint[of * 4 + k]!
      }
    }
    this.high.needsUpdate = this.tint.needsUpdate = true
  }

  dispose() {
    this.mesh.geometry.dispose()
    this.mesh.material.dispose()
    this.high.dispose()
    this.tint.dispose()
  }
}
