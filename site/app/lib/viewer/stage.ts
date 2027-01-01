import * as THREE from 'three'
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js'
import { Dimensions } from './dims'
import { ContactShadow, fitGrid, makeGrid } from './floor'
import { type Model, boxOf, freeModel, ghost, makeLoader, readModel } from './model'
import { Display, type DisplayInfo, type DisplayOptions } from './display'
import { reuse } from './reuse'
import { studioLight } from './studio'

export type View = 'home' | 'front' | 'side' | 'top'

export interface StageOptions {
  format: (m: number) => string
  known: (name: string) => boolean
  onPick?: (id: string, twice: boolean) => void
  embed?: boolean
  onDisplay?: (info: DisplayInfo) => void
}

const HOME = new THREE.Vector3(0.62, 0.42, 1).normalize()
const DIRS: Record<View, THREE.Vector3> = {
  home: HOME,
  front: new THREE.Vector3(0, 0, 1),
  side: new THREE.Vector3(1, 0, 0),
  top: new THREE.Vector3(0, 1, 0.0001).normalize(),
}

export class Stage {
  private renderer: THREE.WebGLRenderer
  private scene = new THREE.Scene()
  private camera = new THREE.PerspectiveCamera(28, 1, 0.01, 100)
  private controls: OrbitControls
  private loader
  private sun = new THREE.DirectionalLight(0xfff4e6, 1.5)
  private shade = new THREE.Mesh(new THREE.PlaneGeometry(1, 1).rotateX(-Math.PI / 2), new THREE.ShadowMaterial({ opacity: 0.12 }))
  private contact = new ContactShadow()
  private grid = makeGrid()
  private dims: Dimensions
  private env?: THREE.WebGLRenderTarget
  private backdrop?: THREE.CanvasTexture
  private model: Model | null = null
  private display?: Display
  private settings: DisplayOptions = { scope: 'All', anchor: '', radius: 1, detail: 'Auto' }
  private glow: THREE.Group | null = null
  private glowMat = new THREE.MeshBasicMaterial({ transparent: true, opacity: 0.5, depthWrite: false, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -2, toneMapped: false })
  private mixer: THREE.AnimationMixer | null = null
  private phase = 0
  private timer = new THREE.Timer()
  private watcher: ResizeObserver
  private frame = 0
  private wanted = true
  private glide: { from: THREE.Vector3; to: THREE.Vector3; a: THREE.Vector3; b: THREE.Vector3; t: number } | null = null
  private dark = false
  private wire = false
  private down = { x: 0, y: 0 }
  private queue = 0
  private width = 1
  private height = 1
  selected = ''
  playing = true

  constructor(private host: HTMLElement, private options: StageOptions) {
    this.renderer = new THREE.WebGLRenderer({ antialias: true, powerPreference: 'high-performance' })
    this.renderer.setPixelRatio(Math.min(devicePixelRatio, 2))
    this.renderer.toneMapping = THREE.NeutralToneMapping
    this.renderer.shadowMap.enabled = true
    this.renderer.shadowMap.type = THREE.PCFShadowMap
    host.prepend(this.renderer.domElement)
    this.loader = makeLoader(this.renderer)
    this.controls = new OrbitControls(this.camera, this.renderer.domElement)
    Object.assign(this.controls, { enableDamping: true, dampingFactor: 0.12, zoomToCursor: true, enableZoom: !options.embed, enablePan: !options.embed, autoRotateSpeed: 1.1 })
    if (options.embed) this.renderer.domElement.style.touchAction = 'pan-y'
    this.controls.addEventListener('change', () => { this.display?.motion(); this.touch() })
    this.controls.addEventListener('start', () => (this.glide = null))
    this.dims = new Dimensions(host, options.format)
    this.sun.castShadow = true
    this.sun.shadow.mapSize.set(2048, 2048)
    this.sun.shadow.radius = 4
    this.shade.receiveShadow = true
    this.scene.add(this.sun, this.sun.target, this.shade, this.contact.group, this.grid, this.dims.lines)
    this.watcher = new ResizeObserver(() => this.resize())
    this.watcher.observe(host)
    const el = this.renderer.domElement
    el.addEventListener('pointerdown', (e) => (this.down = { x: e.clientX, y: e.clientY }))
    el.addEventListener('click', (e) => {
      if (Math.hypot(e.clientX - this.down.x, e.clientY - this.down.y) >= 5) return
      const id = this.pick(e)
      if (options.embed) this.operate(id)
      this.options.onPick?.(id, false)
    })
    el.addEventListener('dblclick', (e) => this.options.onPick?.(this.pick(e), true))
    this.resize()
    this.tick()
  }

