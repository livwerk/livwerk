import * as T from 'three/webgpu'
import { mix, screenUV, smoothstep, uniform, vec4 } from 'three/tsl'
import type { Gradient, Studio } from './setting'

function paint(width: number, height: number, at: (d: T.Vector3, out: T.Color) => void) {
  const data = new Uint16Array(width * height * 4), dir = new T.Vector3(), tint = new T.Color()
  const half = T.DataUtils.toHalfFloat, one = half(1)
  for (let y = 0; y < height; y++) {
    const up = Math.PI * ((y + 0.5) / height - 0.5)
    for (let x = 0; x < width; x++) {
      const turn = ((x + 0.5) / width - 0.5) * 2 * Math.PI
      at(dir.set(Math.cos(up) * Math.cos(turn), Math.sin(up), Math.cos(up) * Math.sin(turn)), tint)
      data.set([half(tint.r), half(tint.g), half(tint.b), one], (y * width + x) * 4)
    }
  }
  const texture = new T.DataTexture(data, width, height, T.RGBAFormat, T.HalfFloatType)
  texture.mapping = T.EquirectangularReflectionMapping
  texture.magFilter = texture.minFilter = T.LinearFilter
  texture.needsUpdate = true
  return texture
}

function gradient(sky: Gradient) {
  const low = new T.Color(sky.low), high = new T.Color(sky.high), ground = new T.Color(sky.ground)
  return paint(512, 256, (d, out) => {
    out.copy(low).lerp(high, Math.max(0, d.y) ** 0.55)
    if (d.y < 0) out.lerp(ground, Math.min(1, -d.y * 6))
  })
}

const panel = (at: [number, number, number], size: [number, number], power: number, tint = 0xffffff) => {
  const far = Math.hypot(...at), n = new T.Vector3(...at).normalize()
  const right = new T.Vector3(0, 1, 0).cross(n).normalize()
  if (!right.lengthSq()) right.set(1, 0, 0)
  const up = n.clone().cross(right)
  return { n, right, up, w: size[0] / 2 / far, h: size[1] / 2 / far, color: new T.Color(tint).multiplyScalar(power) }
}

function studio(sky: Studio) {
  const dark = sky.dark, [top, mid, low] = dark ? [0.42, 0.24, 0.12] : [0.85, 0.66, 0.42]
  const panels = [
    panel([-7, 8, 7], [9, 6], dark ? 7 : 8, 0xfff6ea),
    panel([11, 4, 2], [3, 10], dark ? 5 : 4.5, 0xeaf2ff),
    panel([0, 6, -11], [12, 2], dark ? 4 : 3.5),
    panel([0, 12, 0.001], [7, 7], 2.2),
  ]
  const edge = (v: number, size: number) => T.MathUtils.smoothstep(size - Math.abs(v), -0.03, 0.03)
  return paint(512, 256, (d, out) => {
    const v = d.y > 0 ? T.MathUtils.lerp(mid!, top!, T.MathUtils.smoothstep(d.y, 0, 0.9)) : T.MathUtils.lerp(mid!, low!, T.MathUtils.smoothstep(-d.y, 0, 0.5))
    out.setRGB(v, v * 0.995, v * 0.98)
    for (const p of panels) {
      const c = d.dot(p.n)
      if (c > 0.1) out.lerp(p.color, edge(d.dot(p.right) / c, p.w) * edge(d.dot(p.up) / c, p.h))
    }
  })
}

export class Dome {
  private texture?: T.Texture

  constructor(private scene: T.Scene) {}

  set(sky: Gradient | Studio) {
    this.texture?.dispose()
    this.texture = sky.kind === 'studio' ? studio(sky) : gradient(sky)
    this.scene.environment = this.texture
    if (sky.kind === 'studio') {
      const top = uniform(new T.Color(sky.top)), low = uniform(new T.Color(sky.low))
      this.scene.background = null
      this.scene.backgroundNode = vec4(mix(top, low, smoothstep(0, 1, screenUV.y)), 1)
    } else {
      this.scene.backgroundNode = null
      this.scene.background = this.texture
    }
  }

  dispose() {
    this.texture?.dispose()
  }
}
