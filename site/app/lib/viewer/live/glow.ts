import * as T from 'three'
import type { Lamp, Triple } from './setting'

const MOST = 8, FAINT = 0.02

export function lampsIn(root: T.Object3D): Lamp[] {
  const all: (Lamp & { at: Triple })[] = [], box = new T.Box3(), size = new T.Vector3(), mid = new T.Vector3()
  root.updateMatrixWorld(true)
  root.traverse(o => {
    if (!(o instanceof T.Mesh) || Array.isArray(o.material)) return
    const m = o.material as T.MeshStandardMaterial, color = m.emissive?.clone().multiplyScalar(m.emissiveIntensity), top = color ? Math.max(color.r, color.g, color.b) : 0
    if (top <= 0) return
    box.setFromObject(o).getSize(size)
    const area = Math.PI * (size.x * size.y + size.y * size.z + size.x * size.z) / 3, power = top * area / 4
    if (power < FAINT || size.length() > 3) return
    all.push({ at: box.getCenter(mid).toArray() as Triple, color: color.multiplyScalar(1 / top).getHex(), power, reach: 14 })
  })
  return all.sort((a, b) => b.power - a.power).slice(0, MOST)
}
