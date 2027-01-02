import * as THREE from 'three'
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js'
import { KTX2Loader } from 'three/examples/jsm/loaders/KTX2Loader.js'
import { MeshoptDecoder } from 'three/examples/jsm/libs/meshopt_decoder.module.js'
import { weatherIn } from './live/air/read'
import { Operator, interactOf } from './operate'
import { type Tint, readTints } from './player'

export interface Model {
  root: THREE.Group
  box: THREE.Box3
  clips: THREE.AnimationClip[]
  tints?: Tint[]
  names: Map<THREE.Object3D, string>
  parts: Map<string, THREE.Object3D[]>
  operator?: Operator | null
}

let ktx: KTX2Loader | undefined

export function makeLoader(renderer: Parameters<KTX2Loader['detectSupport']>[0]) {
  ktx ??= new KTX2Loader().setTranscoderPath('/vendor/basis/')
  ktx.detectSupport(renderer)
  return new GLTFLoader().setKTX2Loader(ktx).setMeshoptDecoder(MeshoptDecoder)
}

export const imageBytes = new WeakMap<THREE.Texture, Uint8Array>()

function rememberImages(parser: Awaited<ReturnType<GLTFLoader['parseAsync']>>['parser'], data: ArrayBuffer) {
  const doc = parser.json
  if (!doc.images?.length || data.byteLength < 28) return
  const view = new DataView(data)
  if (view.getUint32(0, true) !== 0x46546c67) return
  const bin = 28 + view.getUint32(12, true)
  const images = new Map<number, Uint8Array>()
  for (const [item, entry] of parser.associations) {
    const ref = (entry as { textures?: number }).textures
    if (!(item instanceof THREE.Texture) || ref === undefined) continue
    const spec = doc.textures?.[ref]
    if (!spec || spec.extensions?.EXT_texture_webp || spec.extensions?.EXT_texture_avif) continue
    const index = spec.extensions?.KHR_texture_basisu?.source ?? spec.source
    const block = doc.bufferViews?.[doc.images[index]?.bufferView]
    if (!block || block.buffer !== 0 || block.extensions) continue
    const start = bin + (block.byteOffset ?? 0)
    if (!images.has(index)) images.set(index, new Uint8Array(data.slice(start, start + block.byteLength)))
    imageBytes.set(item, images.get(index)!)
  }
}

function thicken(material: THREE.Material) {
  const { map, alphaTest } = material as THREE.MeshStandardMaterial
  if (!map || !alphaTest || (map as THREE.CompressedTexture).isCompressedTexture) return
  material.onBeforeCompile = (shader) => {
    shader.fragmentShader = shader.fragmentShader.replace('#include <alphatest_fragment>', `{
  vec2 at = vMapUv * vec2(textureSize(map, 0)), x = dFdx(at), y = dFdy(at);
  diffuseColor.a *= 1.0 + log2(max(max(dot(x, x), dot(y, y)), 1.0)) * 0.125;
}
#include <alphatest_fragment>`)
  }
}

export async function readModel(loader: GLTFLoader, data: ArrayBuffer, cache = false): Promise<Model> {
  const gltf = await loader.parseAsync(data, '')
  if (cache) rememberImages(gltf.parser, data)
  const root = gltf.scene as THREE.Group
  const air = (gltf.parser.json.asset?.extras?.livwerk?.view as { air?: object } | undefined)?.air
  if (air) root.userData.livwerk = { ...root.userData.livwerk, air }
  const names = new Map<THREE.Object3D, string>()
  const parts = new Map<string, THREE.Object3D[]>()
  const byNode = new Map<number, THREE.Object3D>()
  const nodes = (gltf.parser.json.nodes ?? []) as { name?: string }[]
  root.traverse((o) => {
    const at = gltf.parser.associations.get(o)?.nodes
    if (at !== undefined) byNode.set(at, o)
    const name = at === undefined ? undefined : nodes[at]?.name
    if (name) {
      names.set(o, name)
      const list = parts.get(name)
      if (list) list.push(o)
      else parts.set(name, [o])
    }
    if (o instanceof THREE.Mesh) {
      materials(o).forEach(thicken)
      const glass = [o.material].flat().some((m) => m.transparent || m.transmission > 0)
      o.castShadow = !glass
      o.receiveShadow = true
    }
  })
  root.updateMatrixWorld(true)
  const interact = interactOf(root)
  const sea = weatherIn(root)?.sea ? parts.get('sea') : undefined
  return { root, box: boxOf(sea ? [...names.keys()].filter(o => !o.children.length && !sea.includes(o)) : [root]), clips: gltf.animations, tints: await readTints(gltf), names, parts, operator: interact && new Operator(interact, byNode, root) }
}

export function boxOf(list: THREE.Object3D[]) {
  const box = new THREE.Box3()
  for (const o of list) box.expandByObject(o)
  return box
}

export type Drawable = THREE.Mesh | THREE.Points | THREE.Line

export function drawable(o: THREE.Object3D): o is Drawable {
  return o instanceof THREE.Mesh || o instanceof THREE.Points || o instanceof THREE.Line
}

export const materials = (o: Drawable): THREE.Material[] => Array.isArray(o.material) ? o.material : [o.material]

type Resource = { dispose(): void }

export function resources(model: Model, seen = new Set<Resource>()) {
  model.root.traverse((o) => {
    if (o instanceof THREE.InstancedMesh) seen.add(o)
    if (o instanceof THREE.SkinnedMesh && o.skeleton) seen.add(o.skeleton)
    if (!drawable(o)) return
    seen.add(o.geometry)
    for (const m of materials(o)) {
      if (seen.has(m)) continue
      seen.add(m)
      for (const v of Object.values(m)) if (v instanceof THREE.Texture) seen.add(v)
    }
  })
  return seen
}

export function release(all: Set<Resource>, live = new Set<Resource>()) {
  const images = new Set<unknown>()
  for (const r of live) if (r instanceof THREE.Texture) images.add(r.image)
  for (const r of all) {
    if (live.has(r)) continue
    r.dispose()
    if (r instanceof THREE.Texture && imageBytes.has(r) && !images.has(r.image) && typeof ImageBitmap !== 'undefined' && r.image instanceof ImageBitmap) {
      images.add(r.image)
      r.image.close()
    }
  }
}

export function freeModel(model: Model) {
  release(resources(model))
}

export function ghost(source: THREE.Object3D, mat: THREE.Material, deep = true) {
  const out = new THREE.Group()
  const add = (o: THREE.Object3D) => {
    if (!(o instanceof THREE.Mesh) || (deep && !o.layers.mask)) return
    let copy: THREE.Mesh
    if (o instanceof THREE.InstancedMesh) {
      const many = new THREE.InstancedMesh(o.geometry, mat, o.count)
      many.instanceMatrix.copy(o.instanceMatrix)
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
    copy.matrix = o.matrixWorld
    copy.frustumCulled = false
    copy.renderOrder = 5
    out.add(copy)
  }
  if (deep) source.traverse(add)
  else add(source)
  return out
}
