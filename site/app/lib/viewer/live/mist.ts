import { Fn, depthToViewZ, float, getViewPosition, int, ivec2, max, rtt, texture, textureLoad, textureSize, uniform, uv, vec2, vec3, vec4, wgsl, wgslFn } from 'three/tsl'
import * as T from 'three/webgpu'
import code from './mist.wgsl?raw'
import { grain } from './shadow'
import { AT, type Color, type Step } from './steps'

const [seen, march] = code.trim().split(/\n(?=fn )/) as [string, string]
const run = wgslFn(march, [wgsl(seen)])

export const mist: Step = {
  order: AT.air,
  make(input, { live, depth, keep, sync, texture: flat }) {
    const { heaven, cover, setting } = live, steps = live.grade.mist
    const on = !!heaven && !!cover && steps > 0 && (setting.mist.density > 0 || heaven.fog.value.x > 0)
    if (heaven) heaven.fog.value.w = on ? 1 : 0
    if (!on) return null
    if (cover!.maps.some(m => !m.map)) { live.post.retry(); return null }
    const thin = uniform(new T.Vector4()), world = uniform(new T.Matrix4()), inverse = uniform(new T.Matrix4()), eye = uniform(new T.Vector3())
    sync(() => {
      const { density, reach, power } = live.setting.mist
      thin.value.set(density, reach, power, 0)
    })
    world.onRenderUpdate(() => live.camera.matrixWorld)
    inverse.onRenderUpdate(() => live.camera.projectionMatrixInverse)
    eye.onRenderUpdate(() => live.eye.position)
    const marched = keep(rtt(Fn(() => {
      const size = vec2(textureSize(depth, 0)), at = ivec2(uv().mul(size))
      const d = textureLoad(depth, at).r.toVar()
      const spot = world.mul(vec4(getViewPosition(uv(), max(d, 1e-7), inverse), 1)).xyz
      const { right, up } = cover!.axes, maps = cover!.maps, pick = (i: number) => maps[Math.min(i, maps.length - 1)]!
      const place = (i: number) => vec4(pick(i).at, pick(i).reach)
      return run({
        eye, spot, jitter: grain(), steps: int(steps), thin, fog: heaven!.fog, sun: heaven!.toward, beam: heaven!.beam, right, up,
        map0: texture(pick(0).map!), map1: texture(pick(1).map!), map2: texture(pick(2).map!),
        at0: place(0), at1: place(1), at2: place(2), range: vec3(pick(0).range, pick(1).range, pick(2).range),
      })
    })() as unknown as T.Node, null, null, { resolutionScale: live.post.scale * 0.5 }) as unknown as T.TextureNode)
    const color = flat(input)
    return Fn(() => {
      const size = vec2(textureSize(marched, 0)), at = uv().mul(size).sub(0.5), base = at.floor(), part = at.fract()
      const d = depthToViewZ(depth.sample(uv()).r, float(live.camera.near), float(live.camera.far), live.camera).negate().min(6e4).toVar()
      const sum = vec3(0).toVar(), weight = float(0).toVar()
      for (let y = 0; y < 2; y++) for (let x = 0; x < 2; x++) {
        const s = textureLoad(marched, ivec2(base.add(vec2(x, y)).clamp(vec2(0), size.sub(1))))
        const near = s.w.sub(d).abs().div(d.mul(0.08).add(0.05)).oneMinus().clamp(0.002, 1)
        const w = (x ? part.x : part.x.oneMinus()).mul(y ? part.y : part.y.oneMinus()).add(0.001).mul(near)
        sum.addAssign(s.rgb.mul(w))
        weight.addAssign(w)
      }
      const c = color.sample(uv())
      return vec4(c.rgb.add(sum.div(weight)), c.a)
    })() as unknown as Color
  },
}
