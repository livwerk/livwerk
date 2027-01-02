import * as T from 'three/webgpu'
import { Fn, mix, mx_noise_float, normalView, positionViewDirection, smoothstep, uv, vec3, vec4 } from 'three/tsl'
import type { Live } from './live'
import type { Crag } from './ocean/shore'
import { Spray } from './ocean/spray'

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
  Object.assign(made, { transparent: true, depthWrite: false, blending: T.AdditiveBlending, fog: false, visible: made.opacity < 0.016 })
  const core = normalView.dot(positionViewDirection).abs().pow(2.5), fade = uv().y.oneMinus().pow(1.7).mul(smoothstep(0, 0.03, uv().y))
  const air = (live.setting.rain ?? 0) * 0.16 + 0.05
  made.outputNode = vec4(vec3(1, 0.9, 0.66).mul(core).mul(fade).mul(air), 1)
}

export class Falls {
  private mist?: Spray

  constructor(live: Live, root: T.Object3D) {
    const feet: Crag[] = []
    root.traverse(o => {
      if (!(o instanceof T.Mesh) || (o.material as T.Material).name !== 'waterfall') return
      const box = new T.Box3().setFromObject(o), p = o.geometry.attributes.position!, drop = box.max.y - box.min.y, ends = [box.max.y, box.min.y].map(y => {
        const mid = new T.Vector3(), v = new T.Vector3(), side = new T.Box3()
        let many = 0
        for (let i = 0; i < p.count; i++) if (Math.abs(v.fromBufferAttribute(p, i).applyMatrix4(o.matrixWorld).y - y) < drop * 0.05) { mid.add(v); side.expandByPoint(v); many++ }
        return { mid: mid.divideScalar(many), wide: side.getSize(v.set(0, 0, 0)).setY(0).length() }
      }) as [{ mid: T.Vector3; wide: number }, { mid: T.Vector3; wide: number }]
      const { mid, wide } = ends[1], out = mid.clone().sub(ends[0].mid).setY(0).normalize()
      for (let i = 0; i < 6; i++) feet.push({ x: mid.x + i * 0.01, y: box.min.y, z: mid.z, outX: out.x * (1 - i * 0.2), outZ: out.z * (1 - i * 0.2), steep: wide, far: 0, drop })
    })
    if (!feet.length) return
    this.mist = new Spray(live)
    this.mist.set(feet)
  }

  dispose() {
    this.mist?.dispose()
  }
}
