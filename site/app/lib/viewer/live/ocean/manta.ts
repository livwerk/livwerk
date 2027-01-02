import * as T from 'three/webgpu'
import { mix, positionGeometry, smoothstep, uniform, varying, vec3 } from 'three/tsl'
import type { Live } from '../live'

function shape() {
  const n = 28, m = 18, at: number[] = [], index: number[] = []
  for (const side of [1, -1]) {
    const from = at.length / 3
    for (let j = 0; j <= m; j++) for (let i = 0; i <= n; i++) {
      const u = i / n * 2 - 1, v = j / m, a = Math.abs(u)
      const front = 0.34 - 0.2 * a ** 1.5 - 0.28 * a ** 4, back = -0.38 + 0.5 * a ** 0.8 - 0.24 * a ** 3
      const z = front + (back - front) * v, thick = 0.1 * (1 - a) ** 1.3 * Math.sin(Math.PI * Math.min(1, v * 1.05)) ** 0.7
      at.push(u, side * thick * (side > 0 ? 1 : 0.6), z)
    }
    for (let j = 0; j < m; j++) for (let i = 0; i < n; i++) {
      const a = from + j * (n + 1) + i, b = a + 1, c = a + n + 1, d = c + 1
      index.push(...(side > 0 ? [a, b, c, b, d, c] : [a, c, b, b, c, d]))
    }
  }
  const strip = (x0: number, x1: number, z0: number, z1: number, w: number, y: number) => {
    const from = at.length / 3, k = 8
    for (let i = 0; i <= k; i++) {
      const t = i / k, x = x0 + (x1 - x0) * t, z = z0 + (z1 - z0) * t, s = w * (1 - t * 0.85)
      at.push(x - s, y, z, x + s, y - s * 0.5, z)
    }
    for (let i = 0; i < k; i++) index.push(from + i * 2, from + i * 2 + 1, from + i * 2 + 2, from + i * 2 + 1, from + i * 2 + 3, from + i * 2 + 2)
  }
  strip(0, 0, -0.36, -1.25, 0.014, 0.02)
  strip(0.13, 0.1, 0.3, 0.5, 0.035, 0)
  strip(-0.13, -0.1, 0.3, 0.5, 0.035, 0)
  const g = new T.BufferGeometry()
  g.setAttribute('position', new T.Float32BufferAttribute(at, 3))
  g.setIndex(index)
  g.computeVertexNormals()
  return g
}

export class Manta {
  readonly group = new T.Group()
  private stop: () => void
  private geometry = shape()
  private material: T.MeshStandardNodeMaterial

  constructor(live: Live, o: { count: number; low: [number, number, number]; high: [number, number, number]; size?: number }) {
    const material = this.material = new T.MeshStandardNodeMaterial({ side: T.DoubleSide, roughness: 0.55 }), beat = uniform(0).onObjectUpdate(({ object }) => object!.userData.beat as number)
    material.name = 'manta'
    const a = positionGeometry.x.abs(), lift = beat.sub(a.mul(1.5)).sin().mul(a.pow(1.6)).mul(0.42), pull = beat.sub(a.mul(1.5)).cos().mul(a.pow(2)).mul(0.07)
    material.positionNode = vec3(positionGeometry.x.mul(a.pow(2).mul(0.12).oneMinus()), positionGeometry.y.add(lift), positionGeometry.z.add(pull))
    const top = varying(positionGeometry.y), z = varying(positionGeometry.z), x = varying(a), tint = (c: number) => uniform(new T.Color(c)) as unknown as T.Node<'vec3'>
    const patch = smoothstep(0.05, 0.12, z).mul(smoothstep(0.3, 0.2, z)).mul(smoothstep(0.34, 0.2, x)).mul(smoothstep(0.03, 0.1, x))
    material.colorNode = mix(tint(0xe4e9ea), mix(tint(0x18222b), tint(0xb9c3c6), patch), smoothstep(-0.004, 0.004, top))
    const [low, high] = [new T.Vector3(...o.low), new T.Vector3(...o.high)], mid = low.clone().add(high).multiplyScalar(0.5), span = high.clone().sub(low)
    for (let i = 0; i < o.count; i++) {
      const m = new T.Mesh(this.geometry, material)
      Object.assign(m, { name: 'manta', castShadow: true, receiveShadow: true, frustumCulled: false, raycast: () => {} })
      m.scale.setScalar((o.size ?? 1.7) * (0.85 + 0.3 * ((i * 0.618) % 1)))
      this.group.add(m)
    }
    live.scene.add(this.group)
    const path = (i: number, t: number, out: T.Vector3) => out.set(mid.x + span.x * 0.42 * Math.sin(t * 0.055 + i * 2.4), mid.y + span.y * 0.34 * Math.sin(t * 0.09 + i * 1.7), mid.z + span.z * 0.42 * Math.cos(t * 0.067 + i * 3.1))
    const here = new T.Vector3(), next = new T.Vector3(), side = new T.Vector3()
    this.stop = live.every((_, t) => {
      this.group.children.forEach((m, i) => {
        path(i, t, here)
        path(i, t + 0.6, next)
        path(i, t + 2.4, side)
        m.position.copy(here)
        m.up.set(0, 1, 0)
        m.lookAt(next)
        const bend = next.sub(here).normalize().cross(side.sub(here).normalize()).y
        m.rotateZ(T.MathUtils.clamp(-bend * 1.6, -0.7, 0.7))
        m.userData.beat = t * (1.5 + 0.2 * (i % 3)) + i * 1.9
      })
      return live.playing && live.alive
    }, 79)
  }

  dispose() {
    this.stop()
    this.group.removeFromParent()
    this.geometry.dispose()
    this.material.dispose()
  }
}
