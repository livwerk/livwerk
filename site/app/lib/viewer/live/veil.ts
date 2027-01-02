import * as T from 'three/webgpu'
import { cameraFar, cameraNear, cameraPosition, cameraWorldMatrix, ivec2, pass, perspectiveDepthToViewZ, positionWorld, screenUV, textureLoad, textureSize, vec2, vec4 } from 'three/tsl'
import { joint } from './joint'
import type { Live } from './live'
import { AT, type Color, type Step } from './steps'

export function behind(live: Live) {
  const d = textureLoad(live.depth, ivec2(screenUV.mul(vec2(textureSize(live.depth, 0))))).r
  const ahead = positionWorld.sub(cameraPosition).normalize().dot(cameraWorldMatrix.mul(vec4(0, 0, -1, 0)).xyz)
  return perspectiveDepthToViewZ(d.max(1e-7) as unknown as T.Node<'float'>, cameraNear, cameraFar).negate().div(ahead) as unknown as T.Node<'float'>
}

export const veil: Step = {
  order: AT.steady + 20,
  make(input, { live, keep }) {
    if (!live.soft.children.length) return null
    const layer = joint(keep(pass(live.soft, live.camera)).setResolutionScale(0.5).getTextureNode(), live)
    return vec4(input.rgb.mul(layer.a.oneMinus()).add(layer.rgb), input.a) as unknown as Color
  },
}
