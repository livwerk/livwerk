import * as T from 'three/webgpu'
import { Fn, cameraPosition, cameraWorldMatrix, dFdx, dFdy, float, instanceIndex, max, mrt, normalView, positionGeometry, positionWorld, sampler, screenUV, smoothstep, texture, uniform, varying, vec3, vec4, viewportDepthTexture, viewportTexture, wgsl, wgslFn } from 'three/tsl'
import type { Sea } from '../air/read'
import { units } from '../air/heaven'
import type { Live } from '../live'
import { grain } from '../shadow'
import { type Coast, Shore } from './shore'
import { Manta } from './manta'
import { School } from './school'
import { Spray } from './spray'
import { Tide } from './tide'
import code from './water.wgsl?raw'

const parts = code.trim().split(/\n(?=fn |struct )/), nodes = new Map(parts.map(p => [p.match(/^(?:fn|struct) (\w+)/)![1]!, wgsl(p)]))
const source = (name: string) => parts.find(p => p.startsWith('fn ' + name + '('))!
const use = (name: string, own: string[], air: string[] = []) => wgslFn(source(name), [...air.map(n => units.get(n)!), ...own.map(n => nodes.get(n)!)])
const place = use('sea_place', ['sea_noise', 'sea_coast', 'sea_roll', 'sea_calm'])
const shade = use('sea_shade', ['sea_noise', 'sea_coast', 'sea_roll', 'sea_calm', 'sea_line', 'sea_depth', 'sea_trace', 'SeaLook', 'sea_look'], ['air_spot', 'air_clear', 'air_moved', 'air_cloud', 'air_star', 'air_seen'])
const carried = use('sea_drift', ['sea_noise', 'sea_coast', 'sea_roll'])
const caustic = use('sea_caustic', [])
export const dive = use('sea_dive', ['sea_noise'])
const mote = use('sea_mote', [])
const MOTES = 1400

function sheet(many: number) {
  const rings: number[] = [], at: number[] = []
  for (let r = 0.3; r < 26000; r *= r < 160 ? 1.02 : 1.06) rings.push(r)
  rings.forEach((r, j) => {
    for (let i = 0; i < many; i++) {
      const t = (i + (j % 2) / 2) / many * 2 * Math.PI
      at.push(Math.sin(t) * r, 0, Math.cos(t) * r)
    }
  })
  const column = (rings.length - 1) * 6, index = new Uint32Array(column * many * 1.5)
  for (let i = 0, k = 0; i < many * 1.5; i++) for (let j = 0; j + 1 < rings.length; j++) {
    const [a, b, c, d] = [[j, i], [j, i + 1], [j + 1, i], [j + 1, i + 1]].map(([j, i]) => j! * many + i! % many) as [number, number, number, number]
    for (const v of j % 2 ? [a, d, b, a, c, d] : [a, c, b, c, d, b]) index[k++] = v
  }
  const g = new T.BufferGeometry()
  g.setAttribute('position', new T.Float32BufferAttribute(at, 3))
  g.setIndex(new T.BufferAttribute(index, 1))
  return { g, face: (camera: T.PerspectiveCamera) => {
    const way = camera.getWorldDirection(new T.Vector3()), half = Math.atan(Math.tan(camera.fov * Math.PI / 360) * camera.aspect) + Math.abs(way.y) + 0.25, wide = Math.ceil(half / Math.PI * many)
    if (wide > many / 2) return g.setDrawRange(0, column * many)
    const from = (Math.round(Math.atan2(way.x, way.z) / (2 * Math.PI) * many) - (wide >> 1) + many) % many
    g.setDrawRange(column * from, column * wide)
  } }
}

export class Ocean {
  readonly mesh: T.Mesh<T.BufferGeometry, T.NodeMaterial>
  readonly tide: Tide
  readonly absorb = uniform(new T.Vector3())
  readonly tint = uniform(new T.Vector3())
  readonly level: T.UniformNode<'float', number>
  private middle = uniform(new T.Vector2())
  readonly sizes: T.UniformNode<'vec3', T.Vector3>
  private shore?: Shore
  private spray?: Spray
  private blank = new T.DataTexture(new Float32Array(4), 1, 1, T.RGBAFormat, T.FloatType)
  private coastMap: T.TextureNode[] = []
  private area = uniform(new T.Vector4())
  private form = uniform(new T.Vector4())
  private motes: T.Mesh<T.InstancedBufferGeometry, T.NodeMaterial>
  readonly face: (camera: T.PerspectiveCamera) => void
  private beat = uniform(0)
  private last = 0
  private life: { dispose(): void }[] = []
  private stop: () => void

