import * as T from 'three/webgpu'
import { Fn, Loop, cameraPosition, float, mix, positionGeometry, positionWorld, sampler, smoothstep, texture3D, transformNormalToView, uniform, uniformArray, vec2, vec3, vec4, wgslFn } from 'three/tsl'
import type { Sea } from './air/read'
import type { Live } from './live'

type Num = T.Node<'float'>
type Tri = T.Node<'vec3'>

const ripple = wgslFn(`fn sea_ripple(p: vec2f, time: f32, far: f32, noise: texture_3d<f32>, samp: sampler) -> vec4f {
  let fade = 1.0 / (1.0 + far * 0.03);
  let e = 0.013;
  let a = vec3f(p * 0.19 + vec2f(time * 0.021, time * 0.013), time * 0.017);
  let b = vec3f(p.yx * 0.43 - vec2f(time * 0.019, time * 0.031), time * 0.023 + 0.4);
  let h0 = textureSampleLevel(noise, samp, a, 0.0).g + textureSampleLevel(noise, samp, b, 0.0).b * 0.6;
  let hx = textureSampleLevel(noise, samp, a + vec3f(e, 0.0, 0.0), 0.0).g + textureSampleLevel(noise, samp, b + vec3f(0.0, e, 0.0), 0.0).b * 0.6;
  let hz = textureSampleLevel(noise, samp, a + vec3f(0.0, e, 0.0), 0.0).g + textureSampleLevel(noise, samp, b + vec3f(e, 0.0, 0.0), 0.0).b * 0.6;
  let froth = textureSampleLevel(noise, samp, vec3f(p * 0.31, time * 0.03), 0.0).g * 0.6 + textureSampleLevel(noise, samp, vec3f(p * 1.1, 0.5 - time * 0.02), 0.0).b * 0.4;
  return vec4f((h0 - hx) * fade, (h0 - hz) * fade, froth, fade);
}`)

function sheet() {
  const many = 160, rings: number[] = [], at: number[] = [0, 0, 0], index: number[] = []
  for (let r = 0.35; r < 24000; r *= 1.036) rings.push(r)
  rings.forEach((r, j) => {
    for (let i = 0; i < many; i++) {
      const t = (i + (j % 2) / 2) / many * 2 * Math.PI
      at.push(Math.sin(t) * r, 0, Math.cos(t) * r)
    }
  })
  const id = (j: number, i: number) => 1 + j * many + i % many
  for (let i = 0; i < many; i++) index.push(0, id(0, i), id(0, i + 1))
  for (let j = 0; j + 1 < rings.length; j++) for (let i = 0; i < many; i++) {
    const [a, b, c, d] = [id(j, i), id(j, i + 1), id(j + 1, i), id(j + 1, i + 1)]
    index.push(...(j % 2 ? [a, d, b, a, c, d] : [a, c, b, c, d, b]))
  }
  const g = new T.BufferGeometry()
  g.setAttribute('position', new T.Float32BufferAttribute(at, 3))
  g.setIndex(index)
  return g
}

export class Ocean {
  readonly mesh: T.Mesh<T.BufferGeometry, T.MeshPhysicalNodeMaterial>
  private middle = uniform(new T.Vector2())
  private stop: () => void

  constructor(live: Live, sea: Sea) {
    const { heaven, clock } = live, count = sea.waves.length
    const first = uniformArray(sea.waves.map(w => new T.Vector4(w[0], w[1], w[2], w[3])), 'vec4'), phase = uniformArray(sea.waves.map(w => w[4]), 'float')
    const time = clock as unknown as Num, chop = float(sea.chop)
    const each = (p: T.Node<'vec2'>, far: Num, run: (k: T.Node<'vec2'>, amp: Num, s: Num, c: Num, long: Num) => void) => Loop(count, ({ i }) => {
      const w = first.element(i) as unknown as T.Node<'vec4'>, k = w.xy, long = k.length()
      const amp = w.z.mul(smoothstep(0.17, 0.11, far.mul(long).div(6.2831853).mul(0.015)))
      const a = k.dot(p).sub(w.w.mul(time)).add(phase.element(i) as unknown as Num).toVar()
      run(k as unknown as T.Node<'vec2'>, amp as unknown as Num, a.sin() as unknown as Num, a.cos() as unknown as Num, long as unknown as Num)
    })
    const material = new T.MeshPhysicalNodeMaterial({ metalness: 0, ior: 1.33 })
    material.name = 'sea'
    const rest = positionGeometry.xz.add(this.middle).toVarying('seaRest')
    material.positionNode = Fn(() => {
      const p = positionGeometry.xz.add(this.middle).toVar(), far = p.sub(cameraPosition.xz).length().toVar(), out = vec3(p.x, sea.level, p.y).toVar()
      each(p as unknown as T.Node<'vec2'>, far as unknown as Num, (k, amp, s, c, long) => {
        out.y.addAssign(amp.mul(c))
        out.xz.subAssign(k.div(long).mul(amp.mul(s).mul(chop)))
      })
      return out
    })() as unknown as Tri
    const shape = Fn(() => {
      const far = positionWorld.sub(cameraPosition).length().toVar(), slope = vec2(0).toVar(), pinch = float(0).toVar()
      each(rest as unknown as T.Node<'vec2'>, far.mul(0.25) as unknown as Num, (k, amp, s, c, long) => {
        slope.subAssign(k.mul(amp.mul(s)))
        pinch.addAssign(amp.mul(long).mul(c))
      })
      return vec4(slope, pinch, far)
    })().toVar()
    const noise = heaven!.gpu.noise as T.Data3DTexture
    const small = ripple({ p: rest, time, far: shape.w, noise: texture3D(noise), samp: sampler(texture3D(noise)) }) as unknown as T.Node<'vec4'>
    const normal = vec3(shape.x.negate().add(small.x.mul(1.5)), 1, shape.y.negate().add(small.y.mul(1.5))).normalize()
    const foam = smoothstep(0.62, 1.05, shape.z.mul(chop).add(small.z.sub(0.5).mul(1.1)).add(sea.foam * 0.28)).mul(sea.foam > 0 ? 1 : 0).mul(small.w.mul(0.7).add(0.3))
    const view = cameraPosition.sub(positionWorld).normalize(), deep = vec3(...sea.tint)
    const up = smoothstep(-0.6, 1.4, positionWorld.y.sub(sea.level))
    const pass = view.dot(heaven!.toward.negate() as unknown as Tri).max(0).pow(3).mul(up).mul(1.3).add(up.mul(0.12))
    material.normalNode = transformNormalToView(normal)
    material.colorNode = mix(deep.mul(0.55), vec3(0.86, 0.9, 0.92), foam)
    material.roughnessNode = mix(small.w.oneMinus().mul(0.22).add(0.05), float(0.85), foam)
    material.emissiveNode = deep.mul(vec3(0.9, 1.5, 1.35)).mul(vec3(heaven!.beam as unknown as Tri)).mul(pass).mul(foam.oneMinus()).mul(0.4)
    this.mesh = new T.Mesh(sheet(), material)
    Object.assign(this.mesh, { name: 'sea', frustumCulled: false, receiveShadow: true, raycast: () => {} })
    this.mesh.userData.still = true
    live.scene.add(this.mesh)
    this.stop = live.every(() => {
      const { x, z } = live.camera.position
      this.middle.value.set(Math.round(x / 2) * 2, Math.round(z / 2) * 2)
      return live.playing && live.alive
    }, 78)
  }

  dispose() {
    this.stop()
    this.mesh.removeFromParent()
    this.mesh.geometry.dispose()
    this.mesh.material.dispose()
  }
}
