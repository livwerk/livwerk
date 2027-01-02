import * as T from 'three/webgpu'
import { diffuseColor, float, mrt, normalWorld, pow4, positionWorld, reflectVector, roughness, smoothstep, texture3D, uniform, vec3, vec4 } from 'three/tsl'
import type { Live } from '../live'
import code from './ambient.wgsl?raw'

const COUNTS = [44, 18, 44] as const, LOOKS = 64, SIZE = 384, SUN = 96, UNIFORM = 64 | 8, STORAGE = 128, COMPUTE = 4
const FORMAT = 'rgba16float'
type Num = T.Node<'float'>
type Tri = T.Node<'vec3'>

const spread = (i: number) => {
  const y = (i + 0.5) / LOOKS, a = i * 2.39996323, r = Math.sqrt(1 - y * y)
  return new T.Vector3(Math.cos(a) * r, Math.max(y, 0.02), Math.sin(a) * r).normalize()
}

export class Ambient {
  private low = uniform(new T.Vector3())
  private span = uniform(new T.Vector3(1, 1, 1))
  private cell = uniform(1)
  private ready = uniform(0)
  private volume: T.Texture
  private texture: GPUTexture
  private probes: GPUBuffer
  private ask: GPUBuffer
  private pipes: Record<string, GPUComputePipeline> = {}
  private layout: GPUBindGroupLayout
  private groups: GPUBindGroupLayout[] = []
  private sampler: GPUSampler
  private blank: GPUTexture
  private deep: T.RenderTarget
  private flux: T.RenderTarget
  private plain = new T.MeshBasicNodeMaterial({ side: T.DoubleSide })
  private stand = new T.Scene()
  private camera = new T.OrthographicCamera()
  private counts = COUNTS
  private size = uniform(new T.Vector3(1, 1, 1))
  box = new T.Box3()
  private on = false
  private step = -1
  private wait = 0
  private stale = true

  constructor(private live: Live) {
    const { device } = live
    const many = this.counts[0] * this.counts[1] * this.counts[2]
    const t = this.texture = device.createTexture({ size: [this.counts[0], this.counts[1], this.counts[2] * 4], dimension: '3d', format: FORMAT, usage: 4 | 8 })
    const w = this.volume = new T.ExternalTexture(t as unknown as ConstructorParameters<typeof T.ExternalTexture>[0])
    Object.assign(w, { isData3DTexture: true, image: { width: this.counts[0], height: this.counts[1], depth: this.counts[2] * 4 }, type: T.HalfFloatType, wrapR: T.ClampToEdgeWrapping, generateMipmaps: false })
    w.magFilter = w.minFilter = T.LinearFilter
    this.probes = device.createBuffer({ size: many * 64, usage: STORAGE })
    this.ask = device.createBuffer({ size: 160, usage: UNIFORM })
    this.sampler = device.createSampler({ magFilter: 'linear', minFilter: 'linear', addressModeU: 'repeat' })
    this.blank = device.createTexture({ size: [1, 1], format: FORMAT, usage: 4 })
    const seen = (binding: number, sampleType: GPUTextureSampleType) => ({ binding, visibility: COMPUTE, texture: { sampleType } })
    this.layout = device.createBindGroupLayout({ entries: [
      { binding: 0, visibility: COMPUTE, buffer: {} }, { binding: 1, visibility: COMPUTE, buffer: { type: 'storage' } },
      seen(2, 'depth'), seen(3, 'float'), { binding: 4, visibility: COMPUTE, sampler: {} }, seen(5, 'float'), seen(6, 'float'), seen(7, 'float'),
      { binding: 8, visibility: COMPUTE, storageTexture: { format: FORMAT, viewDimension: '3d' } },
    ] })
    this.groups = [this.layout]
    const module = device.createShaderModule({ code }), layout = device.createPipelineLayout({ bindGroupLayouts: this.groups })
    for (const entryPoint of ['wipe', 'look', 'bounce', 'settle']) this.pipes[entryPoint] = device.createComputePipeline({ layout, compute: { module, entryPoint } })
    this.deep = new T.RenderTarget(SIZE, SIZE, { count: 0 })
    this.deep.depthTexture = new T.DepthTexture(SIZE, SIZE, T.FloatType)
    this.flux = new T.RenderTarget(SUN, SUN, { count: 3, type: T.HalfFloatType })
    this.flux.textures.forEach((t, i) => { t.name = ['output', 'facing', 'spot'][i]! })
    this.stand.matrixWorldAutoUpdate = false
    this.stand.children.push(live.blocks.group)
  }

