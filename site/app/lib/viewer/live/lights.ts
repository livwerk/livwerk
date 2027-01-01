import * as T from 'three/webgpu'
import { positionWorld, smoothstep, uniform, vec3 } from 'three/tsl'
import type { Setting } from './setting'

export class Lights {
  readonly sun = new T.DirectionalLight()
  private fill = new T.HemisphereLight()
  private bounce = new T.DirectionalLight()
  private lamps: T.PointLight[] = []
  private floor?: T.Mesh<T.CircleGeometry, T.MeshStandardNodeMaterial>

  constructor(private scene: T.Scene) {
    this.sun.castShadow = true
    this.sun.shadow.autoUpdate = false
    scene.add(this.fill, this.sun, this.sun.target, this.bounce)
  }

  set(s: Setting, size: number) {
    const { sun, fill, bounce } = this, light = s.sun, shadow = sun.shadow
    sun.color.set(light.color)
    sun.intensity = light.power
    sun.position.set(...light.at)
    sun.target.position.set(...light.target)
    Object.assign(shadow.camera, { left: -light.reach, right: light.reach, top: light.reach, bottom: -light.reach, near: light.depth * 0.005, far: light.depth })
    shadow.camera.updateProjectionMatrix()
    shadow.normalBias = light.normalBias
    shadow.bias = light.bias
    shadow.radius = light.soft
    if (shadow.mapSize.x !== size) {
      shadow.mapSize.set(size, size)
      shadow.map?.setSize(size, size)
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
    this.ground(s)
    shadow.needsUpdate = true
  }

  private ground(s: Setting) {
    this.clear()
    if (!s.floor) return
    const { color, rough, size, at } = s.floor
    const mat = new T.MeshStandardNodeMaterial({ color, roughness: rough, metalness: 0, transparent: true })
    const mid = uniform(new T.Vector3(...at))
    mat.opacityNode = smoothstep(1, 0.2, positionWorld.sub(mid).mul(vec3(1, 0, 1)).length().div(size))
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
    for (const l of [this.sun, this.fill, this.bounce, ...this.lamps]) l.dispose()
  }
}
