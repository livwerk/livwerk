import * as T from 'three/webgpu'
import { Fn, attribute, normalGeometry, normalLocal, positionGeometry, select, sin, step, uniform, vec3, vec4 } from 'three/tsl'
import { grain } from '../live/shadow'

type Float = T.Node<'float'>
const noise = grain(), a = attribute<'vec4'>('rowA', 'vec4'), b = attribute<'vec4'>('rowB', 'vec4'), c = attribute<'vec4'>('rowC', 'vec4')
export const wind = uniform(new T.Vector4(1, 0, 0, 0))
const own = uniform(1).onObjectUpdate(({ object }) => object?.userData.fade ?? 1)
const shown = (f: Float) => select(f.greaterThanEqual(0), noise.lessThan(f), noise.greaterThanEqual(f.negate()))

export const tileMask = shown(own), copyMask = shown(attribute<'float'>('fade', 'float'))
export const position = Fn(() => {
  const p = vec4(positionGeometry, 1), at = vec3(a.dot(p), b.dot(p), c.dot(p)), tall = attribute<'float'>('sway', 'float')
  const up = at.y.sub(b.w).div(tall.max(0.01)).add(0.5).clamp(0, 1), phase = a.w.mul(0.13).add(c.w.mul(0.17)), t = wind.w
  const gust = sin(a.w.mul(wind.x).add(c.w.mul(wind.y)).mul(0.045).sub(t.mul(0.55))).mul(0.5).add(0.6), swing = sin(t.mul(1.3).add(phase)).mul(0.5).add(0.6)
  const flutter = sin(t.mul(4.1).add(at.x.mul(2.3)).add(at.z.mul(1.9)).add(at.y.mul(1.7))).mul(0.011)
  const push = up.mul(up).mul(tall).mul(0.011).mul(gust.mul(swing)).add(flutter.mul(up).mul(gust)).mul(wind.z).mul(step(0.01, tall))
  return at.add(vec3(wind.x, 0, wind.y).mul(push))
})() as unknown as T.Node<'vec3'>
const normal = Fn(() => {
  const size = vec3(vec3(a.x, b.x, c.x).lengthSq(), vec3(a.y, b.y, c.y).lengthSq(), vec3(a.z, b.z, c.z).lengthSq()), n = normalGeometry.div(size)
  return vec3(a.xyz.dot(n), b.xyz.dot(n), c.xyz.dot(n)).normalize()
})() as unknown as T.Node<'vec3'>

export class PlacedStandard extends T.MeshStandardNodeMaterial {
  static override get type() { return 'PlacedStandard' }
  override setupPosition(builder: T.NodeBuilder) {
    normalLocal.assign(normal)
    return super.setupPosition(builder)
  }
}

export class PlacedCoat extends T.MeshPhysicalNodeMaterial {
  static override get type() { return 'PlacedCoat' }
  override setupPosition(builder: T.NodeBuilder) {
    normalLocal.assign(normal)
    return super.setupPosition(builder)
  }
}

export const WIDE = 16

export const places = (room: number) => new T.InstancedInterleavedBuffer(new Float32Array(room * WIDE), WIDE).setUsage(T.DynamicDrawUsage) as T.InstancedInterleavedBuffer

export function instanced(g: T.BufferGeometry, data: T.InstancedInterleavedBuffer) {
  const out = new T.InstancedBufferGeometry()
  out.index = g.index
  for (const [name, at] of Object.entries(g.attributes)) if (!name.startsWith('row') && name !== 'fade' && name !== 'sway') out.setAttribute(name, at)
  ;['rowA', 'rowB', 'rowC'].forEach((name, i) => out.setAttribute(name, new T.InterleavedBufferAttribute(data, 4, i * 4)))
  out.setAttribute('fade', new T.InterleavedBufferAttribute(data, 1, 12))
  out.setAttribute('sway', new T.InterleavedBufferAttribute(data, 1, 13))
  out.instanceCount = 0
  return out
}
