import { depthToViewZ, float, int, rtt, uniform, vec2 } from 'three/tsl'
import { dof } from 'three/examples/jsm/tsl/display/DepthOfFieldNode.js'
import { motionBlur } from 'three/examples/jsm/tsl/display/MotionBlur.js'
import * as T from 'three/webgpu'
import { AT, type Color, type Step } from './steps'

export const focus: Step = {
  order: AT.lens - 10,
  make(input, { live, depth, keep, sync }) {
    if (!live.setting.optics.aperture || !live.grade.glow) return null
    const at = uniform(1), range = uniform(1), size = uniform(1), { camera } = live
    sync(() => {
      const { aperture } = live.setting.optics
      at.value = live.focus
      range.value = live.focus * T.MathUtils.lerp(1.6, 0.3, aperture)
      size.value = 5 * aperture * live.renderer.getPixelRatio()
    })
    const away = depthToViewZ(depth.r, float(camera.near), float(camera.far), camera) as unknown as T.Node<'float'>
    return keep(dof(input, away, at, range, size)) as unknown as Color
  },
}

export const shutter: Step = {
  order: AT.lens - 5,
  make(input, { live, velocity, keep }) {
    const { shutter } = live.setting.optics
    if (!shutter || !live.grade.glow) return null
    const flat = keep(rtt(input) as unknown as T.TextureNode)
    return motionBlur(flat, velocity.xy.mul(vec2(0.5, -0.5)).mul(shutter), int(10)) as unknown as Color
  },
}
