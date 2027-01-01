import * as THREE from 'three'

export function standing(camera: THREE.PerspectiveCamera, box: THREE.Box3, dir: THREE.Vector3, pad: number) {
  const mid = box.getCenter(new THREE.Vector3())
  const size = box.getSize(new THREE.Vector3())
  const right = new THREE.Vector3().crossVectors(new THREE.Vector3(0, 1, 0), dir).normalize()
  const up = new THREE.Vector3().crossVectors(dir, right)
  const half = (a: THREE.Vector3) => (Math.abs(a.x) * size.x + Math.abs(a.y) * size.y + Math.abs(a.z) * size.z) / 2
  const t = Math.tan(THREE.MathUtils.degToRad(camera.fov / 2))
  const away = Math.max(half(up) / t, half(right) / (t * camera.aspect)) * pad + half(dir)
  return { mid, to: mid.clone().addScaledVector(dir, Math.max(away, 1e-3)) }
}
