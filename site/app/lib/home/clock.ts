import * as THREE from 'three'
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js'
import { MeshoptDecoder } from 'three/examples/jsm/libs/meshopt_decoder.module.js'
import { type Model, boxOf } from '~/lib/viewer/model'
import type { Interact } from '~/lib/viewer/operate'
import type { Stage } from '~/lib/viewer/stage'
import { cut } from './cut'
import { Director, type Shot, glide, mix, shot } from './director'
import { type Arbor, Gearing } from './gearing'
import { moduleOf, modules } from './modules'
import { HOME } from './teeth'

export const SUNS = [8, 12, 16, 20, 24, 28, 32]

export interface Story {
  scroll: number
  out: string[]
  teeth: number
  wide: boolean
  over: string
  rays: number
  halo: boolean
  still: boolean
}

interface Lamp { group: string; material: THREE.MeshStandardMaterial; color: THREE.Color; coat: number; level: number; glow: number }
interface Disk { arbor: Arbor; radius: number; x: number; y: number; r: number; far: number }

const whole = shot([0, 0.205, 0], 0.43, 0.43, -0.34, 0.12)
const gears = shot([0.022, 0.176, -0.008], 0.165, 0.118, -0.16, 0.1, 0.4)
const apart = shot([0, 0.212, 0.22], 0.7, 0.5, -1.06, 0.2, 0.6)
const pivot = new THREE.Vector3(0, 0.224, 0.01), sunAt = new THREE.Vector3(0, 0.062, 0.0024)
const front = new THREE.Vector3(0, 0, 1)
const replaced = ['wheel', 'edging', 'jewel', 'arbor']

export class Clock {
  readonly gearing: Gearing
  readonly disks: Disk[]
  private director: Director
  private lamps: Lamp[] = []
  private layers: { node: THREE.Object3D; home: number; module: string }[] = []
  private fresh: { arbor: Arbor; group: THREE.Group; old: THREE.Object3D[]; spin: number }[] = []
  private shown = HOME
  private suns?: THREE.Group
  private sunGroup = new THREE.Group()
  private halo?: THREE.Object3D
  private rays = 16
  private ticked = 0
  private pop = 1
  private ring = 0
  private spread = 0
  private wide = 0
  private scroll = -1
  private tags = new Map<string, HTMLElement>()
  hover?: Arbor

  constructor(private view: NonNullable<ReturnType<Stage['view']>>, private model: Model, data: Interact) {
    this.gearing = new Gearing(data, model.operator!)
    this.director = new Director(view)
    const copies = new Map<string, THREE.MeshStandardMaterial>()
    for (const [name, list] of model.parts) {
      const arbor = this.gearing.ownerOf(name), module = moduleOf(name)
      if (!module || name.endsWith('.axis')) continue
      const group = arbor?.pose ? arbor.id : module
      for (const node of list) {
        if (!arbor) this.layers.push({ node, home: node.position.z, module })
        node.traverse((m) => {
          if (!(m instanceof THREE.Mesh) || !(m.material instanceof THREE.MeshStandardMaterial)) return
          const key = group + m.material.uuid
          let copy = copies.get(key)
          if (!copy) {
            copies.set(key, copy = m.material.clone())
            this.lamps.push({ group, material: copy, color: copy.color.clone(), coat: copy instanceof THREE.MeshPhysicalMaterial ? copy.clearcoat : 0, level: 1, glow: 0 })
          }
          m.material = copy
        })
      }
    }
    this.disks = this.gearing.loose.map(arbor => ({ arbor, radius: boxOf([...model.parts].filter(([name]) => this.gearing.ownerOf(name) === arbor && name.endsWith('.wheel')).flatMap(([, list]) => list)).getSize(new THREE.Vector3()).x / 2, x: 0, y: 0, r: 0, far: 0 }))
    this.sunGroup.matrixAutoUpdate = false
    model.root.add(this.sunGroup)
  }

  tag(id: string, el: HTMLElement) {
    this.tags.set(id, el)
  }

  under(x: number, y: number) {
    return this.disks.filter(d => Math.hypot(x - d.x, y - d.y) < Math.max(d.r, 22)).sort((a, b) => a.far - b.far)[0]?.arbor
  }

