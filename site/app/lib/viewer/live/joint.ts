import { Fn, depthToViewZ, float, ivec2, screenUV, textureLoad, textureSize, vec2, vec4 } from 'three/tsl'
import type * as T from 'three/webgpu'
import type { Live } from './live'

export const joint = (small: T.TextureNode, live: Live) => Fn(() => {
  const far = (uv: T.Node<'vec2'>) => depthToViewZ(textureLoad(live.depth, ivec2(uv.mul(vec2(textureSize(live.depth, 0))))).r, float(live.camera.near), float(live.camera.far), live.camera).negate().min(6e4)
  const size = vec2(textureSize(small, 0)), at = screenUV.mul(size).sub(0.5), base = at.floor(), part = at.fract(), rim = vec2(0.5).div(vec2(textureSize(live.depth, 0))), here = far(screenUV.add(rim) as unknown as T.Node<'vec2'>).max(far(screenUV.sub(rim) as unknown as T.Node<'vec2'>)).max(far(screenUV.add(rim.mul(vec2(1, -1))) as unknown as T.Node<'vec2'>)).max(far(screenUV.sub(rim.mul(vec2(1, -1))) as unknown as T.Node<'vec2'>)).toVar()
  const sum = vec4(0).toVar(), weight = float(0).toVar()
  for (let y = 0; y < 2; y++) for (let x = 0; x < 2; x++) {
    const cell = base.add(vec2(x, y)).clamp(vec2(0), size.sub(1)), near = far(cell.add(0.5).div(size) as unknown as T.Node<'vec2'>).sub(here).abs().div(here.mul(0.08).add(0.05)).oneMinus().clamp(0.002, 1)
    const w = (x ? part.x : part.x.oneMinus()).mul(y ? part.y : part.y.oneMinus()).add(0.001).mul(near)
    sum.addAssign(textureLoad(small, ivec2(cell)).mul(w))
    weight.addAssign(w)
  }
  return sum.div(weight)
})() as unknown as T.Node<'vec4'>
