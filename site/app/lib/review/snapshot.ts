import * as THREE from 'three'
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js'
import { MeshoptDecoder } from 'three/examples/jsm/libs/meshopt_decoder.module.js'
import type { ForgeReport, RunResult } from '~/forge'
import type { Project } from '~/lib/project'
import { freeModel, readModel } from '~/lib/viewer/model'
import { measure, type Part } from './metrics'

export interface Paint {
  name: string
  color: string
  key: string
  images: Uint8Array[]
}

export interface Snapshot {
  report: ForgeReport
  parts: Map<string, Part>
  paints: Map<string, Paint>
  triangles: number
  bytes: number
  dispose: () => void
}

interface Document {
  materials?: { name?: string; pbrMetallicRoughness?: { baseColorFactor?: number[] } }[]
  textures?: unknown[]
  images?: { bufferView?: number; mimeType?: string; uri?: string }[]
  samplers?: unknown[]
  bufferViews?: { byteOffset?: number; byteLength: number }[]
}

function readPaints(doc: Document, data: ArrayBuffer, paints: Map<string, Paint>) {
  const offset = 28 + new DataView(data).getUint32(12, true)
  const images = doc.images?.map(image => {
    const block = image.bufferView == null ? undefined : doc.bufferViews?.[image.bufferView]
    return block ? new Uint8Array(data, offset + (block.byteOffset ?? 0), block.byteLength) : null
  })
  doc.materials = doc.materials?.map((spec, i) => {
    const label = 'paint-' + i
    const used: Uint8Array[] = []
    function texture(key: string, value: unknown) {
      if (typeof value !== 'number') return value
      if (key === 'sampler') return doc.samplers?.[value] ?? value
      if (key !== 'source') return value
      const bytes = images?.[value]
      if (bytes) used.push(bytes)
      const image = doc.images?.[value]
      return [image?.mimeType, image?.uri, bytes?.byteLength]
    }
    const key = JSON.stringify(spec, (key, value) => {
      if (key.endsWith('Texture') && typeof value?.index === 'number') {
        return { ...value, index: JSON.stringify(doc.textures?.[value.index], texture) }
      }
      return value
    })
    const rgb = spec.pbrMetallicRoughness?.baseColorFactor ?? [1, 1, 1]
    paints.set(label, { name: spec.name ?? 'Default', key, images: used, color: '#' + new THREE.Color().fromArray(rgb).getHexString() })
    return { name: label }
  })
}

export async function snapshot(data: ArrayBuffer | null, report: ForgeReport): Promise<Snapshot> {
  const paints = new Map<string, Paint>()
  if (!data) {
    if (report.tris) throw new Error('No model was exported.')
    return { report, parts: new Map(), paints, bytes: 0, triangles: 0, dispose: () => {} }
  }
  const loader = new GLTFLoader().setMeshoptDecoder(MeshoptDecoder)
  loader.register(parser => {
    readPaints(parser.json, data, paints)
    return { name: 'LivwerkReview' }
  })
  const model = await readModel(loader, data)
  try {
    const stats = measure(model, report)
    if (report.tris && !stats.parts.size) throw new Error('No comparable geometry found.')
    return { ...stats, paints, report, dispose: () => freeModel(model) }
  } catch (error) {
    freeModel(model)
    throw error
  }
}

export async function build(project: Project, signal: AbortSignal): Promise<RunResult & { report: ForgeReport }> {
  const { createForge } = await import('~/forge')
  signal.throwIfAborted()
  const runtime = createForge()
  const stop = () => runtime.stop()
  signal.addEventListener('abort', stop)
  try {
    const result = await runtime.run({ files: project.files, entry: project.entry, vars: project.vars, check: true })
    signal.throwIfAborted()
    if (!result.ok || !result.report) throw new Error(result.error?.message || 'No report returned.')
    return { ...result, report: result.report }
  } finally {
    signal.removeEventListener('abort', stop)
    runtime.dispose()
  }
}