  async prepare() {
    if (this.suns) return
    this.suns = new THREE.Group()
    const { scene } = await new GLTFLoader().setMeshoptDecoder(MeshoptDecoder).loadAsync('/hero/orrery-suns.glb')
    const paint = (from: string) => (this.model.parts.get('Movement.Hour.' + from)![0]!.getObjectByProperty('isMesh', true) as THREE.Mesh).material
    scene.updateMatrixWorld(true)
    for (const node of [...scene.children]) {
      const name = node.name, file = node.userData.name as string | undefined ?? name
      node.traverse((m) => { if (m instanceof THREE.Mesh) Object.assign(m, { material: paint(/star/.test(name) ? 'pearl' : 'rays'), castShadow: true }) })
      const count = /sun(\d+)/.exec(file)?.[1]
      if (count) node.userData.rays = Number(count)
      else (this.halo ??= new THREE.Group()).add(node)
      if (count) this.suns.add(node)
    }
    if (this.halo) this.sunGroup.add(this.halo)
    this.sunGroup.add(this.suns)
  }

  private cutWheels() {
    const teeth = Math.round(this.gearing.teeth)
    if (teeth === this.shown && (teeth === HOME || this.fresh.length)) return
    if (!this.fresh.length) for (const id of ['middle', 'winding']) {
      const arbor = this.gearing.find(id)!, group = new THREE.Group()
      const old = replaced.map(part => this.model.parts.get(arbor.joint.name + '.' + part)![0]!)
      old.forEach((node, i) => {
        const mesh = new THREE.Mesh(undefined, (node.getObjectByProperty('isMesh', true) as THREE.Mesh).material)
        group.add(Object.assign(mesh, { name: replaced[i], castShadow: true, receiveShadow: true }))
        node.traverse((m) => { if (m instanceof THREE.Mesh) m.visible = false })
      })
      group.matrixAutoUpdate = false
      this.model.root.add(group)
      this.fresh.push({ arbor, group, old, spin: this.gearing.home.turned[id]! })
    }
    const set = cut(teeth)
    for (const { group } of this.fresh) for (const mesh of group.children as THREE.Mesh[]) mesh.geometry = set[mesh.name]!
    this.shown = teeth
  }

  private placeWheels() {
    const grown = this.gearing.teeth / this.shown
    for (const { arbor, group, spin } of this.fresh) {
      group.matrix.copy(this.gearing.turned(arbor)).multiply(new THREE.Matrix4().makeRotationAxis(front, spin)).multiply(new THREE.Matrix4().makeTranslation(0, 0, -arbor.joint.at[2])).scale(new THREE.Vector3(grown, grown, 1))
      group.updateMatrixWorld(true)
    }
  }

  private sunSpot() {
    const hour = this.gearing.find('hour')!, turn = THREE.MathUtils.degToRad(304.5 + hour.angle)
    return sunAt.clone().applyAxisAngle(front, -turn).add(pivot)
  }

  private placeSun(dt: number, story: Story) {
    this.ticked += dt
    if (this.suns?.children.length && this.rays !== story.rays && this.ticked > 0.11) {
      const now = SUNS.indexOf(this.rays)
      this.rays = SUNS[now + Math.sign(SUNS.indexOf(story.rays) - now)]!
      this.ticked = this.pop = 0
    }
    this.pop = Math.min(1, this.pop + dt / 0.3)
    this.ring = THREE.MathUtils.clamp(this.ring + (story.halo ? dt : -dt) / 0.7, 0, 1)
    const own = this.rays === 16 || !this.suns?.children.length
    for (const node of this.model.parts.get('Movement.Hour.rays')!) node.visible = own
    for (const node of this.suns?.children ?? []) node.visible = !own && node.userData.rays === this.rays
    if (!this.sunGroup.children.length) return
    const hour = this.gearing.find('hour')!, back = new THREE.Vector3(...hour.joint.at).negate()
    this.sunGroup.matrix.copy(this.gearing.turned(hour)).multiply(new THREE.Matrix4().makeTranslation(back))
    const center = sunAt.clone().applyAxisAngle(front, -THREE.MathUtils.degToRad(304.5)).add(pivot)
    const swell = (o: THREE.Object3D, k: number) => { o.scale.set(k, k, 1); o.position.copy(center).multiplyScalar(1 - k).setZ(0) }
    swell(this.suns!, 1 + Math.sin(this.pop * Math.PI) * 0.06)
    if (this.halo) {
      this.halo.visible = this.ring > 0
      swell(this.halo, 0.5 + 0.5 * (1 - (1 - this.ring) ** 3) + Math.sin(this.ring * Math.PI) * 0.12)
    }
    this.sunGroup.updateMatrixWorld(true)
  }