  enclose(box: T.Box3 | null) {
    this.on = !!box
    this.ready.value = 0
    this.step = -1
    if (!box) return
    const size = box.getSize(this.size.value)
    this.box.copy(box)
    this.low.value.copy(box.min)
    this.cell.value = Math.max(size.x / COUNTS[0], size.y / COUNTS[1], size.z / COUNTS[2], 0.55)
    this.span.value.set(...COUNTS).multiplyScalar(this.cell.value)
    this.stale = true
    this.wait = 0
  }

  renew() {
    this.stale = true
    this.wait = 12
  }

  get busy() {
    return this.on && (this.stale || this.step >= 0 || this.ready.value < 1)
  }

  private aim(toward: T.Vector3, size: number) {
    const ball = this.box.getBoundingSphere(new T.Sphere()), { camera } = this, r = ball.radius
    camera.position.copy(ball.center).addScaledVector(toward, r + 60)
    camera.up.set(0, Math.abs(toward.y) > 0.99 ? 0 : 1, Math.abs(toward.y) > 0.99 ? 1 : 0)
    camera.lookAt(ball.center)
    Object.assign(camera, { left: -r, right: r, top: r, bottom: -r, near: 0, far: 2 * r + 62 })
    const { renderer } = this.live
    camera.coordinateSystem = renderer.coordinateSystem
    Object.assign(camera, { _reversedDepth: true })
    camera.updateProjectionMatrix()
    camera.updateMatrixWorld()
    return 2 * r / size
  }

  private draw(target: T.RenderTarget, targets: T.MRTNode | null, material: T.Material | null) {
    const { renderer } = this.live
    const old = { target: renderer.getRenderTarget(), mrt: renderer.getMRT(), transparent: renderer.transparent, shadow: renderer.shadowMap.enabled }
    renderer.setRenderTarget(target)
    renderer.setMRT(targets)
    renderer.transparent = false
    this.stand.overrideMaterial = material
    this.stand.children.splice(1, 9, ...this.live.scene.children.filter(o => o.name === 'floor'))
    renderer.render(this.stand, this.camera)
    renderer.setRenderTarget(old.target)
    renderer.setMRT(old.mrt)
    renderer.transparent = old.transparent
  }

  private run(names: string[], dir: T.Vector3, weight: number, area = 0) {
    const { device, renderer, heaven } = this.live, beam = heaven!.beam.value, wall = new T.Color(this.live.setting.rooms?.wall ?? 0xffffff)
    wall.multiplyScalar(1 / Math.max(0.01, (wall.r + wall.g + wall.b) / 3))
    const view = new T.Matrix4().multiplyMatrices(this.camera.projectionMatrix, this.camera.matrixWorldInverse)
    device.queue.writeBuffer(this.ask, 0, new Float32Array([...this.low.value.toArray(), 0, this.cell.value, ...this.counts, ...dir.toArray(), weight, beam.r, beam.g, beam.b, area, ...view.elements, heaven!.ground.value.r, heaven!.ground.value.g, heaven!.ground.value.b, 0, wall.r, wall.g, wall.b, 0]))
    const gpu = (t: T.Texture | null) => ((renderer.backend as unknown as { get(t: unknown): { texture?: GPUTexture } }).get(t).texture ?? this.blank).createView()
    const [paint, facing, spot] = this.flux.textures
    const bind = device.createBindGroup({ layout: this.layout, entries: [
      { binding: 0, resource: { buffer: this.ask } }, { binding: 1, resource: { buffer: this.probes } },
      { binding: 2, resource: gpu(this.deep.depthTexture) }, { binding: 3, resource: (heaven!.gpu.env as unknown as { sourceTexture: GPUTexture }).sourceTexture.createView() },
      { binding: 4, resource: this.sampler }, { binding: 5, resource: gpu(paint!) }, { binding: 6, resource: gpu(facing!) }, { binding: 7, resource: gpu(spot!) },
      { binding: 8, resource: this.texture.createView() },
    ] })
    const enc = device.createCommandEncoder(), pass = enc.beginComputePass()
    pass.setBindGroup(0, bind)
    for (const name of names) {
      pass.setPipeline(this.pipes[name]!)
      pass.dispatchWorkgroups(...this.counts.map(n => Math.ceil(n / 4)) as [number, number, number])
    }
    pass.end()
    device.queue.submit([enc.finish()])
  }

