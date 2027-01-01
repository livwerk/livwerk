import { Color, Matrix3, Matrix4, Quaternion, Vector3 } from 'three'
import { check, empty, label, maxBytes, maxFaces, maxPoints, type SceneData } from './mesh'

type Row = Record<string, unknown>
function record(x: unknown): Row {
  check(x && typeof x === 'object' && !Array.isArray(x), 'Invalid glTF object.')
  return x as Row
}
function list(x: unknown, limit = 8192): unknown[] {
  if (x === undefined) return []
  check(Array.isArray(x) && x.length <= limit, 'Invalid or excessive glTF collection.')
  return x
}
function uint(x: unknown, limit = maxBytes): number {
  check(typeof x === 'number' && Number.isInteger(x) && x >= 0 && x <= limit, 'Invalid glTF index, offset or count.')
  return x
}
function numbers(x: unknown, length: number) {
  check(Array.isArray(x) && x.length === length && x.every(Number.isFinite))
  return x as number[]
}
const at = (rows: unknown, i: unknown) => record(list(rows)[uint(i)])

function parse(bytes: ArrayBuffer) {
  const data = new DataView(bytes)
  const word = (i: number) => data.getUint32(i, true)
  let bin: DataView | undefined, text = new Uint8Array(bytes)
  if (word(0) === 0x46546c67) {
    check(word(4) === 2 && word(8) === bytes.byteLength && word(16) === 0x4e4f534a, 'Expected GLB 2.0.')
    text = new Uint8Array(bytes, 20, word(12))
    const offset = 20 + text.byteLength
    if (offset < bytes.byteLength) {
      check(word(offset + 4) === 0x004e4942)
      bin = new DataView(bytes, offset + 8, word(offset))
    }
  }
  let marks = 0, depth = 0, quoted = false
  for (let i = 0; i < text.length; i++) {
    const c = text[i]
    if (quoted && c === 92) i++
    else if (c === 34) quoted = !quoted
    else if (!quoted) {
      if (c === 91 || c === 123) depth++
      if (c === 93 || c === 125) depth--
      if (c === 44 || c === 58 || c === 91 || c === 123) marks++
      check(depth >= 0 && depth <= 64 && marks <= 400000, 'Excessive or malformed glTF metadata.')
    }
  }
  const doc = record(JSON.parse(new TextDecoder().decode(text)))
  check(record(doc.asset).version === '2.0', 'Expected glTF 2.0.')
  let total = 0
  const buffers = list(doc.buffers, 32).map((row, i) => {
    const { uri, byteLength } = record(row)
    const size = uint(byteLength)
    total += size
    check(total <= maxBytes)
    if (uri === undefined) {
      check(!i && bin && bin.byteLength >= size)
      return bin
    }
    check(typeof uri === 'string' && /^data:application\/(?:octet-stream|gltf-buffer);base64,/i.test(uri), 'External buffers blocked. Export one self-contained GLB instead.')
    const chars = atob(uri.slice(uri.indexOf(',') + 1))
    check(chars.length === size)
    const b = new Uint8Array(size)
    for (let j = 0; j < size; j++) b[j] = chars.charCodeAt(j)
    return new DataView(b.buffer)
  })
  function accessor(id: unknown, types: string[]) {
    const a = at(doc.accessors, id)
    check(!a.sparse && a.bufferView !== undefined, 'Sparse or compressed geometry is not supported.')
    const v = at(doc.bufferViews, a.bufferView)
    check(!v.extensions, 'Use uncompressed geometry without meshopt.')
    const b = buffers[uint(v.buffer)]
    check(b && typeof a.type === 'string' && types.includes(a.type))
    const dims = a.type === 'SCALAR' ? 1 : Number(a.type.at(-1))
    const kind = uint(a.componentType), count = uint(a.count, dims === 1 ? 3 * maxFaces : maxPoints)
    check(count && [5120, 5121, 5122, 5123, 5125, 5126].includes(kind))
    if (dims === 1) check(!a.normalized && [5121, 5123, 5125].includes(kind))
    const bytes = kind <= 5121 ? 1 : kind <= 5123 ? 2 : 4
    const stride = uint(v.byteStride ?? dims * bytes, 252)
    const start = uint(v.byteOffset ?? 0), offset = uint(a.byteOffset ?? 0), length = uint(v.byteLength)
    check(stride >= dims * bytes && offset + (count - 1) * stride + dims * bytes <= length && start + length <= b.byteLength)
    const get = (i: number, k = 0) => {
      const p = start + offset + i * stride + k * bytes
      const value = kind === 5126 ? b.getFloat32(p, true) : kind === 5125 ? b.getUint32(p, true) : kind === 5123 ? b.getUint16(p, true) : kind === 5122 ? b.getInt16(p, true) : kind === 5121 ? b.getUint8(p) : b.getInt8(p)
      check(Number.isFinite(value))
      if (!a.normalized || kind === 5126) return value
      return Math.max(-1, value / (2 ** (bytes * 8 - (kind % 2 ? 0 : 1)) - 1))
    }
    return { count, get, point: (i: number) => new Vector3(get(i), get(i, 1), get(i, 2)) }
  }
  return { doc, accessor }
}

