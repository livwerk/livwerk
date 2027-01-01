import * as T from 'three/webgpu'
import type { Live } from './live'

export interface Block {
  readonly id: string
  readonly root: T.Object3D
  readonly box: T.Box3
}

export interface BlockOptions {
  box?: T.Box3
  compile?: boolean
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
    if (options.compile) await this.live.compile(root)
    if (this.wait.get(id) !== ticket || this.live.disposed) {
      this.live.looks.undress(root)
      return null
    }
    this.wait.delete(id)
    this.drop(id)
    const block: Block = { id, root, box: options.box ?? new T.Box3().setFromObject(root) }
    this.all.set(id, block)
    this.group.add(root)
    this.changed()
    return block
  }

  remove(id: string) {
    this.wait.delete(id)
    const root = this.drop(id)
    if (root) this.changed()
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

  private drop(id: string) {
    const old = this.all.get(id)
    if (!old) return null
    this.all.delete(id)
    this.group.remove(old.root)
    this.live.looks.undress(old.root)
    return old.root
  }

  private changed() {
    this.live.shade()
    this.live.touch()
  }
}