  touch() {
    this.wanted = true
  }

  setDark(dark: boolean) {
    this.dark = dark
    const css = getComputedStyle(this.host)
    const color = (name: string) => css.getPropertyValue(name).trim() || '#888'
    this.env?.dispose()
    this.env = studioLight(this.renderer, dark)
    this.scene.environment = this.env.texture
    this.scene.environmentIntensity = dark ? 0.88 : 0.84
    this.backdrop?.dispose()
    const pic = Object.assign(document.createElement('canvas'), { width: 4, height: 256 })
    const ctx = pic.getContext('2d')!
    const fall = ctx.createLinearGradient(0, 0, 0, 256)
    fall.addColorStop(0, color('--stage-top'))
    fall.addColorStop(1, color('--stage-low'))
    ctx.fillStyle = fall
    ctx.fillRect(0, 0, 4, 256)
    this.backdrop = new THREE.CanvasTexture(pic)
    this.backdrop.colorSpace = THREE.SRGBColorSpace
    this.scene.background = this.backdrop
    this.glowMat.color.set(color('--mark'))
    this.grid.material.uniforms.ink!.value.set(color('--ui-text-highlighted'))
    this.dims.ink(color('--ui-text-highlighted'))
    if (this.model) this.ground()
    this.touch()
  }

  set(flags: { grid?: boolean; dims?: boolean; spin?: boolean; wire?: boolean }) {
    if (flags.grid !== undefined) this.grid.visible = flags.grid
    if (flags.dims !== undefined) this.dims.visible = flags.dims
    if (flags.spin !== undefined) this.controls.autoRotate = flags.spin
    if (flags.wire !== undefined) {
      this.wire = flags.wire
      this.paintWire()
    }
    this.touch()
  }

  async load(data: ArrayBuffer, fresh: boolean) {
    const mine = ++this.queue
    const next = await readModel(this.loader, data, !!this.options.onDisplay)
    if (mine !== this.queue) return freeModel(next)
    const old = this.model
    const clip = old?.clips[0]
    if (fresh || !old) this.phase = 0
    else if (clip?.duration && this.mixer) this.phase = this.mixer.clipAction(clip).time / clip.duration
    this.mixer?.stopAllAction()
    this.mixer = null
    this.display?.dispose()
    this.display = undefined
    const hot = !fresh && !!this.options.onDisplay
    const kept = old && hot ? reuse(old, next) : new Set<THREE.Object3D>()
    if (old) {
      this.scene.remove(old.root)
      if (!hot) freeModel(old)
    }
    if (fresh) this.settings = { scope: 'All', anchor: '', radius: 1, detail: 'Auto' }
    this.model = next
    this.scene.add(next.root)
    if (next.clips.length) {
      this.mixer = new THREE.AnimationMixer(next.root)
      this.mixer.clipAction(next.clips[0]!).play()
      this.mixer.setTime(this.phase * next.clips[0]!.duration)
      next.root.updateMatrixWorld(true)
    }
    this.paintWire()
    if (fresh || !old) {
      this.glide = null
      this.controls.minDistance = 0
      this.controls.maxDistance = Infinity
      this.look('home', !old || !!this.options.onDisplay)
    }
    if (this.options.onDisplay) {
      this.display = new Display(next, this.settings, this.options.onDisplay, kept)
      this.scene.add(this.display.context)
      this.camera.near = 1e-4
      this.camera.far = this.camera.position.distanceTo(this.controls.target) + next.box.getSize(new THREE.Vector3()).length() * 12 + 1
      this.camera.updateProjectionMatrix()
    }
    this.highlight(next.parts.has(this.selected) ? this.selected : '', true)
    return next
  }

  view() {
    return this.model && { scene: this.scene, camera: this.camera, controls: this.controls, canvas: this.renderer.domElement, model: this.model, touch: () => this.touch() }
  }

  configure(change: Partial<DisplayOptions>) {
    if (!this.display) return
    Object.assign(this.settings, change)
    if (change.scope === 'Nearby' && !change.anchor) this.settings.point = this.controls.target.clone()
    this.highlight(this.selected, true)
  }

  clear() {
    this.queue++
    this.glide = null
    this.display?.dispose()
    this.display = undefined
    if (this.model) {
      this.scene.remove(this.model.root)
      freeModel(this.model)
    }
    this.model = null
    this.mixer = null
    this.contact.group.visible = false
    this.highlight('')
  }

  get animated() {
    return !!this.mixer
  }