  constructor(private live: Live, readonly sea: Sea) {
    const heaven = live.heaven!, { gpu } = heaven, sky = live.setting.sky, wind = sky.kind === 'air' ? sky.wind : { from: 250, speed: 6 }
    this.tide = new Tide(live.device, sea, wind)
    this.level = uniform(sea.level)
    this.sizes = uniform(new T.Vector3(...this.tide.sizes))
    const top = Math.max(...sea.tint, 0.02)
    this.tint.value.set(...sea.tint)
    this.absorb.value.set(...sea.tint.map(c => ((1 - c / top) * 1.5 + 0.35) / Math.max(0.05, sea.clarity)) as [number, number, number])
    const high = 4 * Math.sqrt(sea.waves.reduce((s, w) => s + w[2] * w[2], 0) / 2)
    this.form.value.set(high, 7 + high * 4, 4.2 + high * 1.6, 0)
    this.blank.minFilter = this.blank.magFilter = T.LinearFilter
    this.blank.needsUpdate = true
    const map = () => { const t = texture(this.blank); this.coastMap.push(t as unknown as T.TextureNode); return t }
    const tide = texture(this.tide.map), wrap = sampler(tide), coast = map(), hold = sampler(coast), coastLow = map(), holdLow = sampler(coastLow)
    const flat = positionGeometry.xz.add(this.middle).toVar()
    const common = { time: live.clock, level: this.level, tide, wrap, sizes: this.sizes, area: this.area, form: this.form }
    const material = new T.NodeMaterial()
    Object.assign(material, { name: 'sea', transparent: true, depthWrite: true, side: T.DoubleSide, lights: false, forceSinglePass: true })
    material.positionNode = place({ ...common, p: flat, eye: cameraPosition, shore: coast, samp: hold }) as unknown as T.Node<'vec3'>
    const p = flat.toVarying('seaFlat'), lens = uniform(new T.Vector2()).onRenderUpdate((_, self) => { self.value.set(live.camera.near, live.camera.far) })
    const copy = viewportDepthTexture as unknown as (uv: T.Node, level: null, into: T.DepthTexture) => T.TextureNode
    const under = viewportTexture(screenUV, null, new T.FramebufferTexture(1, 1)), depth = copy(screenUV, null, new T.DepthTexture(1, 1, T.FloatType))
    const { sky: clear, domes } = gpu
    material.colorNode = Fn(() => shade({
      ...common, spot: positionWorld, p, dx: dFdx(p), dy: dFdy(p), eye: cameraPosition, uv: screenUV, jitter: grain(), shore: coastLow, samp: holdLow,
      view: live.now, lens, under, depth, sun: heaven.toward, beam: heaven.beam, lit: (live.cover as unknown as T.Node<'vec4'>).x, absorb: this.absorb, tint: this.tint, foamy: float(sea.foam),
      clear_tex: texture(clear), one: texture(domes[0]), two: texture(domes[1]), dome: sampler(domes[0]), flow: heaven.flow, turn: heaven.turn, ground: heaven.ground, stars: heaven.stars, even: heaven.even,
    }))() as unknown as T.Node<'vec4'>
    const a = live.now.mul(vec4(positionWorld, 1)), b = live.before.mul(vec4(positionWorld.sub(carried({ p, shore: coastLow, samp: holdLow, area: this.area, time: live.clock, form: this.form, beat: this.beat }) as unknown as T.Node<'vec3'>), 1))
    material.mrtNode = mrt({ normal: vec4(normalView, 0.1), velocity: vec4(a.xy.div(a.w).sub(b.xy.div(b.w)), 0, 1) })
    const { g, face } = sheet(live.grade.grass < 0.5 ? 256 : live.grade.grass < 1 ? 512 : 768)
    this.face = face
    this.mesh = new T.Mesh(g, material)
    Object.assign(this.mesh, { name: 'sea', frustumCulled: false, renderOrder: 10, raycast: () => {} })
    live.scene.add(this.mesh)
    this.motes = this.drift()
    live.scene.add(this.motes)
    this.stop = live.every(() => {
      const { x, z } = live.camera.position
      this.middle.value.set(Math.round(x), Math.round(z))
      this.beat.value = Math.min(0.1, Math.max(0, live.time - this.last))
      this.last = live.time
      this.tide.run(live.time)
      this.motes.visible = live.camera.position.y < sea.level
      live.soft.visible = !this.motes.visible
      if (this.shore?.move(x, z)) {
        for (const t of this.coastMap) t.value = this.shore.map
        this.area.value.copy(this.shore.area.value)
        this.spray?.set(this.shore.crags)
      }
      return live.playing && live.alive
    }, 78)
  }

