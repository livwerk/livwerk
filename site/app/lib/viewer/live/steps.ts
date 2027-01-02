import * as T from 'three/webgpu'
import { renderOutput, screenUV, texture, vec2, vec3, vec4, velocity } from 'three/tsl'
import { bloom } from 'three/examples/jsm/tsl/display/BloomNode.js'
import { ao } from 'three/examples/jsm/tsl/display/GTAONode.js'
import { sharpen } from 'three/examples/jsm/tsl/display/SharpenNode.js'
import { taau } from 'three/examples/jsm/tsl/display/TAAUNode.js'
import type { Live } from './live'

export type Color = T.Node<'vec4'>

export interface Frame {
  live: Live
  color: T.TextureNode
  depth: T.TextureNode
  normal: T.TextureNode
  velocity: T.TextureNode
  keep<X extends { dispose(): void }>(item: X): X
  sync(update: () => void): void
  texture(input: Color): T.TextureNode
  later(node: T.Node | null, use: Record<string, T.Node>): void
}

export interface Step {
  order: number
  gather?(frame: Frame): void
  make?(input: Color, frame: Frame): Color | null
}

export const AT = { light: 100, air: 200, steady: 300, lens: 400, tone: 500, ink: 600 } as const

const tones = { filmic: T.ACESFilmicToneMapping, neutral: T.NeutralToneMapping, agx: T.AgXToneMapping }

export const swept = (live: Live, spot: T.Node, moved: T.Node = vec3(0)) => {
  const clip = (m: T.Node, p: T.Node) => { const at = (m as T.Node<'mat4'>).mul(vec4(p as T.Node<'vec3'>, 1)); return at.xy.div(at.w) }
  return vec4(clip(live.now, spot).sub(clip(live.before, (spot as T.Node<'vec3'>).sub(moved as T.Node<'vec3'>))), 0, 1)
}
export const before = () => screenUV.sub(velocity.xy.mul(vec2(0.5, -0.5)))

const occlusion: Step = {
  order: AT.light,
  gather({ live, depth, normal, keep, sync, later }) {
    const { amount } = live.setting.occlusion, level = live.grade.occlusion
    if (!amount || !level) return
    const contact = keep(ao(depth, normal, live.camera))
    contact.resolutionScale = level.scale
    contact.samples.value = level.samples
    contact.useTemporalFiltering = true
    const size = live.renderer.getDrawingBufferSize(new T.Vector2())
    contact.setSize(Math.max(size.x, 256), Math.max(size.y, 256))
    sync(() => {
      contact.radius.value = live.setting.occlusion.radius
      contact.thickness.value = live.setting.occlusion.thickness
    })
    const made = contact.getTextureNode(), old = texture(made.value)
    later(made, { ao: old.sample(before()).r.mul(amount).add(1 - amount) })
  },
}

const steady: Step = {
  order: AT.steady,
  make(input, { live, depth, velocity, keep, texture }) {
    const whole = keep(taau(texture(input), depth, velocity, live.camera))
    return whole.getTextureNode() as unknown as Color
  },
}

const glow: Step = {
  order: AT.lens,
  make(input, { live, keep }) {
    const { power, radius, from } = live.setting.glow
    if (!power || !live.grade.glow) return null
    return input.add(keep(bloom(input, power, radius, from))) as Color
  },
}

const tone: Step = {
  order: AT.tone,
  make: (input, { live }) => renderOutput(input, tones[live.setting.tone], T.SRGBColorSpace) as Color,
}

const crisp: Step = {
  order: AT.tone + 50,
  make: (input, { keep }) => keep(sharpen(input, 0.5)) as unknown as Color,
}

const ambient: Step = {
  order: AT.light - 10,
  gather({ live, later }) {
    if (live.ambient) later(null, live.ambient.nodes())
  },
}

export const basic: Record<string, Step> = { ambient, occlusion, steady, glow, tone, crisp }