  get names() {
    return [...(this.model?.parts.keys() ?? [])]
  }

  sizeOf(id: string) {
    const list = this.model?.parts.get(id)
    return list ? (boxOf(list).getSize(new THREE.Vector3()).toArray() as [number, number, number]) : null
  }

  operable(id: string) {
    const operator = this.model?.operator, control = operator?.control(this.model?.parts.get(id)?.[0] ?? null)
    return control ? { name: control.name, opens: control.do.some(d => 'open' in d), open: operator!.isOpen(control) } : null
  }

  operate(id: string) {
    const operator = this.model?.operator, control = operator?.control(this.model?.parts.get(id)?.[0] ?? null)
    if (control) operator!.press(control)
    this.touch()
  }

  highlight(id: string, reset = false) {
    this.selected = id
    if (!reset && id && this.model?.parts.has(id) && (this.settings.scope === 'Solo' || this.settings.scope === 'Context')) this.settings.anchor = id
    if (this.display && (reset || this.display.limited || this.display.pending)) this.display.plan(this.camera, id)
    this.mark(id)
    if (reset) this.ground()
  }

  private mark(id: string) {
    if (this.glow) {
      this.scene.remove(this.glow)
      this.glow.traverse(o => { if (o instanceof THREE.InstancedMesh) o.dispose() })
    }
    this.glow = null
    const list = id ? this.model?.parts.get(id) : undefined
    if (list) {
      this.glow = new THREE.Group()
      for (const o of list) this.glow.add(ghost(o, this.glowMat))
      this.scene.add(this.glow)
    }
    this.dims.set(list ? boxOf(list) : (this.model?.box ?? null))
    this.touch()
  }

  look(view: View, now = false) {
    if (!this.model) return
    this.aim(this.model.box, DIRS[view], now)
  }

  orient(direction: [number, number, number]) {
    if (this.model) this.aim(this.model.box, new THREE.Vector3(...direction), true)
  }

  focus(id: string) {
    const list = this.model?.parts.get(id)
    const area = this.settings.anchor === id ? this.display?.area : undefined
    const box = area ?? (list ? boxOf(list) : this.model?.box)
    if (box) this.aim(box, this.camera.position.clone().sub(this.controls.target).normalize(), false)
  }

  async picture() {
    if (this.display?.pending) { this.display.finish(); this.mark(this.selected); this.ground() }
    this.draw()
    return new Promise<Blob | null>((done) => this.renderer.domElement.toBlob(done, 'image/png'))
  }

  dispose() {
    cancelAnimationFrame(this.frame)
    this.clear()
    this.watcher.disconnect()
    this.controls.dispose()
    this.grid.geometry.dispose()
    this.grid.material.dispose()
    this.shade.geometry.dispose()
    this.shade.material.dispose()
    this.sun.shadow.dispose()
    this.glowMat.dispose()
    this.contact.dispose()
    this.dims.dispose()
    this.env?.dispose()
    this.backdrop?.dispose()
    this.renderer.dispose()
    this.renderer.domElement.remove()
  }

  private aim(box: THREE.Box3, dir: THREE.Vector3, now: boolean) {
    if (box.isEmpty()) return
    const pad = this.options.embed ? 1.2 : 1.3
    const mid = box.getCenter(new THREE.Vector3())
    const size = box.getSize(new THREE.Vector3())
    const right = new THREE.Vector3().crossVectors(new THREE.Vector3(0, 1, 0), dir).normalize()
    const up = new THREE.Vector3().crossVectors(dir, right)
    const half = (a: THREE.Vector3) => (Math.abs(a.x) * size.x + Math.abs(a.y) * size.y + Math.abs(a.z) * size.z) / 2
    const t = Math.tan(THREE.MathUtils.degToRad(this.camera.fov / 2))
    const away = Math.max(half(up) / t, half(right) / (t * this.camera.aspect)) * pad + half(dir)
    const to = mid.clone().addScaledVector(dir, Math.max(away, 1e-3))
    if (now) {
      this.camera.position.copy(to)
      this.controls.target.copy(mid)
      this.controls.update()
    } else this.glide = { from: this.camera.position.clone(), to, a: this.controls.target.clone(), b: mid, t: 0 }
    this.touch()
  }