  private shots(story: Story): Shot[] {
    const at = this.sunSpot(), sun = { ...shot([0, 0, 0], 0.088, 0.074, -0.3, 0.14, 0.5), at }, crown = { ...shot([0, 0, 0], 0.13, 0.11, -0.22, 0.1, 0.5), at: at.clone().lerp(pivot, 0.12) }
    return [whole, mix(gears, whole, glide(this.wide)), apart, sun, crown]
  }

  private light(dt: number, story: Story, scene: number) {
    for (const lamp of this.lamps) {
      let want = 1
      if (scene === 1 && !story.wide) want = lamp.group === 'great' || lamp.group === 'middle' ? 1 : 0.14
      if (scene === 2 && story.over) want = (['great', 'middle', 'winding'].includes(lamp.group) ? 'movement' : lamp.group) === story.over ? 1.25 : 0.3
      if (scene > 2) want = lamp.group === 'hands' ? 1 : 0.3
      const k = 1 - Math.exp(-dt / 0.16)
      lamp.level += (want - lamp.level) * k
      lamp.glow += ((scene === 0 && this.hover?.id === lamp.group ? 1 : 0) - lamp.glow) * k
      lamp.material.color.copy(lamp.color).multiplyScalar(lamp.level)
      lamp.material.emissive.setRGB(0.32, 0.2, 0.05).multiplyScalar(lamp.glow)
      if (lamp.material instanceof THREE.MeshPhysicalMaterial) Object.assign(lamp.material, { clearcoat: lamp.coat * lamp.level, specularIntensity: lamp.level })
    }
  }

  step(dt: number, story: Story, w: number, h: number) {
    const { gearing } = this, ease = (rate: number) => 1 - Math.exp(-dt / rate)
    this.scroll = this.scroll < 0 ? story.scroll : this.scroll + (story.scroll - this.scroll) * (story.still ? 1 : ease(0.12))
    const scene = Math.round(this.scroll), from = Math.min(Math.floor(this.scroll), 3), k = glide((this.scroll - from - 0.14) / 0.72)
    for (const arbor of gearing.loose) arbor.loose = scene === 0 && story.out.includes(arbor.name)
    gearing.goal = story.teeth
    this.wide = THREE.MathUtils.clamp(this.wide + (story.wide ? dt : -dt) / 1.5, 0, 1)
    this.spread = from === 1 ? k : from === 2 ? 1 - k : 0
    const lift = Object.fromEntries(modules.map(m => [m.id, m.lift * this.spread]))
    for (const arbor of gearing.arbors) arbor.lift = lift[moduleOf(arbor.joint.name + '.')!]!
    for (const { node, home, module } of this.layers) node.position.z = home + lift[module]!
    gearing.step(dt, story.still)
    this.cutWheels()
    this.placeWheels()
    this.placeSun(dt, story)
    this.light(dt, story, scene)
    const shots = this.shots(story)
    this.director.frame(mix(shots[from]!, shots[from + 1]!, k), w, h)
    this.measure(w, h)
    this.view.touch()
  }

  private measure(w: number, h: number) {
    const { camera } = this.director, spot = new THREE.Vector3()
    const place = (id: string) => {
      spot.project(camera)
      const x = ((spot.x + 1) / 2) * w, y = ((1 - spot.y) / 2) * h, el = this.tags.get(id)
      if (el) {
        el.style.transform = `translate(${x}px, ${y}px)`
        el.classList.toggle('flip', x > w - 230)
      }
      return { x, y }
    }
    for (const disk of this.disks) {
      const grown = disk.arbor.id === 'great' ? 1 : this.gearing.teeth / HOME
      disk.far = this.gearing.spot(disk.arbor, spot).distanceTo(camera.position)
      disk.r = disk.radius * grown / disk.far / Math.tan(THREE.MathUtils.degToRad(camera.fov / 2)) * h / 2
      Object.assign(disk, place(disk.arbor.name))
    }
    for (const m of modules) {
      spot.set(...m.tag).z += m.lift * this.spread
      place(m.id)
    }
  }
}
