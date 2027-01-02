import * as T from 'three/webgpu'
import { texture, uniform } from 'three/tsl'
import { type Air, drift } from './air/air'
import { Ambient } from './ambient/ambient'
import { Hidden } from './batch/hidden'
import { Blocks } from './blocks'
import { type Turf, Meadow } from './grass'
import { Lights } from './lights'
import { type Style, Looks } from './looks'
import { Post } from './post'
import type { Setting } from './setting'
import { merge } from './setting'
import { Ocean } from './ocean/ocean'
import type { Cloud } from './splats'
import type { Coast } from './ocean/shore'
import { jig } from './shadow'
import { Dome } from './sky'
import { Governor, type Tier, grades } from './tier'
import { type Tick, Ticks } from './ticks'
import { Weather } from './weather'

export type Quality = Tier | 'auto'

export class Live {
  readonly renderer: T.WebGPURenderer
  readonly scene = new T.Scene()
  readonly camera = new T.PerspectiveCamera(40, 1, 0.1, 1000)
  readonly clock = uniform(0)
  readonly past = uniform(0)
  readonly gust = uniform(0)
  readonly lull = uniform(0)
  private pose = new T.Matrix4()
  private idle = 0
  readonly soft = new T.Scene()
  readonly depth = texture(new T.DepthTexture(1, 1, T.FloatType))
  readonly looks: Looks
  readonly blocks: Blocks
  readonly post: Post
  private base: Setting
  private told?: Setting
  private lights: Lights
  private dome: Dome
  private ticks: Ticks
  private governor: Governor
  private watcher: ResizeObserver
  private quality: Quality = 'auto'
  private frame = 0
  private flying = 0
  private last = 0
  private due = 0
  private lens: number
  readonly now = uniform(new T.Matrix4())
  readonly before = uniform(new T.Matrix4())
  readonly eye = { position: new T.Vector3(), scale: 1, limit: 1, frustum: new T.Frustum(), hidden: undefined as Hidden | undefined }
  gain = 1
  private full = 6
  cut = true
  setting: Setting
  tier: Tier = 'high'
  playing = true
  alive = true
  focus = 4
  private turf: Turf | null = null
  private grown?: Meadow
  ocean?: Ocean
  cloud?: Cloud
  private weather?: Weather
  readonly wind = uniform(new T.Vector4(0.7, 0.7, 1, 1))
  readonly wet = uniform(0)
  readonly bolt = uniform(0)
  hour?: number
  private aged = 0
  private coast: Coast | null = null
  private tides = 0
  ambient?: Ambient
  private walls: T.Box3 | null = null
  disposed = false
  onTier?: (tier: Tier) => void
  onSetting?: () => void

  get canvas() { return this.renderer.domElement as HTMLCanvasElement }
  get grade() { return grades[this.tier] }
  get fps() { return this.governor.fps }
  get time() { return this.clock.value }
  get sun() { return this.lights.sun }
  get cover() { return this.lights.cover }
  get heaven() { return this.dome.heaven }

  constructor(private host: HTMLElement, readonly device: GPUDevice, setting: Setting, private failed: (cause: unknown) => void) {
    const renderer = this.renderer = new T.WebGPURenderer({ device, reversedDepthBuffer: true })
    renderer.onDeviceLost = info => { if (!this.disposed) failed(info) }
    renderer.frameAutoUpdate = false
    renderer.shadowMap.enabled = true
    renderer.shadowMap.type = T.PCFShadowMap
    this.base = this.setting = setting
    this.lens = setting.lens
    this.looks = new Looks(this)
    this.blocks = new Blocks(this)
    this.ticks = new Ticks(() => this.touch())
    this.lights = new Lights(this.scene)
    this.dome = new Dome(this.scene, device, this.bolt as unknown as T.Node<'float'>)
    this.post = new Post(this)
    this.governor = new Governor(tier => this.step(tier), () => failed(new Error('GPU frame time is too high')))
    this.scene.add(this.blocks.group)
    host.appendChild(this.canvas)
    this.watcher = new ResizeObserver(() => this.fit())
  }

  async init() {
    await this.renderer.init()
    if (this.disposed) return
    this.eye.hidden = new Hidden(this.device)
    this.device.addEventListener('uncapturederror', this.report)
    this.apply()
    this.fit()
    this.watcher.observe(this.host)
  }

  private report = (e: GPUUncapturedErrorEvent) => { if (!this.disposed) this.failed(e.error) }

  set(setting: Setting) {
    this.base = setting
    this.apply()
  }

