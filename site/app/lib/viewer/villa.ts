import * as T from 'three/webgpu'
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js'
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js'
import { pass } from 'three/tsl'
import { bloom } from 'three/examples/jsm/tsl/display/BloomNode.js'
import { ao } from 'three/examples/jsm/tsl/display/GTAONode.js'
import { freeModel, readModel, type Model } from './model'
import { reuse } from './reuse'
import { activeView, sceneStage, sceneInfo } from './active'
import { Display, type DisplayOptions } from './display'
import { boxOf } from './model'

const shots: Record<string, [number, number, number, number, number, number, number]> = {
  living: [-5.45, 1.55, -0.75, 0.6, 1.6, 4.3, 19],
  hearth: [-0.35, 1.2, 3.45, 3.2, 1.05, 6.05, 32],
  parlour: [2.9, 1.5, 6.6, -0.9, 0.75, 1.6, 27],
  table: [0.75, 0.95, 3.95, -0.2, 0.56, 2.6, 45],
  terrace: [-9.6, 1.5, 22.6, 2.2, 3, 8, 24],
}

function atmosphere() {
  const width = 512, height = 256, data = new Uint8Array(width * height * 4)
  const low = new T.Color(0xe5eeff), high = new T.Color(0x4286de)
  const tint = new T.Color()
  for (let y = 0; y < height; y++) {
    const elevation = Math.sin(Math.PI * (y / height - 0.5))
    tint.copy(low).lerp(high, Math.max(0, elevation) ** 0.55)
    if (elevation < 0) tint.lerp(new T.Color(0x998068), Math.min(1, -elevation * 6))
    for (let x = 0; x < width; x++) {
      const i = (y * width + x) * 4
      data[i] = Math.round(tint.r * 255)
      data[i + 1] = Math.round(tint.g * 255)
      data[i + 2] = Math.round(tint.b * 255)
      data[i + 3] = 255
    }
  }
  const texture = new T.DataTexture(data, width, height)
  texture.mapping = T.EquirectangularReflectionMapping
  texture.magFilter = texture.minFilter = T.LinearFilter
  texture.needsUpdate = true
  return texture
}

export async function connectGPU() {
  const adapter = await navigator.gpu?.requestAdapter({ powerPreference: 'high-performance' })
  const ram = (navigator as Navigator & { deviceMemory?: number }).deviceMemory
  if (!adapter || adapter.info?.isFallbackAdapter || (ram && ram < 8) ||
      adapter.limits.maxTextureDimension2D < 8192 || adapter.limits.maxBufferSize < 512 * 1024 ** 2) {
    throw new Error('Insufficient WebGPU resources')
  }
  return adapter.requestDevice({ requiredLimits: {maxBufferSize: 512 * 1024 ** 2} })
}

export class Villa {
  private renderer: T.Renderer
  private camera = new T.PerspectiveCamera(60, 1, 0.065, 16000)
  private scene = new T.Scene()
  private sky = atmosphere()
  private controls: OrbitControls
  private sun = new T.DirectionalLight(0xffe3ba, 4.5)
  private pipeline: T.RenderPipeline
  private resize: ResizeObserver
  private model?: Model
  private display?: Display
  private settings: DisplayOptions = { scope: 'All', anchor: '', radius: 1, detail: 'Full' }
  private selected = ''
  private replan?: ReturnType<typeof setTimeout>
  private frame = 0
  private epoch = 0
  private disposed = false
  private pending = false
  private waiting = false
  private busyFrames = 0
  private lens = 19
  private shot = ''
  private postCleanup: () => void
  private get canvas() { return this.renderer.domElement as HTMLCanvasElement }