  frame() {
    const { heaven } = this.live
    if (!this.on || !heaven?.gpu.ready) return
    if (this.stale && this.step < 0) {
      if (this.wait-- > 0) return
      this.stale = false
      this.step = 0
    }
    if (this.step < 0) {
      this.ready.value = Math.min(1, this.ready.value + 0.08)
      return
    }
    if (this.step === 0) {
      const sun = heaven.toward.value
      const texel = this.aim(sun, SUN)
      this.draw(this.flux, mrt({ output: vec4(diffuseColor.rgb, 1), facing: vec4(normalWorld, 1), spot: vec4(positionWorld, 1) }), null)
      this.aim(spread(0), SIZE)
      this.draw(this.deep, null, this.plain)
      this.run(['wipe', 'bounce'], sun, 0, texel * texel)
    }
    for (let k = 0; k < 2 && this.step < LOOKS; k++, this.step++) {
      const dir = spread(this.step)
      this.aim(dir, SIZE)
      this.draw(this.deep, null, this.plain)
      this.run(['look'], dir, 2 * Math.PI / LOOKS)
    }
    if (this.step >= LOOKS) {
      this.run(['settle'], spread(0), 0)
      this.step = -1
    }
  }

  nodes() {
    const volume = texture3D(this.volume as T.Data3DTexture), red = 0, green = 1, blue = 2, sight = 3
    const half = this.cell.mul(0.5)
    const inside = (p: Tri) => p.sub(this.low).div(this.span) as unknown as Tri
    const at = (push: Tri) => inside(positionWorld.add(push) as unknown as Tri).clamp(half.div(this.span), vec3(1).sub(half.div(this.span)))
    const spot = at(normalWorld.mul(this.cell.mul(0.6)) as unknown as Tri).toVar()
    const load = (k: number, uvw: Tri) => volume.sample(vec3(uvw.xy, uvw.z.add(k).div(4))).level(float(0)) as unknown as T.Node<'vec4'>
    const flood = (c: T.Node<'vec4'>, n: Tri) => c.x.mul(0.8862269).add(c.yzw.dot(n).mul(1.0233267)).max(0) as unknown as Num
    const e = positionWorld.sub(this.low).div(this.size).sub(0.5).abs().mul(2)
    const held = smoothstep(1, 0.94, e.x.max(e.y).max(e.z)).mul(this.ready)
    const light = vec3(flood(load(red, spot as unknown as Tri), normalWorld as unknown as Tri), flood(load(green, spot as unknown as Tri), normalWorld as unknown as Tri), flood(load(blue, spot as unknown as Tri), normalWorld as unknown as Tri))
    const back = pow4(roughness).mix(reflectVector, normalWorld).normalize().toVar() as unknown as Tri
    const ahead = at(back.mul(this.cell.mul(1.2)) as unknown as Tri).toVar() as unknown as Tri
    const s = load(sight, ahead)
    const open = smoothstep(0.12, 0.75, s.x.mul(0.2820948).add(s.yzw.dot(back).mul(0.4886025)))
    const dim = vec3(flood(load(red, ahead), back), flood(load(green, ahead), back), flood(load(blue, ahead), back)).div(Math.PI)
    const shut = open.oneMinus().mul(held)
    return { indirectDiffuse: vec4(light.mul(held), held), indirectSpecular: vec4(dim.mul(shut), shut) }
  }

  dispose() {
    this.texture.destroy()
    this.volume.dispose()
    this.probes.destroy()
    this.ask.destroy()
    this.blank.destroy()
    this.deep.dispose()
    this.flux.dispose()
    this.plain.dispose()
    this.stand.children.length = 0
  }
}