  style(style: Style | null) {
    this.setting = merge(this.base, style?.setting)
    this.looks.use(style)
    this.apply()
  }

  private apply() {
    const s = this.setting = merge(this.base, this.looks.style?.setting)
    this.scene.environmentIntensity = s.environment
    this.camera.near = s.camera.near
    this.camera.far = s.camera.far
    this.dome.set(s.sky)
    this.soft.fogNode = this.scene.fogNode
    this.flood()
    this.rooms()
    this.looks.use(this.looks.style)
    this.post.rebuild()
    this.weather?.dispose()
    if (this.base !== this.told) this.hour = s.hour
    this.told = this.base
    this.weather = new Weather(this)
    this.blow()
    this.look(this.lens)
    this.onSetting?.()
  }

  private blow() {
    const { sky } = this.setting, [x, z] = sky.kind === 'air' ? drift(sky.wind) : [0.7, 0.7], long = Math.hypot(x, z)
    this.wind.value.set(x / (long || 1), z / (long || 1), Math.min(3, long * 0.22), 1)
  }

  shine(sky: Air) {
    if (!this.heaven) return
    this.setting = { ...this.setting, sky }
    this.heaven.set(sky)
    this.lights.aim(sky, this.setting.sun.depth)
    if (this.time - this.aged > 5 || this.time < this.aged) {
      this.aged = this.time
      this.ambient?.renew()
    }
    this.touch()
  }

  enclose(box: T.Box3 | null) {
    this.walls = box
    const can = this.setting.sky.kind === 'air' && this.grade.ambient
    if (!can) {
      if (this.ambient) this.post.rebuild()
      this.ambient?.dispose()
      this.ambient = undefined
      return
    }
    if (!this.ambient && box) {
      this.ambient = new Ambient(this)
      this.post.rebuild()
    }
    this.ambient?.enclose(box)
    this.touch()
  }

  private flood() {
    const { sea } = this.setting
    this.ocean?.dispose()
    this.ocean = undefined
    if (!sea || !this.heaven) return this.lights.set(this.setting, this.grade.shadow, this.dome)
    this.lights.set(this.setting, this.grade.shadow, this.dome, ' sea ' + ++this.tides, builder => builder.material?.name === 'sea' ? undefined : this.ocean?.light())
    this.ocean = new Ocean(this, sea)
    if (this.coast) this.ocean.coast(this.coast)
  }

  shore(coast: Coast | null) {
    this.coast = coast
    this.ocean?.coast(coast)
    return this.ocean
  }

  private rooms() {
    const { rooms } = this.setting
    this.enclose(rooms && new T.Box3(new T.Vector3(...rooms.low), new T.Vector3(...rooms.high)))
  }

  setQuality(quality: Quality) {
    this.quality = quality
    this.step(quality === 'auto' ? 'high' : quality)
  }

  private step(tier: Tier) {
    if (this.tier === tier) return
    this.tier = tier
    this.governor.reset()
    this.flood()
    this.meadow(this.turf)
    if (!!this.ambient !== this.grade.ambient) this.enclose(this.walls)
    this.post.rebuild()
    this.fit()
    this.onTier?.(tier)
  }

  meadow(turf: Turf | null) {
    this.grown?.dispose()
    this.turf = turf
    this.grown = turf ? new Meadow(this, turf) : undefined
    this.touch()
    return this.grown
  }

  every(run: Tick, order = 0) {
    return this.ticks.add(run, order)
  }

  shade(box?: T.Box3) {
    this.full = 4
    this.lights.shade(box)
    if (box && this.ambient?.box.intersectsBox(box)) this.ambient.renew()
  }

  veil(mesh: T.Object3D) {
    this.soft.add(mesh)
    this.post.rebuild()
  }

  compile(root: T.Object3D) {
    return this.post.compile(root)
  }

  look(lens: number) {
    this.lens = lens
    const w = this.host.clientWidth, h = this.host.clientHeight
    if (!w || !h) return
    this.camera.aspect = w / h
    this.camera.setFocalLength(lens * Math.min(1, w / h))
    this.camera.updateProjectionMatrix()
    this.touch()
  }

  private fit() {
    const w = this.host.clientWidth, h = this.host.clientHeight
    if (!w || !h || this.disposed) return
    const [low, high] = this.grade.ratio
    this.renderer.setPixelRatio(Math.min(high, Math.max(low, devicePixelRatio)))
    this.renderer.setSize(w, h)
    this.look(this.lens)
  }

