import * as T from 'three/webgpu'
import { type Batch, type Copies, ROW } from './copies'
import type { Node } from './format'
import { type Doc, numbers, open } from './glb'
import type { Library } from './library'

export interface Made {
  root: T.Group
  batches: Batch[]
  ground: T.Mesh[]
  parts: T.Mesh[]
}

const matrix = new T.Matrix4(), at = new T.Vector3(), turn = new T.Quaternion(), size = new T.Vector3()

async function copies(doc: Doc, node: Doc['nodes'][number], bytes: (b: number) => Uint8Array) {
  const own = node.extensions?.EXT_mesh_gpu_instancing?.attributes, unit = node.extras!.livwerk!.unit ?? 1
  const read = async (id: number | undefined) => (id === undefined ? null : (await numbers(doc, id, bytes)).array)
  const [t, r, s] = own ? await Promise.all([read(own.TRANSLATION), read(own.ROTATION), read(own.SCALE)]) : [node.translation ?? [0, 0, 0], node.rotation ?? null, node.scale ?? null]
  const count = t!.length / 3, rows = new Float32Array(count * ROW)
  for (let n = 0; n < count; n++) {
    at.fromArray(t!, n * 3)
    if (r) turn.fromArray(r, n * 4)
    else turn.identity()
    if (s) size.fromArray(s, n * 3)
    else size.setScalar(1)
    matrix.compose(at, turn, size).toArray(rows, n * ROW)
    rows[n * ROW + 16] = size.y / unit
  }
  return { count, rows }
}

export async function make(node: Node, data: ArrayBuffer, library: Library, crowd: Copies, fade: () => number): Promise<Made> {
  if (!data.byteLength) return { root: new T.Group(), batches: [], ground: [], parts: [] }
  const { doc, bin } = open(data), bytes = (b: number) => {
    if (b) throw new Error('Tile data refers to a shared file')
    return bin
  }
  const root = new T.Group(), from = new T.Vector3(...node.info.origin), b = node.info.box
  const box = new T.Box3(new T.Vector3(b[0], b[1], b[2]), new T.Vector3(b[3], b[4], b[5]))
  const made: Made = { root, batches: [], ground: [], parts: [] }
  root.name = 'tile ' + node.key
  root.position.copy(from)
  await Promise.all(doc.nodes.map(async n => {
    const own = n.extras?.livwerk
    if (own?.part === 'move') return
    if (own?.kind && own.lods) {
      const { count, rows } = await copies(doc, n, bytes)
      const fixed = own.lods.length > 1 || node.level === 0 ? -1 : crowd.level(own.kind, doc, own.lods[0]!.mesh)
      crowd.learn(own.kind, doc, { ...own, lods: own.lods })
      made.batches.push({ kind: own.kind, count, rows, fixed, from, fade, box, node })
      return
    }
    await Promise.all(doc.meshes[n.mesh]!.primitives.map(async p => {
      const [g, m] = await Promise.all([library.geometry(doc, p, bytes), library.material(doc, p.material, own?.part === 'ground' ? 'ground' : 'tile')])
      const mesh = new T.Mesh(g, m)
      if (n.translation) mesh.position.fromArray(n.translation)
      if (n.rotation) mesh.quaternion.fromArray(n.rotation)
      if (n.scale) mesh.scale.fromArray(n.scale)
      mesh.receiveShadow = true
      mesh.castShadow = node.level < 2
      mesh.matrixAutoUpdate = false
      mesh.updateMatrix()
      made.parts.push(mesh)
      if (own?.part === 'ground') made.ground.push(mesh)
      root.add(mesh)
    }))
  }))
  return made
}

export function free(made: Made, library: Library) {
  for (const m of made.parts) {
    m.geometry.dispose()
    library.leave(m.material as T.Material)
  }
}