  constructor(private host: HTMLElement, private device: GPUDevice, private failed: (cause: unknown) => void) {
    const backend = new T.WebGPUBackend({device})
    const renderer = this.renderer = new T.Renderer(backend)
    renderer.library = new T.StandardNodeLibrary()
    renderer.onDeviceLost = info => { if (!this.disposed) failed(info) }
    renderer.shadowMap.enabled = true
    renderer.shadowMap.type = T.PCFShadowMap
    renderer.toneMapping = T.ACESFilmicToneMapping
    renderer.toneMappingExposure = 1.04
    renderer.setPixelRatio(Math.min(2, Math.max(1.4, window.devicePixelRatio)))
    const sky = new T.HemisphereLight(0xfff5e6, 0xf1cba6, 1.02)
    const light = this.sun
    light.target.position.set(0, 1, 4)
    light.position.set(-10, 14, 21)
    light.castShadow = true
    Object.assign(light.shadow.camera, { left:-14, right:14, bottom:-13, top:13, near:0.4, far:56 })
    light.shadow.camera.updateProjectionMatrix()
    light.shadow.mapSize.set(4096,4096)
    light.shadow.normalBias = 0.014
    light.shadow.bias = -0.00012
    light.shadow.radius = 2.7
    light.shadow.autoUpdate = false
    const fire = new T.PointLight(0xff8b39, 4, 3.2)
    fire.position.set(3.68, 0.96, 6.35)
    const glow = new T.PointLight(0xffd79f, 8, 7)
    glow.position.set(-0.4, 4.18, 3.3)
    const daylight = new T.DirectionalLight(0xfff2d6, 0.53)
    daylight.position.set(1, 1.3, 4)
    this.scene.add(sky, light, light.target, fire, glow, daylight)
    this.scene.fog = new T.FogExp2(0xc6dcf5, 0.000155)
    this.scene.background = this.sky
    this.scene.environment = this.sky
    this.scene.environmentIntensity = 0.42
    const scenePass = pass(this.scene, this.camera)
    const image = scenePass.getTextureNode()
    const depth = scenePass.getTextureNode('depth')
    const contact = ao(depth, null!, this.camera)
    contact.resolutionScale = 0.75
    contact.radius.value = 0.62
    contact.thickness.value = 0.42
    contact.samples.value = 16
    const lit = image.mul(contact.getTextureNode().r.mul(0.86).add(0.14))
    const halo = bloom(lit, 0.14, 0.35, 1.4)
    this.pipeline = new T.RenderPipeline(renderer)
    this.pipeline.outputNode = lit.add(halo)
    this.postCleanup = () => { halo.dispose(); contact.dispose(); scenePass.dispose() }
    host.appendChild(this.canvas)
    this.controls = new OrbitControls(this.camera, this.canvas)
    this.controls.screenSpacePanning = true
    this.controls.minDistance = 0.1
    this.controls.maxDistance = 75
    this.controls.addEventListener('change', () => {
      this.invalidate()
      if (!this.display || this.settings.detail === 'Full') return
      clearTimeout(this.replan)
      this.replan = setTimeout(() => this.configure({}), 130)
    })
    this.resize = new ResizeObserver(() => this.fit())
    this.resize.observe(host)
  }

  async init() {
    await this.renderer.init()
    this.device.addEventListener('uncapturederror', this.deviceError)
    this.fit()
  }

  private deviceError = (e: GPUUncapturedErrorEvent) => { if (!this.disposed) this.failed(e.error) }

  private fit() {
    const w = this.host.clientWidth, h = this.host.clientHeight
    if (!w || !h || this.disposed) return
    this.renderer.setSize(w, h)
    this.camera.aspect = w/h
    this.camera.setFocalLength(this.lens * Math.min(1, w/h))
    this.camera.updateProjectionMatrix()
    this.invalidate()
  }

  look(name: string) {
    const [x,y,z,tx,ty,tz,lens] = shots[name] ?? shots.living!
    this.shot = name
    this.lens = lens
    this.camera.position.set(x,y,z)
    this.controls.target.set(tx,ty,tz)
    this.controls.update()
    this.fit()
  }

  configure(change: Partial<DisplayOptions>) {
    Object.assign(this.settings, change)
    if (change.scope === 'Nearby' && !change.anchor) this.settings.point = this.controls.target.clone()
    this.display?.plan(this.camera, this.selected)
    this.sun.shadow.needsUpdate = true
    this.invalidate()
  }

  select(id: string) {
    this.selected = id
    if (!id || !this.model?.parts.has(id)) return
    if (this.settings.scope === 'Solo' || this.settings.scope === 'Context') this.configure({ anchor: id })
    else if (this.settings.detail !== 'Full') this.configure({})
  }

