import * as T from 'three/webgpu'
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js'
import { activeView, sceneInfo, sceneStage } from '../active'
import { Display, type DisplayOptions } from '../display'
import { type Model, boxOf, freeModel, makeLoader, readModel } from '../model'
import { operable } from '../operate'
import { Player } from '../player'
import { reuse } from '../reuse'
import { type Weather, weatherIn } from './air/read'
import { lawn } from './lawn'
import { Live, type Quality } from './live'
import type { Setting } from './setting'

const SIDES: Record<string, T.Vector3> = {
  home: new T.Vector3(0.62, 0.42, 1).normalize(),
  front: new T.Vector3(0, 0, 1),
  side: new T.Vector3(1, 0, 0),
  top: new T.Vector3(0, 1, 0.0001).normalize(),
}

export class LiveStage {
  readonly live: Live
  private controls: OrbitControls
  private model?: Model
  private display?: Display
  private player?: Player
  private settings: DisplayOptions = { scope: 'All', anchor: '', radius: 1, detail: 'Full' }
  private selected = ''
  private view = ''
  private replan?: ReturnType<typeof setTimeout>
  private epoch = 0

  constructor(host: HTMLElement, device: GPUDevice, private describe: (box?: T.Box3, weather?: Weather | null) => Setting, failed: (cause: unknown) => void) {
    this.live = new Live(host, device, describe(), failed)
    Object.assign(this.live.canvas, { live: this.live })
    this.controls = new OrbitControls(this.live.camera, this.live.canvas)
    Object.assign(this.controls, { screenSpacePanning: true, enableDamping: true, dampingFactor: 0.14 })
    this.controls.addEventListener('change', () => {
      this.live.touch()
      if (!this.display || this.settings.detail === 'Full') return
      clearTimeout(this.replan)
      this.replan = setTimeout(() => this.configure({}), 130)
    })
    this.live.onSetting = () => this.sow()
    this.live.alive = !matchMedia('(prefers-reduced-motion: reduce)').matches
    this.live.every(dt => {
      this.live.focus = this.live.camera.position.distanceTo(this.controls.target)
      return this.controls.update(dt)
    }, -10)
    this.live.every(() => {
      const busy = !!this.display?.step(this.live.camera)
      if (busy) this.live.shade()
      return busy || !!this.display?.pending
    }, 90)
    this.live.every(dt => {
      if (!this.player || !this.live.playing) return false
      this.player.step(dt)
      this.live.shade()
      return true
    }, 10)
    this.live.every(dt => {
      const busy = !!this.model?.operator?.step(dt)
      if (busy) this.live.shade()
      return busy
    }, 12)
  }

  init() {
    return this.live.init()
  }

  get animated() {
    return !!this.player
  }

  at(hour: number) {
    this.live.hour = hour
    this.live.touch()
  }

  get moment() {
    return { time: this.player?.time ?? 0, secs: this.player?.secs ?? 0 }
  }

  seek(time: number) {
    this.player?.seek(time)
    this.live.shade()
    this.live.touch()
  }

  set playing(on: boolean) {
    this.live.playing = on
    this.live.touch()
  }

  set quality(quality: Quality) {
    this.live.setQuality(quality)
  }

  refresh() {
    this.live.set(this.describe(this.model?.box, weatherIn(this.model?.root)))
    this.range()
  }

  private sow() {
    for (const o of this.model?.parts.get('sea') ?? []) o.visible = !this.live.setting.sea
    if (this.model) this.live.ocean?.settle(this.model.box)
    const { turf, floor } = this.live.setting
    this.live.meadow(turf && floor && this.model ? lawn(turf, floor.at[1], this.model.root) : null)
  }

  private range() {
    const { closest, farthest } = this.live.setting.camera
    this.controls.minDistance = closest
    this.controls.maxDistance = farthest
  }

  look(name: string) {
    this.view = name
    const { camera } = this.live, { views, lens } = this.live.setting
    const view = views[name]
    if (view) {
      camera.position.set(...view.eye)
      this.controls.target.set(...view.look)
      this.live.look(view.lens)
    } else {
      this.live.look(lens)
      if (this.model) this.aim(this.model.box, SIDES[name] ?? SIDES.home!, 1.3)
    }
    this.controls.update()
    this.live.cut = true
    this.live.touch()
  }

