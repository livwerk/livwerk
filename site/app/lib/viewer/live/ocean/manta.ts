import * as T from 'three/webgpu'
import { mix, positionGeometry, smoothstep, uniform, varying } from 'three/tsl'
import { Crowd, type Member } from '../crowd'
import type { Live } from '../live'

const JOINTS = 4, BEAT = Math.PI * 4 / 3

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
  const who = at.length / 3, joint = new Uint16Array(who * 4), weight = new Float32Array(who * 4)
  for (let i = 0; i < who; i++) {
    const x = at[i * 3]!, far = Math.min(Math.abs(x), 1) * JOINTS, k = Math.min(JOINTS - 1, Math.floor(far)), bone = (n: number) => n && x < 0 ? n + JOINTS : n
    joint.set([bone(k), bone(k + 1)], i * 4)
    weight.set([1 - far + k, far - k], i * 4)
  }
  g.setAttribute('skinIndex', new T.BufferAttribute(joint, 4))
  g.setAttribute('skinWeight', new T.BufferAttribute(weight, 4))
  return g
}

function flying(geometry: T.BufferGeometry, material: T.Material) {
  const mesh = new T.SkinnedMesh(geometry, material), bones = Array.from({ length: JOINTS * 2 + 1 }, () => new T.Bone()), tracks: T.KeyframeTrack[] = [], n = 24
  const times = Array.from({ length: n + 1 }, (_, f) => f / n * BEAT), turn = new T.Quaternion(), up = new T.Vector3(0, 0, 1)
  const lift = (a: number, t: number) => Math.sin(t - a * 1.5) * a ** 1.6 * 0.42
  bones.forEach((bone, i) => {
    const side = i > JOINTS ? -1 : 1, a = (i > JOINTS ? i - JOINTS : i) / JOINTS, at: number[] = [], lean: number[] = []
    bone.name = 'wing' + i
    bone.position.x = side * a
    mesh.add(bone)
    for (const time of times) {
      const t = time / BEAT * 2 * Math.PI
      at.push(side * a * (1 - 0.12 * a * a), lift(a, t), Math.cos(t - a * 1.5) * a * a * 0.07)
      lean.push(...turn.setFromAxisAngle(up, a && side * Math.atan((lift(a + 0.01, t) - lift(a - 0.01, t)) / 0.02)).toArray())
    }
    tracks.push(new T.VectorKeyframeTrack(bone.name + '.position', times, at), new T.QuaternionKeyframeTrack(bone.name + '.quaternion', times, lean))
  })
  mesh.receiveShadow = true
  mesh.updateMatrixWorld(true)
  mesh.bind(new T.Skeleton(bones))
  return { root: mesh, clips: [new T.AnimationClip('fly', BEAT, tracks)] }
}

export class Manta {
  private crowd: Crowd
  private stop: () => void
  private geometry = shape()
  private material = new T.MeshStandardNodeMaterial({ side: T.DoubleSide, roughness: 0.55 })

  constructor(live: Live, o: { count: number; low: [number, number, number]; high: [number, number, number]; size?: number }) {
    const { material } = this, a = positionGeometry.x.abs()
    material.name = 'manta'
    const top = varying(positionGeometry.y), z = varying(positionGeometry.z), x = varying(a), tint = (c: number) => uniform(new T.Color(c)) as unknown as T.Node<'vec3'>
    const patch = smoothstep(0.05, 0.12, z).mul(smoothstep(0.3, 0.2, z)).mul(smoothstep(0.34, 0.2, x)).mul(smoothstep(0.03, 0.1, x))
    material.colorNode = mix(tint(0xe4e9ea), mix(tint(0x18222b), tint(0xb9c3c6), patch), smoothstep(-0.004, 0.004, top))
    const [low, high] = [new T.Vector3(...o.low), new T.Vector3(...o.high)], mid = low.clone().add(high).multiplyScalar(0.5), span = high.clone().sub(low)
    const members: Member[] = Array.from({ length: o.count }, (_, i) => ({ matrix: new T.Matrix4(), phase: i * 0.3, speed: 1 + 0.13 * (i % 3) }))
    const path = (i: number, t: number, out: T.Vector3) => out.set(mid.x + span.x * 0.42 * Math.sin(t * 0.055 + i * 2.4), mid.y + span.y * 0.34 * Math.sin(t * 0.09 + i * 1.7), mid.z + span.z * 0.42 * Math.cos(t * 0.067 + i * 3.1))
    const at = new T.Object3D(), next = new T.Vector3(), side = new T.Vector3()
    this.stop = live.every((_, t) => {
      members.forEach((m, i) => {
        path(i, t, at.position)
        path(i, t + 0.6, next)
        path(i, t + 2.4, side)
        at.lookAt(next)
        const bend = next.sub(at.position).normalize().cross(side.sub(at.position).normalize()).y
        at.rotateZ(T.MathUtils.clamp(-bend * 1.6, -0.7, 0.7))
        at.scale.setScalar((o.size ?? 1.7) * (0.85 + 0.3 * ((i * 0.618) % 1)))
        at.updateMatrix()
        m.matrix.copy(at.matrix)
      })
      return live.playing && live.alive
    }, 69)
    this.crowd = new Crowd(live, flying(this.geometry, material), members)
    void this.crowd.build()
  }

  dispose() {
    this.stop()
    this.crowd.dispose()
    this.geometry.dispose()
    this.material.dispose()
  }
}
