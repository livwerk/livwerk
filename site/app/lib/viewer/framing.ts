import * as THREE from 'three'
import type { Display } from './display'
import type { Model } from './model'

export const sides: Record<string, THREE.Vector3> = {
  home: new THREE.Vector3(0.62, 0.42, 1).normalize(),
  front: new THREE.Vector3(0, 0, 1),
  side: new THREE.Vector3(1, 0, 0),
  top: new THREE.Vector3(0, 1, 0.0001).normalize(),
}

export interface First { live?: boolean; light?: 'studio' | 'dark' | 'day' | 'night'; from?: [number, number, number]; eye?: [number, number, number]; look?: [number, number, number]; lens?: number }

export function standing(camera: THREE.PerspectiveCamera, box: THREE.Box3, dir: THREE.Vector3, pad: number, least = 1e-3) {
  const mid = box.getCenter(new THREE.Vector3())
  const size = box.getSize(new THREE.Vector3())
  const right = new THREE.Vector3().crossVectors(new THREE.Vector3(0, 1, 0), dir).normalize()
  const up = new THREE.Vector3().crossVectors(dir, right)
  const half = (a: THREE.Vector3) => (Math.abs(a.x) * size.x + Math.abs(a.y) * size.y + Math.abs(a.z) * size.z) / 2
  const t = Math.tan(THREE.MathUtils.degToRad(camera.fov / 2))
  const away = Math.max(half(up) / t, half(right) / (t * camera.aspect)) * pad + half(dir)
  return { mid, to: mid.clone().addScaledVector(dir, Math.max(away, least)) }
}

export function picked(model: Model | null | undefined, display: Display | undefined, camera: THREE.Camera, canvas: HTMLCanvasElement, x: number, y: number, known = (_: string) => true) {
  const rect = canvas.getBoundingClientRect()
  if (!model || !rect.width || !rect.height) return ''
  const ray = new THREE.Raycaster()
  ray.layers.enable(1)
  ray.setFromCamera(new THREE.Vector2(2 * (x - rect.left) / rect.width - 1, 1 - 2 * (y - rect.top) / rect.height), camera)
  let first = ''
  for (let o: THREE.Object3D | null | undefined = ray.intersectObject(model.root)[0]?.object ?? display?.pick(ray.ray); o; o = o.parent) {
    const name = model.names.get(o)
    if (!name) continue
    first ||= name
    if (known(name)) return name
  }
  return first
}

export function backdrop(top: string, low: string) {
  const pic = Object.assign(document.createElement('canvas'), { width: 4, height: 256 })
  const ctx = pic.getContext('2d')!
  const fall = ctx.createLinearGradient(0, 0, 0, 256)
  fall.addColorStop(0, top)
  fall.addColorStop(1, low)
  ctx.fillStyle = fall
  ctx.fillRect(0, 0, 4, 256)
  const texture = new THREE.CanvasTexture(pic)
  texture.colorSpace = THREE.SRGBColorSpace
  return texture
}