  private aim(box: T.Box3, dir: T.Vector3, pad: number) {
    if (box.isEmpty()) return
    const { camera } = this.live, mid = box.getCenter(new T.Vector3()), size = box.getSize(new T.Vector3())
    const right = new T.Vector3(0, 1, 0).cross(dir).normalize(), up = dir.clone().cross(right)
    const half = (a: T.Vector3) => (Math.abs(a.x) * size.x + Math.abs(a.y) * size.y + Math.abs(a.z) * size.z) / 2
    const t = Math.tan(T.MathUtils.degToRad(camera.fov / 2))
    const away = Math.max(half(up) / t, half(right) / (t * camera.aspect)) * pad + half(dir)
    this.controls.target.copy(mid)
    camera.position.copy(mid).addScaledVector(dir, Math.max(away, this.controls.minDistance))
  }

  configure(change: Partial<DisplayOptions>) {
    Object.assign(this.settings, change)
    if (change.scope === 'Nearby' && !change.anchor) this.settings.point = this.controls.target.clone()
    this.display?.plan(this.live.camera, this.selected)
    this.live.shade()
    this.live.touch()
  }

  select(id: string) {
    this.selected = id
    if (!id || !this.model?.parts.has(id)) return
    if (this.settings.scope === 'Solo' || this.settings.scope === 'Context') this.configure({ anchor: id })
    else if (this.settings.detail !== 'Full') this.configure({})
  }

  operable(id: string) {
    return operable(this.model, id)
  }

  operate(id: string) {
    this.operable(id)?.press()
    this.live.touch()
  }

  focus(id: string) {
    const parts = this.model?.parts.get(id)
    if (!parts?.length) return this.look(this.view)
    this.aim(boxOf(parts), this.live.camera.position.clone().sub(this.controls.target).normalize(), 1.3)
    this.controls.update()
    this.live.touch()
  }

  pick(x: number, y: number) {
    const { canvas, camera } = this.live
    if (!this.model || !this.controls.enabled) return ''
    const rect = canvas.getBoundingClientRect()
    if (!rect.width || !rect.height) return ''
    const ray = new T.Raycaster()
    ray.layers.enable(1)
    ray.setFromCamera(new T.Vector2(2 * (x - rect.left) / rect.width - 1, 1 - 2 * (y - rect.top) / rect.height), camera)
    const hit = ray.intersectObject(this.model.root)[0]
    for (let node: T.Object3D | undefined = hit?.object ?? this.display?.pick(ray.ray); node; node = node.parent ?? undefined) {
      const name = this.model.names.get(node)
      if (name) return name
    }
    return ''
  }

  async load(data: ArrayBuffer, view: string, fresh: boolean) {
    const { live } = this, ticket = ++this.epoch
    const model = await readModel(makeLoader(live.renderer), data, true)
    if (live.disposed || ticket !== this.epoch) return freeModel(model)
    const old = this.model
    model.root.traverse(o => {
      if (!(o instanceof T.Mesh)) return
      for (const m of [o.material].flat()) if (m.map) m.map.anisotropy = live.grade.anisotropy
    })
    this.display?.dispose()
    const phase = fresh || !this.player?.secs ? 0 : this.player.time / this.player.secs
    this.player?.stop()
    this.player = undefined
    if (old && activeView.value?.model === old) activeView.value = null
    live.blocks.remove('model')
    const kept = old ? reuse(old, model) : new Set<T.Object3D>()
    this.model = model
    if (!old || fresh) {
      if (fresh) this.settings = { scope: 'All', anchor: '', radius: 1, detail: 'Full' }
      this.refresh()
    }
    await live.blocks.add('model', model.root, { box: model.box })
    this.sow()
    if (model.clips[0]) this.player = new Player(model, phase)
    if (!old || fresh || view !== this.view) this.look(view)
    activeView.value = { model, camera: live.camera, canvas: live.canvas, scene: live.scene, controls: this.controls, touch: () => live.touch() }
    sceneStage.value = this
    this.display = new Display(model, this.settings, info => { sceneInfo.value = info }, kept)
    live.scene.add(this.display.context)
    this.display.plan(live.camera, this.selected)
    live.shade()
    live.touch()
    await live.settled()
  }

  picture() {
    this.display?.finish()
    return this.live.picture()
  }

  dispose() {
    if (this.live.disposed) return
    clearTimeout(this.replan)
    this.epoch++
    this.display?.dispose()
    this.controls.dispose()
    if (sceneStage.value === this) {
      sceneStage.value = null
      sceneInfo.value = null
    }
    if (activeView.value?.model === this.model) activeView.value = null
    this.live.dispose()
    if (this.model) freeModel(this.model)
  }
}
