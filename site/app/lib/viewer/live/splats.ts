import * as T from 'three/webgpu'
import { GaussianSplatPLYLoader } from 'three/examples/jsm/loaders/GaussianSplatPLYLoader.js'
import { SPLATLoader } from 'three/examples/jsm/loaders/SPLATLoader.js'
import { GaussianSplat } from 'three/examples/jsm/objects/GaussianSplat.js'

export type Cloud = ReturnType<typeof readSplats>

export function readSplats(data: ArrayBuffer) {
  const head = new TextDecoder().decode(new Uint8Array(data, 0, Math.min(3, data.byteLength)))
  const shape = (head === 'ply' ? new GaussianSplatPLYLoader() : new SPLATLoader()).parse(data) as unknown as T.BufferGeometry
  const splats = new GaussianSplat(shape), scene = new T.Scene(), box = new T.Box3(), at = shape.attributes.position!, skip = Math.ceil(at.count / 20000)
  scene.background = new T.Color(0x16181b)
  scene.add(splats)
  splats.rotation.x = Math.PI
  for (const k of [0, 1, 2]) {
    const line = Float32Array.from({ length: Math.ceil(at.count / skip) }, (_, i) => at.getComponent(i * skip, k)).sort(), end = (t: number) => line[Math.round((line.length - 1) * t)]!
    box.min.setComponent(k, end(0.03))
    box.max.setComponent(k, end(0.97))
  }
  splats.updateMatrixWorld()
  box.applyMatrix4(splats.matrixWorld)
  return { scene, box, count: at.count, dispose: () => splats.dispose() }
}
