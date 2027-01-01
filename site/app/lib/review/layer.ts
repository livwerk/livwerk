import * as THREE from 'three'
import { activeView } from '~/lib/viewer/active'
import type { Part } from './metrics'

export interface Tint {
  part: Part
  color: string
  old?: boolean
}

export function draw(tints: Tint[], xray: boolean) {
  const view = activeView.value
  if (!view || !tints.length) return
  const group = new THREE.Group()
  group.name = 'Review highlights'
  group.renderOrder = 9
  const palette = new Map<string, THREE.MeshBasicMaterial>()
  const instances: THREE.InstancedMesh[] = []
  for (const { part, color, old } of tints) {
    const key = color + (old ? '-old' : '')
    let mat = palette.get(key)
    if (!mat) {
      mat = new THREE.MeshBasicMaterial({
        color, side: THREE.DoubleSide, depthWrite: false, depthTest: !(old || xray),
        transparent: true, opacity: old ? 0.36 : 0.78, toneMapped: false, wireframe: !!old,
        polygonOffset: true, polygonOffsetFactor: -3, polygonOffsetUnits: -3,
      })
      palette.set(key, mat)
    }
    for (const o of part.meshes) {
      let copy: THREE.Mesh
      if (o instanceof THREE.InstancedMesh) {
        const mesh = new THREE.InstancedMesh(o.geometry, mat, o.count)
        mesh.instanceMatrix.copy(o.instanceMatrix)
        instances.push(mesh)
        copy = mesh
      } else if (o instanceof THREE.SkinnedMesh) {
        const skin = new THREE.SkinnedMesh(o.geometry, mat)
        skin.bindMode = o.bindMode
        skin.bind(o.skeleton, o.bindMatrix)
        copy = skin
      } else copy = new THREE.Mesh(o.geometry, mat)
      copy.morphTargetInfluences = o.morphTargetInfluences
      copy.matrixAutoUpdate = false
      copy.matrix.copy(o.matrixWorld)
      copy.frustumCulled = false
      copy.raycast = () => {}
      copy.renderOrder = old ? 11 : 10
      group.add(copy)
    }
  }
  view.scene.add(group)
  view.touch()
  return () => {
    group.removeFromParent()
    palette.forEach(m => m.dispose())
    instances.forEach(m => m.dispose())
    view.touch()
  }
}

export function frame(parts: Part[]) {
  const view = activeView.value
  if (!view) return
  const box = new THREE.Box3()
  for (const p of parts) box.union(p.box)
  if (box.isEmpty()) return
  const { camera, controls } = view
  const axis = camera.position.clone().sub(controls.target).normalize()
  const distance = box.getSize(new THREE.Vector3()).length() * 0.56 / (Math.tan(camera.fov * Math.PI / 360) * Math.min(1, camera.aspect))
  box.getCenter(controls.target)
  camera.position.copy(controls.target).addScaledVector(axis, distance)
  controls.update()
  view.touch()
}
