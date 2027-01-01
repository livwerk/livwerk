import * as T from 'three/webgpu'
import { uniform } from 'three/tsl'
import { Blocks } from './blocks'
import { Lights } from './lights'
import { type Style, Looks } from './looks'
import { Post } from './post'
import type { Setting } from './setting'
import { merge } from './setting'
import { Dome } from './sky'
import { Governor, type Tier, grades } from './tier'
import { type Tick, Ticks } from './ticks'

export type Quality = Tier | 'auto'

export class Live {
  readonly renderer: T.WebGPURenderer
  readonly scene = new T.Scene()
  readonly camera = new T.PerspectiveCamera(40, 1, 0.1, 1000)
  readonly clock = uniform(0)
  readonly looks: Looks
  readonly blocks: Blocks
  readonly post: Post
  private base: Setting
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
  setting: Setting
  tier: Tier = 'high'
  playing = true
  disposed = false
  onTier?: (tier: Tier) => void

  get canvas() { return this.renderer.domElement as HTMLCanvasElement }
  get grade() { return grades[this.tier] }
  get fps() { return this.governor.fps }
  get time() { return this.clock.value }
  get sun() { return this.lights.sun }

  constructor(private host: HTMLElement, readonly device: GPUDevice, setting: Setting, private failed: (cause: unknown) => void) {
    const renderer = this.renderer = new T.WebGPURenderer({ device, reversedDepthBuffer: true })
    renderer.onDeviceLost = info => { if (!this.disposed) failed(info) }
    renderer.shadowMap.enabled = true
    renderer.shadowMap.type = T.PCFShadowMap
    this.base = this.setting = setting
    this.lens = setting.lens
    this.looks = new Looks(this)
    this.blocks = new Blocks(this)
    this.ticks = new Ticks(() => this.touch())
    this.lights = new Lights(this.scene)
    this.dome = new Dome(this.scene)
    this.post = new Post(this)
    this.governor = new Governor(tier => this.step(tier), () => failed(new Error('GPU frame time is too high')))
    this.scene.add(this.blocks.group)
    host.appendChild(this.canvas)
    this.watcher = new ResizeObserver(() => this.fit())
  }

  async init() {
    await this.renderer.init()
    if (this.disposed) return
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
    this.looks.use(style)
    this.apply()
  }

  private apply() {
    const s = this.setting = merge(this.base, this.looks.style?.setting)
    this.renderer.toneMappingExposure = s.exposure
    this.scene.fog = s.haze.density ? new T.FogExp2(s.haze.color, s.haze.density) : null
    this.scene.environmentIntensity = s.environment
    this.camera.near = s.camera.near
    this.camera.far = s.camera.far
    this.dome.set(s.sky)
    this.lights.set(s, this.grade.shadow)
    this.looks.use(this.looks.style)
    this.post.rebuild()
    this.look(s.lens)
  }

  setQuality(quality: Quality) {
    this.quality = quality
    this.step(quality === 'auto' ? 'high' : quality)
  }

  private step(tier: Tier) {
    if (this.tier === tier) return
    this.tier = tier
    this.governor.reset()
    this.lights.set(this.setting, this.grade.shadow)
    this.post.rebuild()
    this.fit()
    this.onTier?.(tier)
  }

  every(run: Tick, order = 0) {
    return this.ticks.add(run, order)
  }

  shade() {
    this.lights.sun.shadow.needsUpdate = true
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

  touch = (frames = 1) => {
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
      if (this.playing) this.clock.value += dt
      try {
        if (this.ticks.run(dt, this.clock.value)) this.due = Math.max(this.due, 1)
        if (this.due) this.paint()
        else this.governor.rest()
      } catch (e) { return this.failed(e) }
    }
    if (this.due || this.flying) this.frame ||= requestAnimationFrame(this.loop)
  }

  private paint() {
    this.due--
    this.flying++
    this.post.render()
    this.device.queue.onSubmittedWorkDone().then(() => {
      this.flying--
      if (!this.disposed) this.governor.mark(performance.now(), this.tier, this.quality === 'auto')
    }, this.failed)
  }

  async settled() {
    this.post.render()
    await this.device.queue.onSubmittedWorkDone()
  }

  async picture() {
    this.post.render()
    return new Promise<Blob | null>(done => this.canvas.toBlob(done))
  }

  dispose() {
    if (this.disposed) return
    this.disposed = true
    cancelAnimationFrame(this.frame)
    this.watcher.disconnect()
    this.device.removeEventListener('uncapturederror', this.report)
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
