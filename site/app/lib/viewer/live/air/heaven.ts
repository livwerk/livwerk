import * as T from 'three/webgpu'
import { cameraPosition, cameraProjectionMatrixInverse, cameraWorldMatrix, ivec2, mrt, output, positionGeometry, positionWorld, sampler, screenUV, texture, textureLoad, uniform, vec3, vec4, wgsl, wgslFn } from 'three/tsl'
import { type Air, drift, sunlight, toward, veiled } from './air'
import { AirGPU } from './gpu'
import code from './heaven.wgsl?raw'

const parts = code.trim().split(/\n(?=fn )/)
const source = (name: string) => parts.find(p => p.startsWith('fn ' + name + '('))!
export const units = new Map(parts.map(p => [p.slice(3, p.indexOf('(')), wgsl(p)]))
const use = (name: string, ...needs: string[]) => wgslFn(source(name), needs.map(n => units.get(n)!))
const seen = use('air_seen', 'air_spot', 'air_clear', 'air_moved', 'air_cloud', 'air_star')
const shade = use('air_shade', 'air_spot', 'air_moved', 'air_cloud')
const haze = use('air_haze', 'air_spot', 'air_clear')

export class Heaven {
  readonly gpu: AirGPU
  readonly mesh: T.Mesh<T.BufferGeometry, T.NodeMaterial>
  readonly toward = uniform(new T.Vector3(0, 1, 0))
  readonly beam = uniform(new T.Color())
  readonly disc = uniform(new T.Color())
  readonly ground = uniform(new T.Color())
  readonly flow = uniform(new T.Vector3())
  readonly turn = uniform(new T.Vector4(-1, 1, 0, 0))
  private thick = uniform(1)
  readonly stars = uniform(0)
  readonly fog = uniform(new T.Vector4())
  readonly even: T.Node<'vec3'>
  private over = uniform(0)
  private cover = uniform(0.8)
  private now = new T.Matrix4()
  private spin = new T.Matrix4()
  private current = uniform(new T.Matrix4())
  private previous = uniform(new T.Matrix4())
  private air: Air

  constructor(device: GPUDevice, air: Air, size: [number, number], bolt: T.Node<'float'>) {
    this.gpu = new AirGPU(device, size)
    this.air = air
    this.even = textureLoad(texture(this.gpu.even), ivec2(4, 0)).rgb as unknown as T.Node<'vec3'>
    const material = new T.NodeMaterial()
    Object.assign(material, { name: 'sky', depthTest: false, depthWrite: false, fog: false, lights: false })
    material.vertexNode = vec4(positionGeometry.xy, 0, 1)
    const ndc = vec4(screenUV.x.mul(2).sub(1), screenUV.y.mul(-2).add(1), 0.5, 1)
    const ray = cameraProjectionMatrixInverse.mul(ndc)
    const direction = cameraWorldMatrix.mul(vec4(ray.xyz.div(ray.w), 0)).xyz.normalize().toVar()
    material.colorNode = vec4((this.look(direction) as T.Node<'vec3'>).add(vec3(0.75, 0.82, 1).mul(bolt).mul(direction.y.max(0).mul(3).add(0.4))), 1)
    const a = this.current.mul(vec4(direction, 0)), b = this.previous.mul(vec4(direction, 0))
    material.mrtNode = mrt({ velocity: vec4(a.xy.div(a.w).sub(b.xy.div(b.w)), 0, 1) })
    const shape = new T.BufferGeometry()
    shape.setAttribute('position', new T.BufferAttribute(new Float32Array([-1, -1, 0, 3, -1, 0, -1, 3, 0]), 3))
    this.mesh = new T.Mesh(shape, material)
    this.mesh.name = 'sky'
    this.mesh.frustumCulled = false
    this.mesh.renderOrder = -1000
    this.mesh.raycast = () => {}
    this.set(air)
  }

  look(direction: T.Node<'vec3'>) {
    const { sky, domes } = this.gpu
    return seen({ d: direction, clear_tex: texture(sky), one: texture(domes[0]), two: texture(domes[1]), samp: sampler(domes[0]), flow: this.flow, turn: this.turn, sun: this.toward, disc: this.disc, ground: this.ground, stars: this.stars }) as unknown as T.Node<'vec3'>
  }

  shadow() {
    const { domes } = this.gpu
    return shade({ p: positionWorld, sun: this.toward, one: texture(domes[0]), two: texture(domes[1]), samp: sampler(domes[0]), flow: this.flow, turn: this.turn, depth: this.cover }) as unknown as T.Node<'float'>
  }

  haze() {
    const { sky, domes } = this.gpu
    return haze({ color: output, p: positionWorld, eye: cameraPosition, clear_tex: texture(sky), samp: sampler(domes[0]), haze: this.thick, fog: this.fog, sun: this.toward, beam: this.beam, even: this.even, over: this.over }) as unknown as T.Node<'vec4'>
  }

  set(air: Air) {
    this.air = air
    this.gpu.set(air)
    const light = sunlight(air), [x, z] = drift(air.wind)
    this.toward.value.set(...toward(air.sun.azimuth, air.sun.up))
    this.beam.value.setRGB(...light)
    this.disc.value.setRGB(...light).multiplyScalar(60)
    this.ground.value.setRGB(...light).multiplyScalar(air.ground * Math.max(0.02, this.toward.value.y) / Math.PI)
    this.flow.value.set(-x, -z, air.clouds.base)
    this.thick.value = air.haze
    this.stars.value = air.stars * 0.5
    this.fog.value.set(air.fog.density, air.fog.base, Math.max(0.1, air.fog.height), this.fog.value.w)
    this.over.value = 1 - veiled(air.clouds)
    this.cover.value = air.clouds.cover > 0 ? 0.85 : 0
  }

  fill() {
    for (let i = 0; i < 99 && !this.gpu.settled; i++) this.gpu.run(this.air, 0, false)
  }

  frame(camera: T.PerspectiveCamera, clock: number, moving: boolean) {
    camera.updateMatrixWorld()
    const worked = this.gpu.run(this.air, clock, moving)
    const { front, blend, cloudy, ready } = this.gpu
    this.turn.value.set(ready && cloudy ? front : -1, blend, this.gpu.age(1 - front), this.gpu.age(front))
    this.previous.value.copy(this.now)
    this.spin.copy(camera.matrixWorldInverse).setPosition(0, 0, 0)
    this.now.multiplyMatrices(camera.projectionMatrix, this.spin)
    this.current.value.copy(this.now)
    return worked || !this.gpu.settled
  }

  dispose() {
    this.mesh.removeFromParent()
    this.mesh.geometry.dispose()
    this.mesh.material.dispose()
    this.gpu.dispose()
  }
}
