import * as T from 'three/webgpu'
import { renderOutput } from 'three/tsl'
import { bloom } from 'three/examples/jsm/tsl/display/BloomNode.js'
import { ao } from 'three/examples/jsm/tsl/display/GTAONode.js'
import type { Live } from './live'

export type Color = T.Node<'vec4'>

export interface Frame {
  live: Live
  color: T.TextureNode
  depth: T.TextureNode
  keep<X extends { dispose(): void }>(item: X): X
  sync(update: () => void): void
}

export interface Step {
  order: number
  make(input: Color, frame: Frame): Color | null
}

export const AT = { light: 100, air: 200, steady: 300, lens: 400, tone: 500, ink: 600 } as const

const tones = { filmic: T.ACESFilmicToneMapping, neutral: T.NeutralToneMapping, agx: T.AgXToneMapping }

const occlusion: Step = {
  order: AT.light,
  make(input, { live, depth, keep, sync }) {
    const { amount } = live.setting.occlusion
    if (!amount) return null
    const { scale, samples } = live.grade.occlusion
    const contact = keep(ao(depth, null!, live.camera))
    contact.resolutionScale = scale
    contact.samples.value = samples
    sync(() => {
      contact.radius.value = live.setting.occlusion.radius
      contact.thickness.value = live.setting.occlusion.thickness
    })
    return input.mul(contact.getTextureNode().r.mul(amount).add(1 - amount)) as Color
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

export const builtin: Record<string, Step> = { occlusion, glow, tone }
