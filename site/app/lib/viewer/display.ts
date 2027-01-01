import * as THREE from 'three'
import { type Drawable, type Model, boxOf, drawable, ghost } from './model'

export type Detail = 'Auto' | 'Demand' | 'Full'
export type Scope = 'All' | 'Solo' | 'Context' | 'Nearby'
export interface DisplayOptions {
  detail: Detail
  scope: Scope
  anchor: string
  radius: number
  point?: THREE.Vector3
}
export interface DisplayInfo extends DisplayOptions {
  total: number
  visible: number
  pending: number
  reused: number
  demand: boolean
}

interface Item {
  node: Drawable
  bounds: THREE.Box3
  cost: number
  mask: number
  visible: boolean
  rank: number
  live: boolean
}

function bounds(o: Drawable) {
  if (o instanceof THREE.InstancedMesh || o instanceof THREE.SkinnedMesh) {
    if (!o.boundingBox) o.computeBoundingBox()
    if (o.boundingBox) return o.boundingBox.clone().applyMatrix4(o.matrixWorld)
  }
  if (!o.geometry.boundingBox) o.geometry.computeBoundingBox()
  return o.geometry.boundingBox!.clone().applyMatrix4(o.matrixWorld)
}

function show(it: Item, live: boolean) {
  if (it.live === live) return
  it.live = live
  if (!live) {
    it.visible = it.node.visible
    it.mask = it.node.layers.mask
  }
  it.node.layers.mask = live ? it.mask : 0
  if (!it.node.children.length) it.node.visible = live && it.visible
}

export class Display {
  private items: Item[] = []
  area?: THREE.Box3
  private first = true
  readonly heavy: boolean
  readonly context = new THREE.Group()
  private tint = new THREE.MeshBasicMaterial({ color: 0x8898aa, transparent: true, opacity: 0.14, depthWrite: false })
  private hints?: THREE.InstancedMesh<THREE.BoxGeometry, THREE.MeshBasicMaterial>
  private proxies: Item[] = []
  private todo: Item[] = []
  private cursor = 0
  private visible = 0
  private reused = 0
  private demand = false
  private moved = 0
  private last = 0
  private selected = ''
  private ranges = new Map<THREE.BufferGeometry, { end: number; count: number; step: number }>()

  constructor(private model: Model, private settings: DisplayOptions, private report: (info: DisplayInfo) => void, kept: Set<THREE.Object3D>) {
    let cost = 0
    model.root.traverse(node => {
      if (!drawable(node)) return
      const g = node.geometry
      const n = (g.index?.count ?? g.attributes.position?.count ?? 0) * (node instanceof THREE.InstancedMesh ? node.count : 1)
      cost += n
      const live = kept.has(node)
      if (live) this.reused++
      this.items.push({ node, cost: n, bounds: bounds(node), rank: 0, mask: node.layers.mask, visible: node.visible, live: true })
      if (!live) show(this.items[this.items.length - 1]!, false)
    })
    this.heavy = this.items.length > 1600 || cost > 4500000
    if (settings.anchor && !model.parts.has(settings.anchor)) Object.assign(settings, { scope: 'All', anchor: '' })
  }

  get limited() {
    return this.heavy || this.settings.scope !== 'All' || this.demand
  }

  get pending() {
    return this.todo.length - this.cursor + this.ranges.size
  }

  private announce() {
    this.report({ ...this.settings, total: this.items.length, visible: this.visible, reused: this.reused, pending: this.pending, demand: this.demand })
  }

  motion() {
    if (this.demand) this.moved = performance.now() || 1
  }

  private members(id: string) {
    const set = new Set<THREE.Object3D>()
    for (const node of this.model.parts.get(id) ?? []) node.traverse(child => set.add(child))
    return set
  }

