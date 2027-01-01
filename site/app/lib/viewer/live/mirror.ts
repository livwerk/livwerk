import { roughness, smoothstep, texture, vec4 } from 'three/tsl'
import { ssr } from 'three/examples/jsm/tsl/display/SSRNode.js'
import * as T from 'three/webgpu'
import { AT, type Step, before } from './steps'

export const mirror: Step = {
  order: AT.light + 10,
  gather({ live, color, depth, normal, keep, sync, later }) {
    const { power } = live.setting.mirror, level = live.grade.mirror
    if (!power || !level) return
    const trace = keep(ssr(color as unknown as T.Node<'vec4'>, depth as unknown as T.Node<'vec4'>, normal as unknown as T.Node<'vec3'>, { camera: live.camera, reflectNonMetals: true, roughnessNode: normal.a as unknown as T.Node<'float'> }))
    trace.resolutionScale = level.scale * live.grade.scale
    trace.quality.value = level.quality
    const size = live.renderer.getDrawingBufferSize(new T.Vector2())
    trace.setSize(Math.max(size.x, 256), Math.max(size.y, 256))
    sync(() => {
      trace.maxDistance.value = live.setting.mirror.reach
      trace.thickness.value = live.setting.mirror.thickness
    })
    const made = trace.getTextureNode(), old = texture(made.value)
    const seen = old.sample(before()).level(roughness.mul(roughness).mul(5))
    later(made, { indirectSpecular: vec4(seen.rgb, seen.a.min(1)).mul(smoothstep(0.62, 0.3, roughness)).mul(power) })
  },
}
