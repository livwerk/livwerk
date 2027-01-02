import * as T from 'three/webgpu'
import { Fn, attribute, normalGeometry, normalLocal, positionGeometry, select, uniform, vec3, vec4 } from 'three/tsl'
import { grain } from '../live/shadow'

type Float = T.Node<'float'>
const noise = grain(), a = attribute<'vec4'>('rowA', 'vec4'), b = attribute<'vec4'>('rowB', 'vec4'), c = attribute<'vec4'>('rowC', 'vec4')
const own = uniform(1).onObjectUpdate(({ object }) => object?.userData.fade ?? 1)
const shown = (f: Float) => select(f.greaterThanEqual(0), noise.lessThan(f), noise.greaterThanEqual(f.negate()))

export const tileMask = shown(own), copyMask = shown(attribute<'float'>('fade', 'float'))
export const position = Fn(() => {
  const p = vec4(positionGeometry, 1)
  return vec3(a.dot(p), b.dot(p), c.dot(p))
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
  for (const [name, at] of Object.entries(g.attributes)) if (!name.startsWith('row') && name !== 'fade') out.setAttribute(name, at)
  ;['rowA', 'rowB', 'rowC'].forEach((name, i) => out.setAttribute(name, new T.InterleavedBufferAttribute(data, 4, i * 4)))
  out.setAttribute('fade', new T.InterleavedBufferAttribute(data, 1, 12))
  out.instanceCount = 0
  return out
}
