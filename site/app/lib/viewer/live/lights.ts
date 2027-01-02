import * as T from 'three/webgpu'
import { mix, mx_noise_float, output, positionWorld, smoothstep, uniform, vec3, vec4 } from 'three/tsl'
import { type Air, sunlight, toward } from './air/air'
import type { Heaven } from './air/heaven'
import type { Setting } from './setting'
import { SunShadow } from './shadow'
import type { Dome } from './sky'

const tint = (c: number) => uniform(new T.Color(c)) as unknown as T.Node<'vec3'>

export class Lights {
  sun = new T.DirectionalLight()
  private shadow?: SunShadow
  private key = ''
  private veil?: Heaven
  private fill = new T.HemisphereLight()
  private bounce = new T.DirectionalLight()
  private lamps: T.PointLight[] = []
  private floor?: T.Mesh<T.CircleGeometry, T.MeshStandardNodeMaterial>

  constructor(private scene: T.Scene) {
    scene.add(this.fill, this.bounce)
  }

  private cast(s: Setting, size: number, heaven?: Heaven, wet = '', light?: (b: T.NodeBuilder) => T.Node<'float'> | undefined) {
    const { reach, target, depth, follow, levels, bias, normalBias } = s.sun
    const plan = { reach, target, depth, follow, levels: follow ? levels : 1, bias, normalBias }, key = plan.levels + (heaven ? ' air' : '') + wet
    if (this.key === key && this.veil === heaven) return this.shadow!.set(plan, size)
    this.drop()
    this.key = key
    this.veil = heaven
    const sun = this.sun = new T.DirectionalLight()
    sun.castShadow = true
    sun.shadow.autoUpdate = false
    this.shadow = new SunShadow(sun, plan, size)
    if (heaven) this.shadow.veil = builder => {
      const more = light?.(builder), cloud = heaven.shadow()
      return more ? cloud.mul(more) as unknown as T.Node<'float'> : cloud
    }
    sun.shadow.shadowNode = this.shadow
    this.scene.add(sun, sun.target)
  }

  private drop() {
    this.sun.removeFromParent()
    this.sun.target.removeFromParent()
    this.shadow?.dispose()
    this.sun.dispose()
  }

  set(s: Setting, size: number, dome: Dome, wet?: string, water?: (b: T.NodeBuilder) => T.Node<'float'> | undefined) {
    const { heaven } = dome
    this.cast(s, size, heaven, wet, water)
    const { sun, fill, bounce } = this, light = s.sun
    sun.target.position.set(...light.target)
    if (s.sky.kind === 'air') this.aim(s.sky, light.depth)
    else {
      sun.color.set(light.color)
      sun.intensity = light.power
      sun.position.set(...light.at)
    }
    fill.color.set(s.fill.sky)
    fill.groundColor.set(s.fill.ground)
    fill.intensity = s.fill.power
    bounce.color.set(s.bounce.color)
    bounce.intensity = s.bounce.power
    bounce.visible = s.bounce.power > 0
    bounce.position.set(...s.bounce.from)
    while (this.lamps.length > s.lamps.length) {
      const l = this.lamps.pop()!
      l.removeFromParent()
      l.dispose()
    }
    s.lamps.forEach((l, i) => {
      const lamp = this.lamps[i] ??= new T.PointLight()
      if (!lamp.parent) this.scene.add(lamp)
      lamp.color.set(l.color)
      lamp.intensity = l.power
      lamp.distance = l.reach
      lamp.position.set(...l.at)
    })
    this.ground(s, s.sky.kind === 'studio' ? dome.backdrop() : undefined)
  }

  aim(sky: Air, depth: number) {
    const { sun } = this
    sun.color.setRGB(...sunlight(sky))
    sun.intensity = 1
    sun.position.set(...toward(sky.sun.azimuth, sky.sun.up)).multiplyScalar(depth / 2).add(sun.target.position)
  }

  shade(box?: T.Box3) {
    this.shadow?.renew(box)
  }

  get cover() {
    return this.shadow
  }

  frame(camera: T.Camera) {
    this.shadow?.place(camera)
  }

  private ground(s: Setting, backdrop?: T.Node<'vec3'>) {
    this.clear()
    if (!s.floor?.size) return
    const { color, rough, size, at } = s.floor
    const mat = new T.MeshStandardNodeMaterial({ color, roughness: rough, metalness: 0 })
    if (s.turf) {
      const wide = mx_noise_float(positionWorld.xz.mul(0.045)).mul(0.6).add(mx_noise_float(positionWorld.xz.mul(0.31)).mul(0.3)).add(mx_noise_float(positionWorld.xz.mul(0.006)).mul(0.5)).add(0.4)
      mat.colorNode = mix(tint(s.turf.color).mul(0.42), tint(s.turf.dry).mul(0.5), wide.clamp(0, 1))
    }
    const mid = uniform(new T.Vector3(...at))
    if (backdrop) mat.outputNode = vec4(mix(backdrop, output.rgb, smoothstep(1, 0.2, positionWorld.sub(mid).mul(vec3(1, 0, 1)).length().div(size))), 1)
    this.floor = new T.Mesh(new T.CircleGeometry(size, 96).rotateX(-Math.PI / 2), mat)
    this.floor.position.set(...at)
    this.floor.receiveShadow = true
    this.floor.renderOrder = -2
    this.floor.name = 'floor'
    this.scene.add(this.floor)
  }

  private clear() {
    this.floor?.removeFromParent()
    this.floor?.geometry.dispose()
    this.floor?.material.dispose()
    this.floor = undefined
  }

  dispose() {
    this.clear()
    this.drop()
    for (const l of [this.fill, this.bounce, ...this.lamps]) l.dispose()
  }
}