  plan(camera: THREE.PerspectiveCamera, selected: string, refresh = true) {
    this.selected = selected
    const { detail, scope, anchor, radius, point } = this.settings
    this.demand = detail === 'Demand' || (detail === 'Auto' && this.heavy)
    const focus = this.members(selected)
    const local = this.members(anchor)
    const area = boxOf(this.model.parts.get(anchor) ?? [])
    const span = (area.isEmpty() ? this.model.box : area).getSize(new THREE.Vector3()).length()
    if (area.isEmpty() && point) area.set(point.clone(), point.clone())
    area.expandByScalar(Math.max(0.001, span * radius * (anchor ? 1 : 0.1)))
    this.area = scope === 'Nearby' && !area.isEmpty() ? area : undefined
    camera.updateMatrixWorld()
    const frustum = new THREE.Frustum().setFromProjectionMatrix(new THREE.Matrix4().multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse))
    const size = new THREE.Vector3()
    const center = new THREE.Vector3()
    const ranked: Item[] = []
    this.todo = []
    this.cursor = this.visible = this.moved = 0
    this.last = performance.now()
    this.proxies = []
    this.context.clear()
    for (const it of this.items) {
      if (refresh && !this.first) it.bounds = bounds(it.node)
      const b = it.bounds
      if (scope !== 'All' && !local.has(it.node) && !(scope === 'Nearby' && b.intersectsBox(area))) {
        show(it, false)
        if (scope === 'Context') {
          if (this.heavy || it.node instanceof THREE.InstancedMesh) this.proxies.push(it)
          else this.context.add(ghost(it.node, this.tint, false))
        }
        continue
      }
      const priority = focus.has(it.node) || local.has(it.node)
      const on = frustum.intersectsBox(b)
      if (this.demand && !priority && !on && !this.model.clips.length) {
        show(it, false)
        continue
      }
      const extent = b.getSize(size).lengthSq() / Math.max(b.getCenter(center).distanceToSquared(camera.position), 1e-10)
      it.rank = priority ? Infinity : (on ? 1 : 0) + Math.min(extent, 100) / (1 + it.cost / 600000)
      ranked.push(it)
    }
    ranked.sort((a, b) => b.rank - a.rank)
    let cost = 0
    for (const it of ranked) {
      if (this.demand && it.rank !== Infinity && cost && (cost + it.cost > 3000000 || this.visible + this.todo.length >= 800)) {
        show(it, false)
        this.proxies.push(it)
        continue
      }
      cost += it.cost
      if (it.live) this.visible++
      else this.todo.push(it)
    }
    this.advance()
    this.updateHints()
    this.first = true
  }

  private updateHints() {
    if (!this.proxies.length) return
    this.hints ??= new THREE.InstancedMesh(new THREE.BoxGeometry(), new THREE.MeshBasicMaterial({ color: 0x8999ac, transparent: true, opacity: 0.16, wireframe: true, depthWrite: false }), Math.min(this.items.length, 2500))
    this.hints.frustumCulled = false
    this.hints.raycast = () => {}
    this.context.add(this.hints)
    const m = new THREE.Matrix4()
    const p = new THREE.Vector3()
    const s = new THREE.Vector3()
    this.hints.count = 0
    for (const it of this.proxies) {
      if (this.hints.count === 2500) break
      if (it.bounds.isEmpty()) continue
      it.bounds.getSize(s)
      m.makeScale(s.x, s.y, s.z).setPosition(it.bounds.getCenter(p))
      this.hints.setMatrixAt(this.hints.count++, m)
    }
    this.proxies.length = this.hints.count
    this.hints.instanceMatrix.needsUpdate = true
  }

  private advance() {
    let budget = 600000
    for (const [g, range] of this.ranges) {
      const count = g.drawRange.count + range.step
      g.setDrawRange(0, count < range.end ? count : range.count)
      if (count >= range.end) this.ranges.delete(g)
      budget -= range.step
      if (budget <= 0) break
    }
    for (let i = 0; i < 120 && this.cursor < this.todo.length && budget > 0; i++) {
      const it = this.todo[this.cursor++]!
      const g = it.node.geometry
      const end = g.index?.count ?? g.attributes.position?.count ?? 0
      if (end > 900000 && !g.drawRange.start && g.drawRange.count >= end && !this.ranges.has(g)) {
        this.ranges.set(g, { end, count: g.drawRange.count, step: 600000 })
        g.setDrawRange(0, 600000)
      }
      show(it, true)
      this.visible++
      budget -= it.cost
    }
    this.announce()
  }

  step(camera: THREE.PerspectiveCamera) {
    if (this.first) {
      this.first = false
      return false
    }
    const t = performance.now()
    if (this.moved && (t - this.last > 220 || t - this.moved > 80)) {
      this.plan(camera, this.selected, !!this.model.clips.length)
    } else if (this.pending) this.advance()
    else return false
    return true
  }

  pick(ray: THREE.Ray) {
    const p = new THREE.Vector3()
    let best = Infinity, hit: Drawable | undefined
    for (const it of this.proxies) {
      if (!ray.intersectBox(it.bounds, p)) continue
      const dist = p.distanceToSquared(ray.origin)
      if (dist < best) {
        best = dist
        hit = it.node
      }
    }
    return hit
  }

  finish() {
    for (const [g, range] of this.ranges) g.setDrawRange(0, range.count)
    this.ranges.clear()
    while (this.cursor < this.todo.length) {
      show(this.todo[this.cursor++]!, true)
      this.visible++
    }
    this.announce()
  }

  dispose() {
    for (const [g, range] of this.ranges) g.setDrawRange(0, range.count)
    for (const it of this.items) show(it, true)
    this.context.removeFromParent()
    this.tint.dispose()
    this.hints?.geometry.dispose()
    this.hints?.material.dispose()
    this.hints?.dispose()
  }
}