  focus(id: string) {
    const parts = this.model?.parts.get(id)
    if (!parts?.length) return this.look(this.shot)
    const bounds = boxOf(parts)
    if (bounds.isEmpty()) return
    const dir = this.camera.position.clone().sub(this.controls.target).normalize()
    const distance = Math.max(0.15, bounds.getSize(new T.Vector3()).length() / (1.65 * Math.tan(T.MathUtils.degToRad(this.camera.fov / 2))))
    bounds.getCenter(this.controls.target)
    this.camera.position.copy(this.controls.target).addScaledVector(dir, distance)
    this.controls.update()
    this.invalidate()
  }

  pick(x: number, y: number) {
    if (!this.model || !this.controls.enabled) return ''
    const rect = this.canvas.getBoundingClientRect()
    if (!rect.width || !rect.height) return ''
    const ray = new T.Raycaster()
    ray.setFromCamera(new T.Vector2(2 * (x - rect.left) / rect.width - 1, 1 - 2 * (y - rect.top) / rect.height), this.camera)
    const hit = ray.intersectObject(this.model.root)[0]
    for (let node: T.Object3D | undefined = hit?.object ?? this.display?.pick(ray.ray); node; node = node.parent ?? undefined) {
      const name = this.model.names.get(node)
      if (name) return name
    }
    return ''
  }

  async load(data: ArrayBuffer, shot: string) {
    const ticket = ++this.epoch
    const model = await readModel(new GLTFLoader(), data, true)
    if (this.disposed || ticket !== this.epoch) return freeModel(model)
    const old = this.model
    model.root.traverse(o => {
      if (!(o instanceof T.Mesh)) return
      for (const material of [o.material].flat()) {
        if (material.name === 'poolWater') {
          material.opacity = 0.65
          material.envMapIntensity = 2.5
        }
        if (material.map) material.map.anisotropy = 8
      }
    })
    this.display?.dispose()
    if (old) {
      if (activeView.value?.model === old) activeView.value = null
      this.scene.remove(old.root)
    }
    const kept = old ? reuse(old, model) : new Set<T.Object3D>()
    this.model = model
    this.scene.add(model.root)
    activeView.value = { model, camera: this.camera, canvas: this.canvas, scene: this.scene, controls: this.controls, touch: this.invalidate }
    this.sun.shadow.needsUpdate = true
    if (shot !== this.shot) this.look(shot)
    sceneStage.value = this
    this.display = new Display(model, this.settings, info => { sceneInfo.value = info }, kept)
    this.scene.add(this.display.context)
    this.display.plan(this.camera, this.selected)
    await this.paint()
  }

  private invalidate = () => {
    if (this.disposed || !this.model) return
    if (this.waiting) { this.pending = true; return }
    if (this.frame) return
    this.frame = requestAnimationFrame(() => {
      this.frame = 0
      this.paint().catch(this.failed)
    })
  }

  private async paint() {
    if (this.disposed || !this.model || this.waiting) return
    this.waiting = true
    const at = performance.now()
    try {
      if (this.display?.step(this.camera)) this.sun.shadow.needsUpdate = true
      this.pipeline.render()
      await this.device.queue.onSubmittedWorkDone()
      if (!document.hidden && this.pending && performance.now() - at > 450) this.busyFrames++
      else this.busyFrames = 0
      if (this.busyFrames >= 6) throw new Error('GPU frame time is too high')
    } finally {
      this.waiting = false
      if (this.pending || this.display?.pending) { this.pending = false; this.invalidate() }
    }
  }

  async picture() {
    this.display?.finish()
    this.pipeline.render()
    return new Promise<Blob | null>(resolve => this.canvas.toBlob(resolve))
  }

  dispose() {
    if (this.disposed) return
    this.disposed = true
    cancelAnimationFrame(this.frame)
    clearTimeout(this.replan)
    this.display?.dispose()
    if (sceneStage.value === this) {
      sceneStage.value = null
      sceneInfo.value = null
    }
    this.resize.disconnect()
    this.controls.dispose()
    this.device.removeEventListener('uncapturederror', this.deviceError)
    this.canvas.remove()
    if (activeView.value?.model === this.model) activeView.value = null
    if (this.model) freeModel(this.model)
    this.sky.dispose()
    this.sun.shadow.dispose()
    this.pipeline.dispose()
    this.postCleanup()
    this.renderer.dispose()
    this.device.destroy()
  }
}
