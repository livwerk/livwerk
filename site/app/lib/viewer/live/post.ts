import * as T from 'three/webgpu'
import { Fn, context, mrt, normalView, output, pass, positionWorld, roughness, rtt, vec4, velocity } from 'three/tsl'
import type { Live } from './live'
import { focus, shutter } from './lens'
import { meter } from './meter'
import { mirror } from './mirror'
import { mist } from './mist'
import { under } from './ocean/under'
import { type Color, type Frame, type Step, basic } from './steps'
import { veil } from './veil'

export const builtin: Record<string, Step> = { ...basic, mirror, mist, under, veil, meter, focus, shutter }

const clearOf = (node: (object: T.Object3D | null) => T.Node) => Fn((builder: T.NodeBuilder) => builder.material?.transparent ? vec4(0) : node(builder.object) as T.Node<'vec4'>)()
const still = (o: T.Object3D | null) => o instanceof T.InstancedMesh ? !o.userData.moving : !!o?.userData.still

export class Post {
  readonly pipeline: T.RenderPipeline
  private main?: T.PassNode
  private trash: { dispose(): void }[] = []
  private syncs: (() => void)[] = []
  private stale = true
  private again = false
  scale = 1
  readonly off = new Set<string>()

  constructor(private live: Live) {
    this.pipeline = new T.RenderPipeline(live.renderer)
    this.pipeline.outputColorTransform = false
  }

  rebuild() {
    this.stale = true
  }

  retry() {
    this.again = true
  }

  get depth() {
    const backend = this.live.renderer.backend as unknown as { get(t: unknown): { texture?: GPUTexture } }, d = this.main?.renderTarget.depthTexture
    return d ? backend.get(d).texture : undefined
  }

  steps() {
    const all: Record<string, Step | null> = { ...builtin, ...this.live.looks.style?.steps }
    return Object.entries(all)
      .filter((e): e is [string, Step] => !!e[1] && !this.off.has(e[0]))
      .sort((a, b) => a[1].order - b[1].order)
      .map(e => e[1])
  }

  private clean() {
    for (const x of this.trash) x.dispose()
    this.trash = []
    this.syncs = []
  }

  private build() {
    this.stale = false
    this.clean()
    const { live } = this, { scene, camera, grade } = live, steps = this.steps(), scale = this.scale = steps.includes(basic.steady!) ? grade.scale : 1
    const keep = <X extends { dispose(): void }>(item: X) => { this.trash.push(item); return item }
    const main = this.main = keep(pass(scene, camera)).setResolutionScale(scale)
    if (main.renderTarget.depthTexture) live.depth.value = main.renderTarget.depthTexture
    const a = live.now.mul(vec4(positionWorld, 1)), b = live.before.mul(vec4(positionWorld, 1)), drift = a.xy.div(a.w).sub(b.xy.div(b.w))
    const targets = mrt({ output, normal: clearOf(() => vec4(normalView, roughness)), velocity: clearOf(o => vec4(still(o) ? drift : velocity, 0, 1)) })
    for (const name of ['normal', 'velocity']) targets.setBlendMode(name, new T.BlendMode(T.MaterialBlending))
    main.setMRT(targets)
    const color = main.getTextureNode(), next: T.Node[] = [], given: Record<string, T.Node> = {}
    const frame: Frame = {
      live,
      color,
      depth: main.getTextureNode('depth'),
      normal: main.getTextureNode('normal'),
      velocity: main.getTextureNode('velocity'),
      keep,
      sync: update => { this.syncs.push(update) },
      texture: input => input as unknown === color ? color : keep(rtt(input, null, null, { resolutionScale: scale }) as unknown as T.TextureNode),
      later: (node, use) => {
        if (node) next.push(node)
        for (const [key, value] of Object.entries(use)) {
          const under = given[key] as Color | undefined, over = value as Color
          given[key] = under && key.startsWith('indirect') ? vec4(over.rgb.add(under.rgb.mul(over.a.oneMinus())), over.a.oneMinus().mul(under.a.oneMinus()).oneMinus()) : value
        }
      },
    }
    for (const step of steps) step.gather?.(frame)
    if (Object.keys(given).length) main.contextNode = context(given) as unknown as T.ContextNode<unknown>
    let out = color as unknown as Color
    for (const step of steps) out = step.make?.(out, frame) ?? out
    for (const node of next) out = out.add((node as Color).r.mul(0)) as Color
    this.pipeline.outputNode = out
    this.pipeline.needsUpdate = true
  }

  render() {
    if (this.stale) this.build()
    for (const s of this.syncs) s()
    this.pipeline.render()
    if (this.again && this.live.cover?.maps.every(m => m.map)) {
      this.again = false
      this.rebuild()
      this.live.touch()
    }
  }

  async compile(root: T.Object3D) {
    const { renderer, scene, camera } = this.live
    if (this.stale) this.build()
    const p = this.main!, old = { target: renderer.getRenderTarget(), mrt: renderer.getMRT(), context: renderer.contextNode }
    renderer.setRenderTarget(p.renderTarget)
    renderer.setMRT(p.getMRT())
    if (p.contextNode) renderer.contextNode = p.contextNode as typeof renderer.contextNode
    const work = renderer.compileAsync(root, camera, scene)
    renderer.setRenderTarget(old.target)
    renderer.setMRT(old.mrt)
    renderer.contextNode = old.context
    await work
  }

  dispose() {
    this.clean()
    this.pipeline.dispose()
  }
}
