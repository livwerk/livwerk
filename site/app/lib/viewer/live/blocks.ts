import * as T from 'three/webgpu'
import { Batches } from './batch/batches'
import type { Live } from './live'

export interface Block {
  readonly id: string
  readonly root: T.Object3D
  readonly box: T.Box3
  batches?: Batches
  readonly batched: boolean
}

export interface BlockOptions {
  box?: T.Box3
  compile?: boolean
  batch?: boolean
  detail?: boolean
}

export class Blocks {
  private all = new Map<string, Block>()
  private wait = new Map<string, symbol>()
  readonly group = new T.Group()

  constructor(private live: Live) {
    this.group.name = 'blocks'
  }

  get(id: string) {
    return this.all.get(id)
  }

  [Symbol.iterator]() {
    return this.all.values()
  }

  async add(id: string, root: T.Object3D, options: BlockOptions = {}) {
    const ticket = Symbol(id)
    this.wait.set(id, ticket)
    this.live.looks.dress(root)
    root.updateMatrixWorld(true)
    const box = options.box ?? new T.Box3().setFromObject(root)
    const batched = options.batch !== false
    const batches = !batched || this.live.looks.style?.batch === false ? undefined : await Batches.build(root, this.live.eye, options.detail !== false)
    if (options.compile) {
      if (batches) await this.live.compile(batches.group)
      await this.live.compile(root)
    }
    if (this.wait.get(id) !== ticket || this.live.disposed) {
      batches?.dispose()
      this.live.looks.undress(root)
      return null
    }
    this.wait.delete(id)
    this.drop(id)
    const block: Block = { id, root, box, batches, batched }
    this.all.set(id, block)
    this.group.add(root)
    if (batches) this.group.add(batches.group)
    this.changed(box)
    return block
  }

  remove(id: string) {
    this.wait.delete(id)
    const box = this.all.get(id)?.box, root = this.drop(id)
    if (root) this.changed(box)
    return root
  }

  clear() {
    for (const id of [...this.all.keys()]) this.drop(id)
    this.wait.clear()
  }

  bounds() {
    const box = new T.Box3()
    for (const b of this.all.values()) box.union(b.box)
    return box
  }

  async renew() {
    for (const b of [...this.all.values()]) {
      b.batches?.dispose()
      b.batches = undefined
      if (!b.batched || this.live.looks.style?.batch === false) continue
      const next = b.batches = await Batches.build(b.root, this.live.eye, true)
      if (this.all.get(b.id) !== b || b.batches !== next) { next.dispose(); continue }
      this.group.add(next.group)
    }
    this.changed()
  }

  cull(all: boolean) {
    for (const b of this.all.values()) b.batches?.cull(all)
  }

  sync() {
    let changed = false
    for (const b of this.all.values()) changed = !!b.batches?.sync() || changed
    return changed
  }

  private drop(id: string) {
    const old = this.all.get(id)
    if (!old) return null
    this.all.delete(id)
    this.group.remove(old.root)
    old.batches?.dispose()
    this.live.looks.undress(old.root)
    return old.root
  }

  private changed(box?: T.Box3) {
    this.live.shade(box)
    this.live.touch()
  }
}