  touch = (frames = this.grade.settle) => {
    if (this.disposed) return
    if (!this.frame && !this.flying) this.governor.rest()
    this.due = Math.max(this.due, frames)
    this.frame ||= requestAnimationFrame(this.loop)
  }

  private loop = (now: number) => {
    this.frame = 0
    if (this.disposed) return
    const dt = Math.min((now - this.last) / 1000, 0.1)
    if (this.flying < 2) {
      this.last = now
      this.past.value = this.clock.value
      if (this.playing) this.clock.value += dt
      this.breathe(dt)
      try {
        if (this.ticks.run(dt, this.clock.value)) this.due = this.grade.settle
        if (this.sky()) this.due = Math.max(this.due, 1)
        if (this.due) this.paint()
        else this.governor.rest()
      } catch (e) { return this.failed(e) }
    }
    if (this.cover?.busy || this.ambient?.busy) this.due = Math.max(this.due, 1)
    if (this.due || this.flying) this.frame ||= requestAnimationFrame(this.loop)
  }

  private breathe(dt: number) {
    const { matrixWorld } = this.camera, moved = matrixWorld.elements.reduce((sum, v, i) => sum + Math.abs(v - this.pose.elements[i]!), 0)
    this.idle = moved > 1e-3 ? Math.max(0, Math.min(this.idle, 2.5) - dt * 3) : this.idle + dt
    this.pose.copy(matrixWorld)
    this.lull.value = this.gust.value
    if (this.playing) this.gust.value += dt * Math.min(1, Math.max(0, 2.5 - this.idle))
  }

  private sky() {
    return !!this.heaven && this.heaven.frame(this.camera, this.clock.value, this.playing && this.alive)
  }

  private draw() {
    this.renderer.updateFrame()
    jig.value = (jig.value + 1) % 64
    this.camera.updateMatrixWorld()
    if (this.cloud) return this.renderer.render(this.cloud.scene, this.camera)
    this.before.value.copy(this.now.value)
    this.now.value.multiplyMatrices(this.camera.projectionMatrix, this.camera.matrixWorldInverse)
    this.eye.position.setFromMatrixPosition(this.camera.matrixWorld)
    this.ocean?.face(this.camera)
    this.eye.scale = this.host.clientHeight * this.renderer.getPixelRatio() / (2 * Math.tan(this.camera.fov * Math.PI / 360))
    this.eye.limit = this.grade.error
    this.blocks.group.updateMatrixWorld()
    if (this.blocks.sync()) this.shade()
    this.lights.frame(this.camera)
    this.eye.frustum.setFromProjectionMatrix(this.now.value, this.camera.coordinateSystem, this.camera.reversedDepth)
    this.eye.hidden?.aim(this.camera)
    this.blocks.cull(true)
    this.ambient?.frame()
    this.blocks.cull(!!this.cover?.drawing || this.full-- > 0)
    this.renderer.toneMappingExposure = this.setting.exposure * this.gain
    this.post.render()
    this.cut = false
    if (this.eye.hidden) this.eye.hidden.take(this.post.depth, this.now.value, this.camera)
  }

  private paint() {
    this.due--
    this.flying++
    this.draw()
    this.device.queue.onSubmittedWorkDone().then(() => {
      this.flying--
      if (!this.disposed) this.governor.mark(performance.now(), this.tier, this.quality === 'auto')
    }, this.failed)
  }

  async settled(frames = 2) {
    for (let i = 0; i < frames || (i < 60 && this.heaven && !this.heaven.gpu.settled); i++) {
      this.sky()
      this.draw()
      if (i % 2) await this.device.queue.onSubmittedWorkDone()
    }
    this.governor.reset()
    this.touch()
  }

  async picture() {
    await this.settled(this.grade.settle)
    this.draw()
    return new Promise<Blob | null>(done => this.canvas.toBlob(done))
  }

  dispose() {
    if (this.disposed) return
    this.disposed = true
    cancelAnimationFrame(this.frame)
    this.watcher.disconnect()
    this.device.removeEventListener('uncapturederror', this.report)
    this.eye.hidden?.dispose()
    this.ambient?.dispose()
    this.grown?.dispose()
    this.weather?.dispose()
    this.ocean?.dispose()
    this.ticks.clear()
    this.looks.dispose()
    this.blocks.clear()
    this.lights.dispose()
    this.dome.dispose()
    this.post.dispose()
    this.canvas.remove()
    this.renderer.dispose()
    this.device.destroy()
  }
}
