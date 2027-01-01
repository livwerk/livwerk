import * as T from 'three/webgpu'
import { MeshSurfaceSampler } from 'three/examples/jsm/math/MeshSurfaceSampler.js'
import { GaussianSplatPLYLoader } from 'three/examples/jsm/loaders/GaussianSplatPLYLoader.js'
import { SPLATLoader } from 'three/examples/jsm/loaders/SPLATLoader.js'
import { GaussianSplat } from 'three/examples/jsm/objects/GaussianSplat.js'

export function readSplats(data: ArrayBuffer) {
  const head = new TextDecoder().decode(new Uint8Array(data, 0, Math.min(4, data.byteLength)))
  const shape = (head.startsWith('ply') ? new GaussianSplatPLYLoader() : new SPLATLoader()).parse(data) as unknown as T.BufferGeometry
  return new GaussianSplat(shape)
}

export function splatsOf(root: T.Object3D, count: number) {
  const meshes: { mesh: T.Mesh; area: number }[] = [], a = new T.Vector3(), b = new T.Vector3(), c = new T.Vector3()
  root.updateMatrixWorld(true)
  root.traverse(o => {
    if (!(o instanceof T.Mesh) || o instanceof T.InstancedMesh || Array.isArray(o.material)) return
    const p = o.geometry.attributes.position!, index = o.geometry.index, n = index?.count ?? p.count
    let area = 0
    for (let i = 0; i < n; i += 3) {
      const at = (v: T.Vector3, k: number) => v.fromBufferAttribute(p, index ? index.getX(i + k) : i + k).applyMatrix4(o.matrixWorld)
      area += at(b, 1).sub(at(a, 0)).cross(at(c, 2).sub(a)).length() / 2
    }
    if (area) meshes.push({ mesh: o, area })
  })
  const total = meshes.reduce((n, m) => n + m.area, 0), size = Math.sqrt(total / count) * 0.75
  const place: number[] = [], spread: number[] = [], paint: number[] = [], spot = new T.Vector3(), n = new T.Vector3(), color = new T.Color(), tint = new T.Color()
  const light = new T.Vector3(-0.5, 0.7, 0.5).normalize()
  for (const { mesh, area } of meshes) {
    const sampler = new MeshSurfaceSampler(mesh).build(), turn = new T.Matrix3().getNormalMatrix(mesh.matrixWorld)
    for (let i = Math.round(area / total * count); i > 0; i--) {
      sampler.sample(spot, n, tint.set(1, 1, 1))
      spot.applyMatrix4(mesh.matrixWorld)
      n.applyMatrix3(turn).normalize()
      const s = size * (0.7 + Math.random() * 0.6), flat = s * s, thin = flat * 0.02
      place.push(spot.x, spot.y, spot.z)
      const k = (i: number, j: number) => (i === j ? flat : 0) - (flat - thin) * n.getComponent(i) * n.getComponent(j)
      spread.push(k(0, 0), k(0, 1), k(0, 2), k(1, 1), k(1, 2), k(2, 2))
      color.copy((mesh.material as T.MeshStandardMaterial).color ?? tint).multiply(tint).multiplyScalar(0.4 + 0.75 * Math.max(0, n.dot(light))).convertLinearToSRGB()
      paint.push(...[color.r, color.g, color.b].map(v => Math.min(255, Math.round(v * 255))), 245)
    }
  }
  const shape = new T.BufferGeometry()
  shape.setAttribute('position', new T.BufferAttribute(new Float32Array(place), 3))
  shape.setAttribute('covariance', new T.BufferAttribute(new Float32Array(spread), 6))
  shape.setAttribute('color', new T.BufferAttribute(new Uint8ClampedArray(paint), 4, true))
  return new GaussianSplat(shape)
}