  private ground() {
    const box = this.model!.box
    if (box.isEmpty()) { this.contact.group.visible = false; return }
    const most = Math.max(...box.getSize(new THREE.Vector3()).toArray(), 1e-3)
    const mid = box.getCenter(new THREE.Vector3())
    fitGrid(this.grid, box)
    this.shade.scale.setScalar(most * 8)
    this.shade.position.set(mid.x, box.min.y, mid.z)
    this.shade.material.opacity = this.dark ? 0.24 : 0.1
    this.sun.position.set(mid.x - most * 1.6, mid.y + most * 2.6, mid.z + most * 1.5)
    this.sun.target.position.copy(mid)
    const cam = this.sun.shadow.camera
    Object.assign(cam, { left: -most * 1.1, right: most * 1.1, top: most * 1.1, bottom: -most * 1.1, near: most * 0.2, far: most * 7 })
    cam.updateProjectionMatrix()
    this.sun.shadow.normalBias = most * 0.002
    this.sun.shadow.bias = -0.0002
    this.controls.minDistance = most * (this.options.embed ? 0.05 : 1e-6)
    this.controls.maxDistance = Math.max(most * 25, this.camera.position.distanceTo(this.controls.target))
    this.sun.castShadow = !this.display?.heavy
    this.contact.group.visible = !this.display?.limited && !this.display?.pending
    if (!this.contact.group.visible) return
    const extras = [this.grid, this.shade, this.dims.lines, this.glow]
    const were = extras.map((o) => o?.visible)
    extras.forEach((o) => o && (o.visible = false))
    this.contact.render(this.renderer, this.scene, box, this.dark)
    extras.forEach((o, i) => o && (o.visible = were[i]!))
  }

  private paintWire() {
    this.model?.root.traverse((o) => {
      if (o instanceof THREE.Mesh) for (const m of [o.material].flat()) m.wireframe = this.wire
    })
  }

  private pick(e: MouseEvent) {
    if (!this.model) return ''
    const r = this.renderer.domElement.getBoundingClientRect()
    const ray = new THREE.Raycaster()
    ray.setFromCamera(new THREE.Vector2(((e.clientX - r.left) / r.width) * 2 - 1, 1 - ((e.clientY - r.top) / r.height) * 2), this.camera)
    const hit = ray.intersectObject(this.model.root, true)[0]
    let first = ''
    for (let o: THREE.Object3D | null | undefined = hit?.object ?? this.display?.pick(ray.ray); o; o = o.parent) {
      const name = this.model.names.get(o)
      if (!name) continue
      first ||= name
      if (this.options.known(name)) return name
    }
    return first
  }

  private resize() {
    this.width = Math.max(this.host.clientWidth, 1)
    this.height = Math.max(this.host.clientHeight, 1)
    this.renderer.setSize(this.width, this.height)
    this.display?.motion()
    this.camera.aspect = this.width / this.height
    this.camera.updateProjectionMatrix()
    this.draw()
  }

  private draw() {
    const far = this.camera.position.distanceTo(this.controls.target)
    const most = this.model && !this.model.box.isEmpty() ? this.model.box.getSize(new THREE.Vector3()).length() : 1
    this.camera.near = Math.max(far - most * 4, far / 100, 1e-4)
    this.camera.far = far + most * 12
    this.camera.updateProjectionMatrix()
    this.dims.update(this.camera, this.width, this.height)
    this.renderer.render(this.scene, this.camera)
    this.wanted = false
  }

  private tick = () => {
    this.frame = requestAnimationFrame(this.tick)
    this.timer.update()
    const dt = Math.min(this.timer.getDelta(), 0.1)
    if (this.glide) {
      const g = this.glide
      g.t = Math.min(1, g.t + dt / 0.35)
      const k = 1 - (1 - g.t) ** 3
      const target = g.a.clone().lerp(g.b, k)
      const [u, v] = [g.from.clone().sub(g.a), g.to.clone().sub(g.b)]
      const long = THREE.MathUtils.lerp(u.length(), v.length(), k)
      const turn = new THREE.Quaternion().setFromUnitVectors(u.normalize(), v.normalize())
      this.camera.position.copy(target).add(u.applyQuaternion(new THREE.Quaternion().slerp(turn, k)).multiplyScalar(long))
      this.controls.target.copy(target)
      if (g.t === 1) this.glide = null
      this.wanted = true
    }
    this.controls.update(dt)
    if (this.model?.operator?.step(dt)) this.wanted = true
    if (this.mixer && this.playing) {
      this.mixer.update(dt)
      this.wanted = true
    }
    const pending = this.display?.pending
    if (this.display?.step(this.camera)) {
      this.wanted = true
      if (pending && !this.display.pending && this.selected) this.mark(this.selected)
      if (!this.display.pending && !this.display.limited) this.ground()
    }
    if (this.wanted) this.draw()
  }
}
