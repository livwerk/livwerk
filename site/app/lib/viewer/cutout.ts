import type * as THREE from 'three'
import { dFdx, dFdy, dot, float, max, uv, vec2 } from 'three/tsl'

export function thickness(map: THREE.Texture) {
  if ((map as THREE.CompressedTexture).isCompressedTexture) return float(1)
  const { width, height } = map.image as { width: number; height: number }, at = uv(map.channel).mul(vec2(width, height))
  const [x, y] = [dFdx(at), dFdy(at)]
  return max(dot(x, x), dot(y, y), float(1)).log2().mul(0.125).add(1)
}
