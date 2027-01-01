import { MeshoptDecoder } from 'three/examples/jsm/libs/meshopt_decoder.module.js'

interface View { buffer: number; byteOffset?: number; byteLength: number; byteStride?: number; extensions?: { EXT_meshopt_compression?: { buffer: number; byteOffset?: number; byteLength: number; byteStride: number; count: number; mode: string; filter?: string } } }
interface Accessor { bufferView: number; byteOffset?: number; componentType: number; count: number; type: string; normalized?: boolean }
interface Texture { source?: number; extensions?: Record<string, { source: number }> }
export interface TextureRef { index: number; scale?: number; texCoord?: number }
export interface MaterialDef {
  name?: string
  doubleSided?: boolean
  alphaMode?: 'OPAQUE' | 'MASK' | 'BLEND'
  alphaCutoff?: number
  emissiveFactor?: number[]
  emissiveTexture?: TextureRef
  normalTexture?: TextureRef
  occlusionTexture?: TextureRef
  pbrMetallicRoughness?: { baseColorFactor?: number[]; metallicFactor?: number; roughnessFactor?: number; baseColorTexture?: TextureRef; metallicRoughnessTexture?: TextureRef }
  extensions?: Record<string, Record<string, number | number[]>>
}
export interface Primitive { attributes: Record<string, number>; indices: number; material: number }
interface Mesh { name: string; primitives: Primitive[]; extras?: { livwerk?: { file?: string } } }
export interface MoveDef { mesh: number; of: string; at: number[]; axis: number[]; range: [number, number]; slide: boolean }
export interface Lod { mesh: number; err: number }
interface GltfNode {
  name: string
  mesh: number
  translation?: number[]
  rotation?: number[]
  scale?: number[]
  matrix?: number[]
  extras?: { livwerk?: { part: string; kind?: string; unit?: number; mid?: number[]; lods?: Lod[]; moves?: MoveDef[] } }
  extensions?: { EXT_mesh_gpu_instancing?: { attributes: Record<string, number> } }
}
export interface Doc {
  nodes: GltfNode[]
  meshes: Mesh[]
  materials: MaterialDef[]
  accessors: Accessor[]
  bufferViews: View[]
  buffers: { uri?: string; byteLength: number }[]
  textures?: Texture[]
  images?: { uri: string }[]
}

export interface Numbers { array: Int8Array | Uint8Array | Int16Array | Uint16Array | Uint32Array | Float32Array; size: number; count: number; normalized: boolean }

const KINDS = { 5120: Int8Array, 5121: Uint8Array, 5122: Int16Array, 5123: Uint16Array, 5125: Uint32Array, 5126: Float32Array } as const
const WIDE: Record<string, number> = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4, MAT4: 16 }

let working = false
export async function ready() {
  await MeshoptDecoder.ready
  if (!working) MeshoptDecoder.useWorkers(2)
  working = true
}

export function open(data: ArrayBuffer): { doc: Doc; bin: Uint8Array } {
  const head = new DataView(data)
  if (head.getUint32(0, true) !== 0x46546c67) throw new Error('A world tile must be a GLB file')
  const text = head.getUint32(12, true)
  const doc = JSON.parse(new TextDecoder().decode(new Uint8Array(data, 20, text))) as Doc
  return { doc, bin: new Uint8Array(data, 28 + text) }
}

export type Bytes = (buffer: number) => Uint8Array

async function view(doc: Doc, id: number, bytes: Bytes) {
  const v = doc.bufferViews[id]!, packed = v.extensions?.EXT_meshopt_compression
  if (!packed) return { data: bytes(v.buffer).subarray(v.byteOffset ?? 0, (v.byteOffset ?? 0) + v.byteLength), stride: v.byteStride ?? 0 }
  const from = packed.byteOffset ?? 0
  const data = await MeshoptDecoder.decodeGltfBufferAsync(packed.count, packed.byteStride, bytes(packed.buffer).subarray(from, from + packed.byteLength), packed.mode, packed.filter)
  return { data, stride: packed.byteStride }
}

export async function numbers(doc: Doc, id: number, bytes: Bytes): Promise<Numbers> {
  const a = doc.accessors[id]!, Kind = KINDS[a.componentType as keyof typeof KINDS], own = WIDE[a.type]!
  const { data, stride } = await view(doc, a.bufferView, bytes), each = Kind.BYTES_PER_ELEMENT
  const index = a.type === 'SCALAR', size = index || !stride ? own : stride / each
  const start = a.byteOffset ?? 0, length = a.count * size
  const held = data.slice(start, start + length * each)
  return { array: new Kind(held.buffer, held.byteOffset, length), size, count: a.count, normalized: !!a.normalized }
}

export const imageOf = (doc: Doc, ref: TextureRef) => {
  const t = doc.textures![ref.index]!
  return doc.images![Object.values(t.extensions ?? {})[0]?.source ?? t.source!]!.uri.replace('../', '')
}
