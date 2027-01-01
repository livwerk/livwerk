import * as T from 'three/webgpu'
import { pass } from 'three/tsl'
import type { Live } from './live'
import { type Color, type Frame, type Step, builtin } from './steps'

export class Post {
  readonly pipeline: T.RenderPipeline
  private pass?: T.PassNode
  private trash: { dispose(): void }[] = []
  private syncs: (() => void)[] = []
  private stale = true
  readonly off = new Set<string>()

  constructor(private live: Live) {
    this.pipeline = new T.RenderPipeline(live.renderer)
    this.pipeline.outputColorTransform = false
  }

  rebuild() {
    this.stale = true
  }

  steps() {
    const all: Record<string, Step | null> = { ...builtin, ...this.live.looks.style?.steps }
    return Object.entries(all)
      .filter((e): e is [string, Step] => !!e[1] && !this.off.has(e[0]))
      .sort((a, b) => a[1].order - b[1].order)
  }

  private clean() {
    for (const x of this.trash) x.dispose()
    this.trash = []
    this.syncs = []
  }

  private build() {
    this.stale = false
    this.clean()
    this.pass = pass(this.live.scene, this.live.camera)
    this.trash.push(this.pass)
    const frame: Frame = {
      live: this.live,
      color: this.pass.getTextureNode(),
      depth: this.pass.getTextureNode('depth'),
      keep: item => { this.trash.push(item); return item },
      sync: update => { this.syncs.push(update) },
    }
    let out = frame.color as unknown as Color
    for (const [, step] of this.steps()) out = step.make(out, frame) ?? out
    this.pipeline.outputNode = out
    this.pipeline.needsUpdate = true
  }

  render() {
    if (this.stale) this.build()
    for (const s of this.syncs) s()
    this.pipeline.render()
  }

  async compile(root: T.Object3D) {
    const { renderer, scene, camera } = this.live
    if (this.stale) this.build()
    const target = renderer.getRenderTarget(), mrt = renderer.getMRT()
    renderer.setRenderTarget(this.pass!.renderTarget)
    renderer.setMRT(this.pass!.getMRT())
    const work = renderer.compileAsync(root, camera, scene)
    renderer.setRenderTarget(target)
    renderer.setMRT(mrt)
    await work
  }

  dispose() {
    this.clean()
    this.pipeline.dispose()
  }
}
