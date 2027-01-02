type Index = Record<string, number>
interface Part {
  scenes: { nodes: number[] }[]
  nodes: { mesh?: number; children?: number[]; extensions?: { EXT_mesh_gpu_instancing?: { attributes: Index } } }[]
  meshes: { primitives: { attributes: Index; indices: number; material: number }[] }[]
  accessors: { bufferView: number }[]
  bufferViews: { byteOffset: number }[]
  materials: unknown[]
  images?: unknown[]
  samplers?: unknown[]
  textures?: unknown[]
  extensionsUsed?: string[]
  extensionsRequired?: string[]
}

const decode = new TextDecoder()
const encode = new TextEncoder()

function shift(refs: Index | undefined, offset: number) {
  if (refs && offset) for (const key of Object.keys(refs)) refs[key] = refs[key]! + offset
}

export function join(parts: ArrayBuffer[], view?: unknown) {
  if (parts.length === 1) return parts[0]!
  const roots: number[] = []
  const doc: Part = { scenes: [{ nodes: roots }], nodes: [], meshes: [], materials: [], accessors: [], bufferViews: [] }
  const used = new Set<string>(), required = new Set<string>()
  let length = 0
  const bins = parts.map((buffer) => {
    const size = new DataView(buffer).getUint32(12, true)
    const part = JSON.parse(decode.decode(new Uint8Array(buffer, 20, size))) as Part
    const bin = new Uint8Array(buffer, 28 + size)
    if (part.images) {
      if (length) throw new Error('Unexpected texture batch')
      doc.images = part.images
      doc.samplers = part.samplers
      doc.textures = part.textures
    }
    for (const name of part.extensionsUsed ?? []) used.add(name)
    for (const name of part.extensionsRequired ?? []) required.add(name)
    for (const id of part.scenes[0]!.nodes) roots.push(id + doc.nodes.length)
    const base = doc.nodes.length
    for (const node of part.nodes) {
      if (node.mesh !== undefined) node.mesh += doc.meshes.length
      if (node.children) node.children = node.children.map(n => n + base)
      shift(node.extensions?.EXT_mesh_gpu_instancing?.attributes, doc.accessors.length)
      doc.nodes.push(node)
    }
    for (const mesh of part.meshes) {
      for (const p of mesh.primitives) {
        p.material += doc.materials.length
        p.indices += doc.accessors.length
        shift(p.attributes, doc.accessors.length)
      }
      doc.meshes.push(mesh)
    }
    for (const mat of part.materials) doc.materials.push(mat)
    for (const a of part.accessors) {
      a.bufferView += doc.bufferViews.length
      doc.accessors.push(a)
    }
    for (const v of part.bufferViews) {
      v.byteOffset += length
      doc.bufferViews.push(v)
    }
    length += bin.length
    return bin
  })
  if (used.size) doc.extensionsUsed = [...used]
  if (required.size) doc.extensionsRequired = [...required]
  const text = encode.encode(JSON.stringify({ asset: { version: '2.0', generator: 'Livwerk', extras: { livwerk: { view } } }, scene: 0, ...doc, buffers: [{ byteLength: length }] }))
  const padded = Math.ceil(text.length / 4) * 4
  const bytes = new Uint8Array(28 + padded + length)
  const head = new DataView(bytes.buffer)
  head.setUint32(0, 0x46546c67, true)
  head.setUint32(4, 2, true)
  head.setUint32(8, bytes.length, true)
  head.setUint32(12, padded, true)
  head.setUint32(16, 0x4e4f534a, true)
  bytes.set(text, 20)
  bytes.fill(32, 20 + text.length, 20 + padded)
  head.setUint32(20 + padded, length, true)
  head.setUint32(24 + padded, 0x004e4942, true)
  let at = padded + 28
  for (const bin of bins) {
    bytes.set(bin, at)
    at += bin.length
  }
  return bytes.buffer
}