function transform(node: Row) {
  if (node.matrix !== undefined) {
    const m = numbers(node.matrix, 16)
    check(!m[3] && !m[7] && !m[11] && m[15] === 1)
    return new Matrix4().fromArray(m)
  }
  const t = new Vector3().fromArray(numbers(node.translation ?? [0, 0, 0], 3))
  const r = new Quaternion().fromArray(numbers(node.rotation ?? [0, 0, 0, 1], 4)).normalize()
  const s = new Vector3().fromArray(numbers(node.scale ?? [1, 1, 1], 3))
  return new Matrix4().compose(t, r, s)
}

export function gltf(scene: SceneData) {
  const { doc, accessor } = parse(scene.input.bytes)
  if (list(doc.animations).length || list(doc.skins).length) scene.warnings.add('Static base geometry only. Animation and skinning ignored.')
  if (list(doc.images).length) scene.warnings.add('Images ignored. Using material factors only.')
  function primitive(prim: Row, name: string, world: Matrix4) {
    check((prim.mode ?? 4) === 4, 'Export a triangle mesh without lines, fans or strips.')
    check(!record(prim.extensions ?? {}).KHR_draco_mesh_compression, 'Use uncompressed geometry without Draco.')
    if (prim.targets) scene.warnings.add('Morph targets ignored.')
    const attr = record(prim.attributes)
    const points = accessor(attr.POSITION, ['VEC3'])
    const index = prim.indices === undefined ? null : accessor(prim.indices, ['SCALAR'])
    const count = index?.count ?? points.count
    check(count % 3 === 0)
    scene.budget(points.count, count / 3)
    const m = empty(name)
    m.frame = world
    m.mat.color = '#ffffff'
    if (prim.material !== undefined) {
      const mat = at(doc.materials, prim.material)
      const pbr = record(mat.pbrMetallicRoughness ?? {})
      const rgba = numbers(pbr.baseColorFactor ?? [1, 1, 1, 1], 4)
      const [rough, metal] = numbers([pbr.roughnessFactor ?? 1, pbr.metallicFactor ?? 1], 2) as [number, number]
      check([...rgba, rough, metal].every(x => x >= 0 && x <= 1))
      m.mat = { color: '#' + new Color().fromArray(rgba).getHexString(), rough, metal, alpha: mat.alphaMode === 'BLEND' || mat.alphaMode === 'MASK' ? rgba[3]! : 1 }
    }
    m.pos = Array.from({ length: points.count }, (_, i) => points.point(i).applyMatrix4(world))
    if (attr.NORMAL !== undefined) {
      const normals = accessor(attr.NORMAL, ['VEC3']), normal = new Matrix3().getNormalMatrix(world)
      check(normals.count === points.count)
      m.nrm = m.pos.map((_, i) => normals.point(i).applyNormalMatrix(normal))
    }
    if (attr.COLOR_0 !== undefined) {
      const colors = accessor(attr.COLOR_0, ['VEC3', 'VEC4'])
      check(colors.count === points.count)
      m.rgb = m.pos.map((_, i) => colors.point(i).clampScalar(0, 1).toArray())
    }
    const reverse = world.determinant() < 0
    const pick = (i: number) => index ? index.get(i) : i
    for (let i = 0; i < count; i += 3) m.tris.push(pick(i), pick(i + (reverse ? 2 : 1)), pick(i + (reverse ? 1 : 2)))
    scene.add(m)
  }
  function instances(ext: unknown, world: Matrix4) {
    if (ext === undefined) return [world]
    const a = record(record(ext).attributes)
    const t = a.TRANSLATION === undefined ? null : accessor(a.TRANSLATION, ['VEC3'])
    const r = a.ROTATION === undefined ? null : accessor(a.ROTATION, ['VEC4'])
    const s = a.SCALE === undefined ? null : accessor(a.SCALE, ['VEC3'])
    const n = t?.count ?? r?.count ?? s?.count
    check(n && n <= 256 && [t, r, s].every(v => !v || v.count === n), 'Invalid or excessive GPU instances.')
    return Array.from({ length: n }, (_, i) => {
      const q = r ? new Quaternion(r.get(i), r.get(i, 1), r.get(i, 2), r.get(i, 3)).normalize() : new Quaternion()
      const matrix = new Matrix4().compose(t?.point(i) ?? new Vector3(), q, s?.point(i) ?? new Vector3(1, 1, 1))
      return world.clone().multiply(matrix)
    })
  }
  const visited = new Set<number>()
  function visit(id: unknown, parent: Matrix4, depth: number) {
    const i = uint(id), node = at(doc.nodes, i)
    check(!visited.has(i) && depth <= 64 && visited.size < 4096, 'Cyclic or excessive glTF scene graph.')
    visited.add(i)
    const world = parent.clone().multiply(transform(node))
    check(world.elements.every(Number.isFinite))
    if (node.mesh !== undefined) {
      const mesh = at(doc.meshes, node.mesh)
      const transforms = instances(record(node.extensions ?? {}).EXT_mesh_gpu_instancing, world)
      const name = label(node.name) || label(mesh.name)
      for (const p of list(mesh.primitives, 512)) for (const frame of transforms) primitive(record(p), name, frame)
    }
    for (const child of list(node.children)) visit(child, world, depth + 1)
  }
  const roots = list(at(doc.scenes, doc.scene ?? 0).nodes)
  for (const root of roots) visit(root, new Matrix4(), 0)
}
