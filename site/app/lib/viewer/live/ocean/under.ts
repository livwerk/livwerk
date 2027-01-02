import { Fn, getViewPosition, max, sampler, texture as flat, textureLoad, textureSize, uniform, uv, ivec2, vec2, vec3, vec4, float } from 'three/tsl'
import * as T from 'three/webgpu'
import { AT, type Color, type Step } from '../steps'
import { grain } from '../shadow'
import { dive } from './ocean'

export const under: Step = {
  order: AT.air + 20,
  make(input, { live, depth, sync, texture }) {
    const { ocean, heaven } = live
    if (!ocean || !heaven) return null
    const color = texture(input), world = uniform(new T.Matrix4()), inverse = uniform(new T.Matrix4()), eye = uniform(new T.Vector3()), wet = uniform(0)
    sync(() => { wet.value = live.camera.position.y < ocean.sea.level ? 1 : 0 })
    world.onRenderUpdate(() => live.camera.matrixWorld)
    inverse.onRenderUpdate(() => live.camera.projectionMatrixInverse)
    eye.onRenderUpdate(() => live.eye.position)
    const tide = flat(ocean.tide.map)
    const zenith = heaven.look(vec3(0, 1, 0) as unknown as T.Node<'vec3'>)
    return Fn(() => {
      const c = color.sample(uv()).toVar(), size = vec2(textureSize(depth, 0)), d = textureLoad(depth, ivec2(uv().mul(size))).r
      const spot = world.mul(vec4(getViewPosition(uv(), max(d, 1e-7), inverse), 1)).xyz
      const wetted = dive({ color: c, spot, eye, level: ocean.level, absorb: ocean.absorb, tint: ocean.tint, sun: heaven.toward, beam: heaven.beam, zenith, far: float(400), jitter: grain(), tide, wrap: sampler(tide), sizes: ocean.sizes }) as unknown as Color
      return wet.greaterThan(0.5).select(wetted, c)
    })() as unknown as Color
  },
}