  private drift() {
    const g = new T.InstancedBufferGeometry(), { live } = this, heaven = live.heaven!
    g.setAttribute('position', new T.Float32BufferAttribute([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0], 3))
    g.setIndex([0, 1, 2, 0, 2, 3])
    g.instanceCount = MOTES
    const material = new T.NodeMaterial(), corner = positionGeometry.xy, axis = (x: number, y: number) => cameraWorldMatrix.mul(uniform(new T.Vector4(x, y, 0, 0))).xyz
    Object.assign(material, { name: 'motes', transparent: true, depthWrite: false, lights: false, fog: false })
    material.positionNode = mote({ k: float(instanceIndex), eye: cameraPosition, corner, time: live.clock, right: axis(1, 0), up: axis(0, 1), level: this.level }) as unknown as T.Node<'vec3'>
    material.colorNode = vec4(vec3(heaven.beam as unknown as T.Node<'vec3'>).mul(0.16).add(0.04), smoothstep(1, 0.2, varying(corner).length()).mul(0.4))
    const mesh = new T.Mesh(g, material)
    Object.assign(mesh, { name: 'motes', frustumCulled: false, renderOrder: 11, visible: false, raycast: () => {} })
    return mesh
  }

  settle(box: T.Box3) {
    for (const x of this.life.splice(0)) x.dispose()
    const { fish = 0, mantas = 0, level } = this.sea, span = 26, wind = this.live.wind.value
    if (!box.isEmpty() && box.max.y < level + 1) wind.set(wind.x, wind.y, Math.min(wind.z, 0.45), 0.35)
    if (!fish && !mantas || box.isEmpty()) return
    const mid = box.getCenter(new T.Vector3()), half = box.getSize(new T.Vector3()).multiplyScalar(0.5), wide = (v: number) => Math.min(span, Math.max(6, v))
    const low: [number, number, number] = [mid.x - wide(half.x), Math.min(box.min.y + 0.8, level - 2), mid.z - wide(half.z)], high: [number, number, number] = [mid.x + wide(half.x), level - 0.8, mid.z + wide(half.z)]
    if (fish) this.life.push(new School(this.live, { count: fish, low, high }))
    if (mantas) this.life.push(new Manta(this.live, { count: mantas, low: [low[0], low[1] + 1, low[2]], high }))
  }

  coast(coast: Coast | null) {
    this.shore?.dispose()
    this.spray?.dispose()
    this.spray = undefined
    this.area.value.w = 0
    for (const t of this.coastMap) t.value = this.blank
    this.shore = coast ? new Shore(coast, this.sea.level) : undefined
    if (coast) this.spray = new Spray(this.live, this.form.value)
    this.live.touch()
  }

  renew() {
    this.shore?.renew()
  }

  light() {
    const tide = texture(this.tide.map)
    return max(caustic({ p: positionWorld, level: this.level, sun: this.live.heaven!.toward, tide, wrap: sampler(tide), sizes: this.sizes }) as unknown as T.Node<'float'>, 0)
  }

  dispose() {
    this.stop()
    for (const x of this.life) x.dispose()
    this.spray?.dispose()
    this.shore?.dispose()
    this.mesh.removeFromParent()
    this.mesh.geometry.dispose()
    this.mesh.material.dispose()
    this.motes.removeFromParent()
    this.motes.geometry.dispose()
    this.motes.material.dispose()
    this.tide.dispose()
    this.blank.dispose()
  }
}
