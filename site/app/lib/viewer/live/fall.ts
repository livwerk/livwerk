import * as T from 'three/webgpu'
import { Fn, mix, mx_noise_float, normalView, positionViewDirection, smoothstep, uv, vec3, vec4 } from 'three/tsl'
import type { Live } from './live'
import { Plume } from './plume'

export function falling(made: T.MeshStandardNodeMaterial, live: Live) {
  made.transparent = true
  made.depthWrite = false
  made.colorNode = Fn(() => {
    const at = uv(), s = at.y.sub(live.clock), age = at.y.mul(0.55).min(1)
    const big = mx_noise_float(vec3(at.x.mul(11), s.mul(2.1), 0)), fine = mx_noise_float(vec3(at.x.mul(47), s.mul(4.3), 7))
    const body = big.mul(0.65).add(fine.mul(0.5)), edge = smoothstep(0, 0.16, at.x.add(body.mul(0.09))).mul(smoothstep(1, 0.84, at.x.add(body.mul(0.09))))
    const foam = smoothstep(-0.35, 0.3, body.add(age.mul(0.6)))
    return vec4(mix(vec3(0.34, 0.47, 0.48), vec3(0.86, 0.9, 0.91), foam), edge.mul(smoothstep(-0.75, 0.05, body.add(age.oneMinus().mul(0.7)))).mul(0.92))
  })()
}

export function shining(made: T.MeshStandardNodeMaterial, live: Live) {
  Object.assign(made, { transparent: true, depthWrite: false, blending: T.AdditiveBlending, fog: false })
  const core = normalView.dot(positionViewDirection).abs().pow(2.5), fade = uv().y.oneMinus().pow(1.7).mul(smoothstep(0, 0.03, uv().y))
  const air = (live.setting.rain ?? 0) * 0.07 + 0.02
  made.outputNode = vec4(vec3(1, 0.9, 0.66).mul(core).mul(fade).mul(air), 1)
}

export class Falls {
  private mist: Plume[] = []

  constructor(live: Live, root: T.Object3D) {
    root.traverse(o => {
      if (!(o instanceof T.Mesh) || (o.material as T.Material).name !== 'waterfall') return
      const box = new T.Box3().setFromObject(o), p = o.geometry.attributes.position!, v = new T.Vector3(), foot = new T.Vector3(), tall = box.max.y - box.min.y
      let many = 0
      for (let i = 0; i < p.count; i++) if (v.fromBufferAttribute(p, i).applyMatrix4(o.matrixWorld).y < box.min.y + tall * 0.05) { foot.add(v); many++ }
      foot.divideScalar(many)
      const wide = Math.max(box.max.x - box.min.x, box.max.z - box.min.z)
      this.mist.push(new Plume(live, { at: [foot.x, box.min.y - 0.3, foot.z], height: Math.max(3, tall * 0.6), width: wide * 0.45, color: 0xffffff, thick: 0.35, speed: 2.5 }))
    })
  }

  dispose() {
    for (const m of this.mist) m.dispose()
  }
}
