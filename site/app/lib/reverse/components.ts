import { Box3, Color, Vector3 } from 'three'
import { empty, type MeshData, type SceneData } from './mesh'

export interface Island extends MeshData { closed: boolean }

export function* islands(m: MeshData, scene: SceneData): Generator<Island> {
  const { pos, tris } = m
  const extent = new Box3().setFromPoints(pos).getSize(new Vector3()).length()
  const same = new Map<string, number>()
  const weld = pos.map((p, i) => {
    const key = p.toArray().map(x => Math.round(x * 1e6 / extent)).join(',')
    if (!same.has(key)) same.set(key, i)
    return same.get(key)!
  })
  const parents = Int32Array.from({ length: tris.length / 3 }, (_, i) => i)
  const find = (i: number) => {
    while (parents[i] !== i) {
      parents[i] = parents[parents[i]!]!
      i = parents[i]!
    }
    return i
  }
  const edges = new Map<number, number>()
  const border = new Set<number>()
  for (let i = 0; i < tris.length; i += 3) {
    for (let j = 0; j < 3; j++) {
      const a = weld[tris[i + j]!]!, b = weld[tris[i + (j + 1) % 3]!]!
      const edge = Math.min(a, b) * pos.length + Math.max(a, b)
      const other = edges.get(edge)
      if (a === b) border.add(i / 3)
      else if (other === undefined) edges.set(edge, i / 3)
      else {
        const first = other >= 0 ? other : ~other
        parents[find(i / 3)] = find(first)
        if (other < 0) border.add(first)
        edges.set(edge, ~first)
      }
    }
  }
  for (const face of edges.values()) if (face >= 0) border.add(face)
  const open = new Set(Array.from(border, find))
  const counts = new Map<number, number>()
  for (let i = 0; i < parents.length; i++) counts.set(find(i), (counts.get(find(i)) ?? 0) + 1)
  const keep = new Set([...counts.keys()].sort((a, b) => counts.get(b)! - counts.get(a)!).slice(0, 192))
  if (counts.size > keep.size) scene.warnings.add('Small fragments combined in a residual mesh.')
  const groups = new Map<number, number[]>()
  for (let i = 0; i < parents.length; i++) {
    const key = keep.has(find(i)) ? find(i) : -1
    if (!groups.has(key)) groups.set(key, [])
    groups.get(key)!.push(i)
  }
  for (const [key, faces] of groups) {
    const part: Island = { ...empty(m.name), frame: m.frame, mat: { ...m.mat }, closed: key >= 0 && !open.has(key) }
    const ids = new Map<number, number>()
    for (const f of faces) for (let k = 0; k < 3; k++) {
      const i = tris[3 * f + k]!
      if (!ids.has(i)) {
        ids.set(i, part.pos.length)
        part.pos.push(pos[i]!)
        if (m.rgb) (part.rgb ??= []).push(m.rgb[i]!)
        if (m.nrm) (part.nrm ??= []).push(m.nrm[i]!)
      }
      part.tris.push(ids.get(i)!)
    }
    if (part.rgb) {
      const sample = part.rgb[0]!
      if (part.rgb.every(c => c.every((v, i) => v === sample[i]))) {
        part.mat.color = '#' + new Color(part.mat.color).multiply(new Color().fromArray(sample)).getHexString()
        delete part.rgb
      }
    }
    yield part
  }
}
