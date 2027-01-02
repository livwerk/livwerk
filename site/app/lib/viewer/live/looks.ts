import * as T from 'three/webgpu'
import type { Live } from './live'
import { natural } from './nature'
import type { Patch, Setting } from './setting'
import type { Step } from './steps'

export interface Style {
  name: string
  setting?: Patch<Setting>
  material?(source: T.Material, mesh: T.Mesh, live: Live): T.Material | undefined
  steps?: Record<string, Step | null>
  batch?: boolean
  dispose?(): void
}

const worn = Symbol('worn')
type Dressed = T.Mesh & { [worn]?: T.Material | T.Material[] }

export class Looks {
  private made = new Map<T.Material, T.Material>()
  private plan = ''
  style: Style | null = null

  constructor(private live: Live) {}

  private swap(source: T.Material, mesh: T.Mesh) {
    const old = this.made.get(source)
    if (old) return old
    const surface = this.live.setting.surfaces[source.name]
    let next = this.style?.material?.(source, mesh, this.live)
    if (!next && surface) next = Object.assign(source.clone(), surface)
    next ??= this.style?.material ? undefined : natural(source, mesh, this.live)
    if (!next) return source
    const made = next
    this.made.set(source, made)
    source.addEventListener('dispose', () => {
      if (this.made.get(source) !== made) return
      this.made.delete(source)
      made.dispose()
    })
    return made
  }

  dress(root: T.Object3D) {
    root.traverse(o => {
      const mesh = o as Dressed
      if (!(o instanceof T.Mesh) || mesh[worn]) return
      const before = mesh.material
      const after = Array.isArray(before) ? before.map(m => this.swap(m, mesh)) : this.swap(before, mesh)
      if (Array.isArray(after) ? after.some((m, i) => m !== (before as T.Material[])[i]) : after !== before) {
        mesh[worn] = before
        mesh.material = after
      }
    })
  }

  undress(root: T.Object3D) {
    root.traverse(o => {
      const mesh = o as Dressed
      if (!mesh[worn]) return
      mesh.material = mesh[worn]
      delete mesh[worn]
    })
  }

  use(style: Style | null) {
    const { surfaces, rain, sky } = this.live.setting, plan = JSON.stringify([surfaces, !!rain, sky.kind, this.live.cover?.id])
    if (style === this.style && plan === this.plan) return
    for (const b of this.live.blocks) this.undress(b.root)
    this.forget()
    if (this.style !== style) this.style?.dispose?.()
    this.style = style
    this.plan = plan
    for (const b of this.live.blocks) this.dress(b.root)
    void this.live.blocks.renew()
  }

  forget() {
    for (const m of this.made.values()) m.dispose()
    this.made.clear()
  }

  dispose() {
    for (const b of this.live.blocks) this.undress(b.root)
    this.forget()
    this.style?.dispose?.()
    this.style = null
  }
}
