import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js'
import * as THREE from 'three'
import { type Model, readModel, release, resources } from './model'

const owner = (name = '') => name.split('.')[0]!

export async function graft(model: Model, data: ArrayBuffer, current: () => boolean) {
  const next = await readModel(new GLTFLoader(), data)
  if (!current()) return release(resources(next))
  const fresh = new Set([...next.parts.keys()].map(owner))
  const gone = model.root.children.filter((o) => fresh.has(owner(model.names.get(o))))
  const dead = resources({ ...model, root: new THREE.Group() })
  for (const o of gone) {
    resources({ ...model, root: o as THREE.Group }, dead)
    o.traverse((child) => model.names.delete(child))
    o.removeFromParent()
  }
  for (const name of [...model.parts.keys()]) if (fresh.has(owner(name))) model.parts.delete(name)
  for (const o of [...next.root.children]) model.root.add(o)
  for (const [o, name] of next.names) model.names.set(o, name)
  for (const [name, list] of next.parts) model.parts.set(name, list)
  model.root.updateMatrixWorld(true)
  release(dead, resources(model))
}
