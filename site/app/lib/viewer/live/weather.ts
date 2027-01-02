import * as T from 'three/webgpu'
import { cameraPosition, float, instanceIndex, positionGeometry, smoothstep, uniform, varying, vec3, vec4, wgslFn } from 'three/tsl'
import type { Air } from './air/air'
import type { Live } from './live'

const RAIN = 22000
const drop = wgslFn(`fn rain_place(i: f32, eye: vec3f, corner: vec2f, time: f32, wind: vec4f, much: f32, low: vec3f, high: vec3f) -> vec3f {
  let h = fract(sin(vec4f(i * 12.9898, i * 78.233, i * 37.719, i * 4.581)) * 43758.5453);
  if (h.w > much) { return vec3f(eye.x, eye.y - 500.0, eye.z); }
  let box = vec3f(26.0, 16.0, 26.0);
  let fall = vec3f(wind.x * wind.z * 2.6, -11.0 - 4.0 * h.w, wind.y * wind.z * 2.6);
  let p = eye + (fract(h.xyz + (fall * time - eye) / box) - 0.5) * box;
  if (all(p > low) && all(p < high)) { return vec3f(eye.x, eye.y - 500.0, eye.z); }
  let d = normalize(fall);
  let side = normalize(cross(d, eye - p));
  return p + side * corner.x * 0.0016 * (1.0 + length(eye - p) * 0.3) + d * corner.y * 0.32;
}`)

const DEG = Math.PI / 180

export function daylight(hour: number, air: Air): Air {
  const turn = (hour - 12) * 15 * DEG, lat = 38 * DEG, tilt = 12 * DEG
  const up = Math.asin(Math.sin(lat) * Math.sin(tilt) + Math.cos(lat) * Math.cos(tilt) * Math.cos(turn)) / DEG
  const azimuth = Math.atan2(-Math.cos(tilt) * Math.sin(turn), Math.cos(tilt) * Math.cos(turn) * Math.sin(lat) - Math.sin(tilt) * Math.cos(lat)) / DEG
  const night = T.MathUtils.smoothstep(-up, 5, 12)
  if (up > -6) return { ...air, stars: 0, sun: { azimuth, up, power: 5, tint: [1, 1, 1] } }
  return { ...air, stars: night, sun: { azimuth: azimuth + 150, up: 25 + 20 * night, power: 0.1 + 0.3 * night, tint: [0.62, 0.76, 1] } }
}

export class Weather {
  private mesh?: T.Mesh<T.InstancedBufferGeometry, T.NodeMaterial>
  private much = uniform(0)
  private flash = 0
  private next = 4
  private told = -1
  private stop: () => void

  constructor(private live: Live) {
    const { rain = 0, thunder } = live.setting
    if (rain > 0) this.pour()
    this.stop = live.every((dt, time) => {
      const { setting, heaven } = live
      let busy = false
      if (setting.day && heaven && live.playing) {
        live.hour = ((live.hour ?? 12) + dt * 24 / setting.day) % 24
        busy = true
      }
      if (live.hour !== undefined && heaven && Math.abs(live.hour - this.told) > 0.02) {
        this.told = live.hour
        live.shine(daylight(live.hour, setting.sky as Air))
        busy = true
      }
      live.wet.value += ((rain > 0 ? Math.min(1, 0.45 + rain) : 0) - live.wet.value) * Math.min(1, dt * 0.5)
      this.much.value = rain
      if (thunder && time > this.next) {
        this.flash = 1
        this.next = time + 3 + 9 * Math.random()
      }
      if (this.flash > 0.002) {
        this.flash *= Math.random() < 0.12 && this.flash < 0.5 ? 2.2 : Math.exp(-dt * 7)
        live.bolt.value = this.flash
        live.scene.environmentIntensity = setting.environment * (1 + this.flash * 5)
      }
      return busy || (rain > 0 || !!thunder) && live.playing && live.alive
    }, 74)
  }

  private pour() {
    const { live } = this, { heaven } = live, { rooms } = live.setting
    if (!heaven) return
    const g = new T.InstancedBufferGeometry(), material = new T.NodeMaterial(), corner = positionGeometry.xy
    g.setAttribute('position', new T.Float32BufferAttribute([-1, 0, 0, 1, 0, 0, 1, 1, 0, -1, 1, 0], 3))
    g.setIndex([0, 1, 2, 0, 2, 3])
    g.instanceCount = Math.round(RAIN * Math.sqrt(live.grade.grass))
    Object.assign(material, { name: 'rain', transparent: true, depthWrite: false, lights: false, fog: false, side: T.DoubleSide })
    material.positionNode = drop({ i: float(instanceIndex), eye: cameraPosition, corner, time: live.clock, wind: live.wind, much: this.much, low: uniform(new T.Vector3(...(rooms?.low ?? [0, 0, 0]))), high: uniform(new T.Vector3(...(rooms?.high ?? [0, 0, 0]))) }) as unknown as T.Node<'vec3'>
    const near = smoothstep(0.7, 3.5, varying(material.positionNode as unknown as T.Node<'vec3'>).sub(cameraPosition).length())
    const q = varying(corner)
    material.colorNode = vec4(heaven.even.mul(1.3).add(vec3(heaven.beam as unknown as T.Node<'vec3'>).mul(0.12)), smoothstep(1, 0.2, q.x.abs()).mul(smoothstep(0, 0.3, q.y)).mul(smoothstep(1, 0.6, q.y)).mul(near).mul(0.34))
    this.mesh = new T.Mesh(g, material)
    Object.assign(this.mesh, { name: 'rain', frustumCulled: false, renderOrder: 30, raycast: () => {} })
    live.scene.add(this.mesh)
  }

  dispose() {
    this.stop()
    this.live.bolt.value = 0
    this.mesh?.removeFromParent()
    this.mesh?.geometry.dispose()
    this.mesh?.material.dispose()
  }
}
