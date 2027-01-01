import * as T from 'three'
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js'
import { MeshoptDecoder } from 'three/examples/jsm/libs/meshopt_decoder.module.js'
import type { activeView } from '~/lib/viewer/active'
import { readModel, freeModel, type Model } from '~/lib/viewer/model'
import type { Trace } from './trace'
import type { ForgeReport } from '~/forge/types'

export type View = NonNullable<typeof activeView.value>

function meshes(model: Model, id: string) {
  const result: T.Mesh[] = []
  for (const obj of model.parts.get(id) ?? []) obj.traverse(o => { if (o instanceof T.Mesh) result.push(o) })
  return result
}

export function unique(model: Model, id: string) {
  const list = meshes(model, id)
  if (model.parts.get(id)?.length !== 1 || !list.length || list.some(o => o instanceof T.InstancedMesh || o instanceof T.SkinnedMesh || model.names.has(o) && model.names.get(o) !== id)) {
    throw new Error('Select a single static mesh part, not a batch, rig or container.')
  }
  return list
}

export function aligned(a: ForgeReport, b: ForgeReport) {
  const objects = new Map(a.objects.map(o => [o.id, o]))
  return objects.size === a.objects.length && objects.size === b.objects.length && b.objects.every(o => {
    const old = objects.get(o.id)
    return old && old.tris === o.tris && JSON.stringify(old.size) === JSON.stringify(o.size)
  })
}

function near(a: ArrayLike<number>, b: ArrayLike<number>) {
  if (a.length !== b.length) return false
  for (let i = 0; i < a.length; i++) if (Math.abs(a[i]! - b[i]!) > 1e-7) return false
  return true
}

function equal(a: T.Mesh[], b: T.Mesh[]) {
  return a.length === b.length && a.every((o, i) => {
    const next = b[i]!
    if (!near(o.matrixWorld.elements, next.matrixWorld.elements)) return false
    if (o instanceof T.InstancedMesh && (!(next instanceof T.InstancedMesh) || !near(o.instanceMatrix.array, next.instanceMatrix.array))) return false
    const mat = (obj: T.Mesh) => JSON.stringify([obj.material].flat().map(m => {
      const s = m as T.MeshStandardMaterial
      return [s.color, s.roughness, s.metalness, s.opacity, s.emissive, !!s.map]
    }))
    if (mat(o) !== mat(next)) return false
    const ix = o.geometry.index, iy = next.geometry.index
    if (!!ix !== !!iy || ix && !near(ix.array, iy!.array)) return false
    for (const key of ['position', 'color', 'normal']) {
      const x = o.geometry.getAttribute(key), y = next.geometry.getAttribute(key)
      if (!!x !== !!y || x && !near(x.array, y.array)) return false
    }
    return true
  })
}

function hideGlow(view: View, list: T.Mesh[]) {
  const hidden: T.Object3D[] = []
  const geometries = new Set(list.map(o => o.geometry))
  for (const group of view.scene.children) {
    if (group === view.model.root) continue
    group.traverse(o => {
      if (o.visible && o instanceof T.Mesh && o.renderOrder === 5 && geometries.has(o.geometry)) {
        hidden.push(o)
        o.visible = false
      }
    })
  }
  return () => { for (const o of hidden) o.visible = true }
}

export function moving(view: View, target: Trace) {
  const list = unique(view.model, target.id)
  const restore = hideGlow(view, list)
  const layer = new T.Group()
  layer.matrixAutoUpdate = false
  const hidden = list.filter(o => o.visible)
  for (const o of hidden) {
    const twin = new T.Mesh(o.geometry, o.material)
    twin.matrixAutoUpdate = false
    twin.matrix.copy(o.matrixWorld)
    layer.add(twin)
    o.visible = false
  }
  view.scene.add(layer)
  return {
    update(matrix: T.Matrix4) {
      layer.matrix.copy(matrix)
      layer.matrixWorldNeedsUpdate = true
      view.touch()
    },
    dispose() {
      view.scene.remove(layer)
      for (const o of hidden) o.visible = true
      restore()
      view.touch()
    },
  }
}

export async function verifyScene(view: View, glb: ArrayBuffer, report: ForgeReport) {
  const model = await readModel(new GLTFLoader().setMeshoptDecoder(MeshoptDecoder), glb)
  try {
    for (const { id } of report.objects) {
      if (!equal(meshes(view.model, id),meshes(model, id))) throw new Error('Cannot reproduce the displayed scene at ' + id + '. Run a deterministic full scene.')
    }
  } finally { freeModel(model) }
}

export async function compare(view: View, target: Trace, glb: ArrayBuffer, report: ForgeReport) {
  const loader = new GLTFLoader().setMeshoptDecoder(MeshoptDecoder)
  const next = await readModel(loader, glb)
  try {
    const previous = unique(view.model, target.id)
    const current = unique(next, target.id)
    if (equal(previous, current)) throw new Error('No visible change to this part. Check for later overrides or symmetry.')
    const changed: string[] = []
    for (const { id } of report.objects) {
      if (id === target.id) continue
      if (!equal(meshes(view.model, id), meshes(next, id))) changed.push(id)
    }
    let restore: (() => void) | undefined
    const visible = view.model.root.visible
    return {
      changed,
      show() {
        restore = hideGlow(view, previous)
        view.model.root.visible = false
        view.scene.add(next.root)
        view.touch()
      },
      dispose() {
        if (restore) {
          view.scene.remove(next.root)
          view.model.root.visible = visible
          restore()
          view.touch()
        }
        freeModel(next)
      },
    }
  } catch (error) {
    freeModel(next)
    throw error
  }
}
