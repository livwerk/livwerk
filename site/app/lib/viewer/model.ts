import * as THREE from 'three'
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js'
import { KTX2Loader } from 'three/examples/jsm/loaders/KTX2Loader.js'
import { MeshoptDecoder } from 'three/examples/jsm/libs/meshopt_decoder.module.js'

export interface Model {
  root: THREE.Group
  box: THREE.Box3
  clips: THREE.AnimationClip[]
  names: Map<THREE.Object3D, string>
  parts: Map<string, THREE.Object3D[]>
}

let ktx: KTX2Loader | undefined

export function makeLoader(renderer: THREE.WebGLRenderer) {
  ktx ??= new KTX2Loader().setTranscoderPath('/vendor/basis/')
  ktx.detectSupport(renderer)
  return new GLTFLoader().setKTX2Loader(ktx).setMeshoptDecoder(MeshoptDecoder)
}

export async function readModel(loader: GLTFLoader, data: ArrayBuffer): Promise<Model> {
  const gltf = await loader.parseAsync(data, '')
  const root = gltf.scene as THREE.Group
  const names = new Map<THREE.Object3D, string>()
  const parts = new Map<string, THREE.Object3D[]>()
  const nodes = (gltf.parser.json.nodes ?? []) as { name?: string }[]
  root.traverse((o) => {
    const at = gltf.parser.associations.get(o)?.nodes
    const name = at === undefined ? undefined : nodes[at]?.name
    if (name) {
      names.set(o, name)
      parts.set(name, [...(parts.get(name) ?? []), o])
    }
    if (o instanceof THREE.Mesh) {
      const glass = [o.material].flat().some((m) => m.transparent || m.transmission > 0)
      o.castShadow = !glass
      o.receiveShadow = true
    }
  })
  root.updateMatrixWorld(true)
  return { root, box: boxOf([root]), clips: gltf.animations, names, parts }
}

export function boxOf(list: THREE.Object3D[]) {
  const box = new THREE.Box3()
  for (const o of list) box.expandByObject(o)
  return box
}

export function freeModel(model: Model) {
  const seen = new Set<{ dispose(): void }>()
  model.root.traverse((o) => {
    if (o instanceof THREE.InstancedMesh || o instanceof THREE.SkinnedMesh) seen.add(o as never)
    if (!(o instanceof THREE.Mesh || o instanceof THREE.Points || o instanceof THREE.LineSegments)) return
    seen.add(o.geometry)
    for (const m of [o.material].flat() as THREE.Material[]) {
      seen.add(m)
      for (const v of Object.values(m)) if (v instanceof THREE.Texture) seen.add(v)
    }
  })
  seen.forEach((d) => d.dispose?.())
}

export function ghost(source: THREE.Object3D, mat: THREE.Material) {
  const out = new THREE.Group()
  source.traverse((o) => {
    if (!(o instanceof THREE.Mesh)) return
    let copy: THREE.Mesh
    if (o instanceof THREE.InstancedMesh) {
      const many = new THREE.InstancedMesh(o.geometry, mat, o.count)
      many.instanceMatrix = o.instanceMatrix
      copy = many
    } else if (o instanceof THREE.SkinnedMesh) {
      const skin = new THREE.SkinnedMesh(o.geometry, mat)
      skin.bind(o.skeleton, o.bindMatrix)
      skin.bindMode = o.bindMode
      copy = skin
    } else {
      copy = new THREE.Mesh(o.geometry, mat)
      copy.morphTargetInfluences = o.morphTargetInfluences
    }
    copy.matrixAutoUpdate = false
    copy.matrix.copy(o.matrixWorld)
    copy.frustumCulled = false
    copy.renderOrder = 5
    out.add(copy)
  })
  return out
}
