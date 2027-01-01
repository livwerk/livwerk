import * as T from 'three/webgpu'
import { cameraPosition, float, materialColor, mix, mx_noise_float, normalMap, positionWorld, smoothstep, texture, uv, vec3, vertexColor } from 'three/tsl'

export function soil(m: T.MeshStandardNodeMaterial) {
  const near = smoothstep(90, 6, positionWorld.sub(cameraPosition).length()), flat = positionWorld.xz
  const broad = mx_noise_float(vec3(flat.mul(0.11), 1.7)), middle = mx_noise_float(vec3(flat.mul(0.9), 4.1)), fine = mx_noise_float(vec3(flat.mul(9), 7.3))
  const tint = vertexColor().rgb.mul(materialColor)
  const shade = float(1).add(broad.mul(0.16)).add(middle.mul(0.14).mul(near)).add(fine.mul(0.3).mul(near))
  const dry = mix(vec3(1), vec3(1.16, 1.02, 0.78), smoothstep(0.05, 0.55, middle.add(broad)).mul(0.6))
  if (m.map) {
    const way = smoothstep(-0.25, 0.25, broad), a = texture(m.map, uv()), b = texture(m.map, uv().yx.mul(0.37).add(0.31))
    m.colorNode = tint.mul(mix(a, b, way).rgb).mul(shade).mul(dry)
    if (m.normalMap) m.normalNode = normalMap(mix(texture(m.normalMap, uv()), texture(m.normalMap, uv().yx.mul(0.37).add(0.31)), way), m.normalScale as never)
  } else m.colorNode = tint.mul(shade).mul(dry)
}
