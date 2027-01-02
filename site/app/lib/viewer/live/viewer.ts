import * as T from 'three/webgpu'
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js'
import { activeView, sceneInfo, sceneStage } from '../active'
import { Display, type DisplayOptions } from '../display'
import { thickness } from '../cutout'
import { type Model, boxOf, freeModel, makeLoader, readModel } from '../model'
import { type First, picked, sides, standing } from '../framing'
import { operable } from '../operate'
import { Player } from '../player'
import { reuse } from '../reuse'
import { type Weather, weatherIn } from './air/read'
import { Falls } from './fall'
import { Ground } from './land'
import { Footing } from './footing'
import { lampsIn } from './glow'
import { lawn } from './lawn'
import { Live, type Quality } from './live'
import { Pilot } from './pilot'
import type { Setting, Triple } from './setting'

export class LiveStage {
  readonly live: Live
  private controls: OrbitControls
  private model?: Model
  private display?: Display
  private player?: Player
  private pilot?: Pilot
  private settings: DisplayOptions = { scope: 'All', anchor: '', radius: 1, detail: 'Full' }
  private selected = ''
  private view = ''
  private replan?: ReturnType<typeof setTimeout>
  private epoch = 0
  private air?: string
  private falls?: Falls
  first?: First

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
      if (this.pilot) return false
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
    const setting = this.describe(this.model?.box, weatherIn(this.model?.root))
    this.live.set(setting.lamps.length || !this.model ? setting : { ...setting, lamps: lampsIn(this.model.root) })
    this.range()
  }

  private sow() {
    const { live, model } = this, { turf, floor, sea } = live.setting
    for (const o of model?.parts.get('sea') ?? []) o.visible = !sea
    if (model) live.ocean?.settle(model.box)
    this.falls?.dispose()
    this.falls = model && live.heaven ? new Falls(live, model.root) : undefined
    const ground = model && live.heaven && !live.looks.style?.material ? Ground.of(model.root) : null
    if (ground && model) {
      const taken: T.Box3[] = []
      model.root.traverse(o => { if (o instanceof T.Mesh && !(o instanceof T.InstancedMesh) && !['terrain', 'sea'].includes((o.material as T.Material).name)) taken.push(new T.Box3().setFromObject(o).expandByScalar(0.05)) })
      live.meadow(ground.turf(0.36, sea?.level ?? -1e4, taken.filter(b => b.max.x - b.min.x < 60)))
      live.shore(sea ? ground.coast(sea.level) : null)
      return
    }
    live.shore(null)
    live.meadow(turf && floor && model ? lawn(turf, floor.at[1], model.root) : null)
  }

  private range() {
    const { closest, farthest } = this.live.setting.camera
    this.controls.minDistance = closest
    this.controls.maxDistance = farthest
  }

  look(name: string) {
    this.view = name
    const { live } = this, { camera } = live, { views, lens } = live.setting
    const box = live.cloud?.box ?? this.model?.box, { eye, look, from, lens: own = 35 } = name === 'home' && !live.cloud && this.first || {}
    const view = eye && look ? { eye, look, lens: own } : from ? undefined : views[name]
    if (view && !live.cloud) {
      camera.position.set(...view.eye)
      this.controls.target.set(...view.look)
      this.live.look(view.lens)
    } else {
      this.live.look(lens)
      if (box) this.aim(box, from ? new T.Vector3(...from).normalize() : sides[name] ?? sides.home!)
    }
    this.controls.update()
    this.live.cut = true
    this.live.touch()
  }

  async open(data: ArrayBuffer | null) {
    const { live } = this, { readSplats } = await import('./splats')
    if (live.disposed) return
    const next = data ? readSplats(data) : undefined
    live.cloud?.dispose()
    live.cloud = next
    this.range()
    if (next) this.controls.maxDistance = Infinity
    this.look(this.view)
    return next?.count
  }

  private aim(box: T.Box3, dir: T.Vector3) {
    if (box.isEmpty()) return
    const { mid, to } = standing(this.live.camera, box, dir, 1.06, this.controls.minDistance)
    this.controls.target.copy(mid)
    this.live.camera.position.copy(to)
  }

  configure(change: Partial<DisplayOptions>) {
    Object.assign(this.settings, change)
    if (change.scope === 'Nearby' && !change.anchor) this.settings.point = this.controls.target.clone()
    this.display?.plan(this.live.camera, this.selected)
    this.live.shade()
    this.live.touch()
  }

  get walking() {
    return !!this.pilot
  }

  walk(on: boolean) {
    const { live, model, controls } = this, { camera } = live
    this.pilot?.dispose()
    this.pilot = undefined
    controls.enabled = !on
    if (!on || !model) return this.look(this.view)
    const footing = new Footing(model.root, model.operator?.parts ?? []), pilot = this.pilot = new Pilot(live), to = controls.target.clone().sub(camera.position).setY(0).normalize()
    const box = live.setting.rooms, start = box ? new T.Vector3((box.low[0] + box.high[0]) / 2, 0, box.high[2] + 3) : camera.position.clone()
    if (box) to.set(0, 0, -1)
    const floor = footing.ground(start.x, start.z, (box?.low[1] ?? model.box.min.y) + 3)
    start.y = (floor > -1e6 ? floor : start.y - 1.7) + 1.7
    Object.assign(pilot, { land: footing, walking: true })
    live.look(20)
    pilot.face(start.toArray() as Triple, start.clone().addScaledVector(to, 5).toArray() as Triple)
    live.canvas.focus()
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
    this.aim(boxOf(parts), this.live.camera.position.clone().sub(this.controls.target).normalize())
    this.controls.update()
    this.live.touch()
  }

  pick(x: number, y: number) {
    return this.controls.enabled || this.pilot ? picked(this.model, this.display, this.live.camera, this.live.canvas, x, y) : ''
  }

  async load(data: ArrayBuffer, view: string, fresh: boolean) {
    const { live } = this, ticket = ++this.epoch
    const model = await readModel(makeLoader(live.renderer), data, true)
    if (live.disposed || ticket !== this.epoch) return freeModel(model)
    const old = this.model
    model.root.traverse(o => {
      if (!(o instanceof T.Mesh)) return
      for (const m of [o.material].flat()) if (m.map) {
        m.map.anisotropy = live.grade.anisotropy
        if (m.alphaTest) m.opacityNode = thickness(m.map)
      }
    })
    this.display?.dispose()
    const phase = fresh || !this.player?.secs ? 0 : this.player.time / this.player.secs
    this.player?.stop()
    this.player = undefined
    if (old && activeView.value?.model === old) activeView.value = null
    live.blocks.remove('model')
    const kept = old ? reuse(old, model) : new Set<T.Object3D>()
    this.model = model
    const air = JSON.stringify(model.root.userData.livwerk?.air)
    if (!old || fresh || air !== this.air) {
      this.air = air
      if (fresh) this.settings = { scope: 'All', anchor: '', radius: 1, detail: 'Full' }
      this.refresh()
    }
    await live.blocks.add('model', model.root, { box: model.box })
    this.sow()
    if (this.pilot) this.walk(true)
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
    this.pilot?.dispose()
    this.epoch++
    this.display?.dispose()
    this.controls.dispose()
    if (sceneStage.value === this) {
      sceneStage.value = null
      sceneInfo.value = null
    }
    if (activeView.value?.model === this.model) activeView.value = null
    this.live.cloud?.dispose()
    this.live.dispose()
    if (this.model) freeModel(this.model)
  }
}
