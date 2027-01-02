import * as T from 'three/webgpu'
import { cameraPosition, float, mix, mx_noise_float, normalMap, normalWorld, positionWorld, smoothstep, texture, uniform, uv, vec3 } from 'three/tsl'

export function soil(m: T.MeshStandardNodeMaterial) {
  const near = smoothstep(90, 6, positionWorld.sub(cameraPosition).length()), flat = positionWorld.xz
  const broad = mx_noise_float(vec3(flat.mul(0.11), 1.7)), middle = mx_noise_float(vec3(flat.mul(0.9), 4.1)), fine = mx_noise_float(vec3(flat.mul(9), 7.3))
  const tint = uniform(new T.Vector3(m.color.r, m.color.g, m.color.b))
  const wall = smoothstep(0.16, 0.42, float(1).sub(normalWorld.y)), crag = mx_noise_float(vec3(flat.x.mul(0.22), positionWorld.y.mul(0.75), flat.y.mul(0.22))).add(mx_noise_float(vec3(flat.x.mul(1.1), positionWorld.y.mul(2.3), flat.y.mul(1.1))).mul(0.6))
  const shade = float(1).add(wall.mul(crag).mul(smoothstep(900, 60, positionWorld.sub(cameraPosition).length())).mul(0.42)).add(broad.mul(0.16)).add(middle.mul(0.14).mul(near)).add(fine.mul(0.3).mul(near))
  const dry = mix(vec3(1), vec3(1.16, 1.02, 0.78), smoothstep(0.05, 0.55, middle.add(broad)).mul(0.6))
  if (m.map) {
    const way = smoothstep(-0.25, 0.25, broad), a = texture(m.map, uv()), b = a.sample(uv().yx.mul(0.37).add(0.31))
    m.colorNode = tint.mul(mix(a, b, way).rgb).mul(shade).mul(dry)
    if (m.normalMap) {
      const bump = texture(m.normalMap, uv())
      m.normalNode = normalMap(mix(bump, bump.sample(uv().yx.mul(0.37).add(0.31)), way), m.normalScale as never)
    }
  } else m.colorNode = tint.mul(shade).mul(dry)
}
