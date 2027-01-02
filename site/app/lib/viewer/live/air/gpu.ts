import * as T from 'three/webgpu'
import { type Air, drift, toward } from './air'
import clearCode from './clear.wgsl?raw'
import cloudCode from './cloud.wgsl?raw'
import common from './common.wgsl?raw'
import envCode from './env.wgsl?raw'
import noiseCode from './noise.wgsl?raw'

const FLAT = 'rgba16float', SLOT = 256, BLOCK = 128, TURNS = 128, FIELD = 1024, SIDE = 128, FADE = 24, HASTE = 16
const USE = 4 | 8 | 1, UNIFORM = 64 | 8, COMPUTE = 4
const ENV = [1024, 512] as const

const turnAt = (k: number, side: number) => {
  let x = 0, y = 0
  for (let b = 0; b < 3; b++) {
    const two = k >> (2 * b) & 3
    x |= ((two ^ two >> 1) & 1) << (2 - b)
    y |= (two & 1) << (2 - b)
  }
  return [x + side, y] as const
}

function wrap(texture: GPUTexture, mapping?: T.Texture['mapping'], filter: T.MagnificationTextureFilter = T.LinearFilter) {
  const t = new T.ExternalTexture(texture as unknown as ConstructorParameters<typeof T.ExternalTexture>[0])
  Object.assign(t, { image: { width: texture.width, height: texture.height }, type: T.HalfFloatType, colorSpace: T.NoColorSpace, generateMipmaps: false })
  t.magFilter = t.minFilter = filter
  t.wrapS = T.RepeatWrapping
  if (mapping) t.mapping = mapping
  return t
}

export class AirGPU {
  private params: GPUBuffer
  private pipes: Record<string, GPUComputePipeline> = {}
  private binds: Record<string, GPUBindGroup> = {}
  private made: GPUTexture[] = []
  private fresh = true
  private step = FADE
  private hurry = true
  private again = false
  private clearOld = true
  private envOld = true
  private key = ''
  private shape = ''
  private held?: Air
  private born = [-1, -1]
  private clock = 0
  front = 0
  readonly sky: T.Texture
  readonly domes: [T.Texture, T.Texture]
  readonly env: T.Texture
  readonly even: T.Texture
  readonly noise: T.Texture
  ready = false

  constructor(private device: GPUDevice, readonly size: [number, number]) {
    const make = (label: string, w: number, h: number, format: GPUTextureFormat = FLAT, depth = 1) => {
      const t = device.createTexture({ label, size: [w, h, depth], dimension: depth > 1 ? '3d' : '2d', format, usage: USE })
      this.made.push(t)
      return t
    }
    const trans = make('air trans', 256, 64), multi = make('air multi', 32, 32), sky = make('air clear', 512, 256)
    const body = make('air body', SIDE, SIDE, 'rgba8unorm', SIDE), field = make('air field', FIELD, FIELD, 'rgba8unorm')
    const domes = [make('air dome 0', ...size), make('air dome 1', ...size)] as const, env = make('air env', ...ENV)
    this.sky = wrap(sky, undefined, T.NearestFilter)
    this.domes = [wrap(domes[0]), wrap(domes[1], undefined, T.NearestFilter)]
    this.env = wrap(env, T.EquirectangularReflectionMapping)
    this.even = wrap(env, undefined, T.NearestFilter)
    this.noise = Object.assign(wrap(body), { isData3DTexture: true, image: { width: SIDE, height: SIDE, depth: SIDE }, type: T.UnsignedByteType, wrapR: T.RepeatWrapping, wrapT: T.RepeatWrapping })
    const sampler = (edge: GPUAddressMode) => device.createSampler({ addressModeU: edge, addressModeV: edge, addressModeW: edge, magFilter: 'linear', minFilter: 'linear' })
    const hold = sampler('clamp-to-edge'), around = sampler('repeat')
    this.params = device.createBuffer({ size: SLOT * (TURNS + 1), usage: UNIFORM })
    const C = COMPUTE
    const slot = { buffer: this.params, size: BLOCK }
    const kinds: Record<number, GPUBindGroupLayoutEntry> = {
      0: { binding: 0, visibility: C, buffer: { hasDynamicOffset: true, minBindingSize: BLOCK } },
      3: { binding: 3, visibility: C, sampler: {} },
      4: { binding: 4, visibility: C, storageTexture: { format: FLAT } },
      7: { binding: 7, visibility: C, sampler: {} },
      8: { binding: 8, visibility: C, storageTexture: { format: FLAT } },
      11: { binding: 11, visibility: C, storageTexture: { format: 'rgba8unorm' } },
    }
    const add = (name: string, module: GPUShaderModule, entry: string, sets: Record<string, [number, GPUBindingResource | GPUTexture][]>, special: Record<number, GPUBindGroupLayoutEntry> = {}) => {
      const first = Object.values(sets)[0]!
      const layout = device.createBindGroupLayout({ entries: first.map(([b, r]) => special[b] ?? kinds[b] ?? { binding: b, visibility: C, texture: { viewDimension: r === body ? '3d' : '2d' } }) })
      this.pipes[name] = device.createComputePipeline({ label: 'air ' + name, layout: device.createPipelineLayout({ bindGroupLayouts: [layout] }), compute: { module, entryPoint: entry } })
      for (const [id, entries] of Object.entries(sets)) {
        this.binds[id] = device.createBindGroup({ layout, entries: entries.map(([binding, r]) => ({ binding, resource: r instanceof GPUTexture ? r.createView() : r })) })
      }
    }
    const module = (code: string) => device.createShaderModule({ code })
    const air = module(common + clearCode), cloud = module(common + cloudCode), noise = module(noiseCode), bake = module(common + envCode)
    add('body', noise, 'body', { body: [[0, body]] }, { 0: { binding: 0, visibility: C, storageTexture: { format: 'rgba8unorm', viewDimension: '3d' } } })
    add('trans', air, 'trans', { trans: [[0, slot], [4, trans]] })
    add('multi', air, 'multi', { multi: [[0, slot], [1, trans], [3, hold], [4, multi]] })
    add('air', air, 'air', { air: [[0, slot], [1, trans], [2, multi], [3, hold], [4, sky]] })
    const dome = (k: 0 | 1): [number, GPUBindingResource | GPUTexture][] => [[0, slot], [1, trans], [2, multi], [3, hold], [5, sky], [6, body], [7, around], [8, domes[k]], [10, field]]
    add('dome', cloud, 'dome', { dome0: dome(0), dome1: dome(1) })
    add('field', cloud, 'field', { field: [[0, slot], [6, body], [7, around], [11, field]] })
    const env1 = (k: 0 | 1): [number, GPUBindingResource | GPUTexture][] => [[0, slot], [1, trans], [3, hold], [4, env], [5, sky], [6, domes[k]], [7, around]]
    add('env', bake, 'bake', { env0: env1(0), env1: env1(1) })
  }

  set(air: Air) {
    const { sun, clouds } = air, near = (n: number) => Math.round(n * 400)
    const key = JSON.stringify([toward(sun.azimuth, sun.up).map(near), sun.power, sun.tint, air.haze, air.ozone, air.ground])
    const shape = JSON.stringify(clouds)
    if (key === this.key && shape === this.shape) return
    this.clearOld = true
    if (this.hurry && this.step > FADE) this.again = true
    else {
      this.hurry = true
      this.step = FADE
    }
    this.key = key
    this.shape = shape
    this.envOld = true
  }

  private block(air: Air, born: number) {
    const { sun, clouds: c } = air, d = toward(sun.azimuth, sun.up), up = Math.max(d[1], -0.1), long = Math.hypot(d[0], up, d[2])
    const [wx, wz] = drift(air.wind), at = Math.max(born, 0)
    const f = new Float32Array(SLOT / 4), n = new Uint32Array(f.buffer)
    f.set([d[0] / long, up / long, d[2] / long, sun.power, air.haze, air.ozone, air.ground, 0, c.cover, c.base, c.height, c.size, c.density, 0, c.veil, c.fray, -wx * at + c.seed * 7013, -wz * at - c.seed * 3301])
    n.set(this.size, 20)
    f.set([0, 1 - 0.6 * c.cover, this.cloudy ? 1 : 0.5, 0, ...sun.tint, 0], 24)
    return f
  }

  get cloudy() {
    return !!this.held && (this.held.clouds.cover > 0 || this.held.clouds.veil > 0)
  }

  get blend() {
    return this.step < FADE ? this.step / FADE : 1
  }

  age(k: number) {
    return Math.max(0, this.clock - Math.max(this.born[k]!, 0))
  }

  run(air: Air, clock: number, moving: boolean) {
    this.clock = clock
    const back = 1 - this.front
    let turns: (readonly [number, number])[] = [], field = false
    if (this.step >= FADE && (this.hurry || (moving && this.cloudy))) {
      const k = this.step - FADE
      field = k === 0
      if (field) {
        this.held = air
        this.born[back] = clock
      }
      const many = this.hurry ? HASTE : 1
      for (let i = k; i < Math.min(k + many, TURNS); i++) turns.push(turnAt(i >> 1, (i & 1) * this.size[0] / 2))
      this.step += many
      if (!this.cloudy) { turns = []; this.step = FADE + TURNS }
    } else if (this.step < FADE) this.step++
    const done = this.step >= FADE + TURNS
    if (!turns.length && !field && !this.clearOld && !done && !this.envOld) return false
    const all = new Float32Array(SLOT / 4 * (turns.length + 1))
    all.set(this.block(air, this.born[this.front]!))
    const held = this.block(this.held ?? air, this.born[back]!), n = new Uint32Array(held.buffer)
    turns.forEach((t, i) => { n.set(t, 22); all.set(held, SLOT / 4 * (i + 1)) })
    if (!turns.length && field) all.set(held)
    this.device.queue.writeBuffer(this.params, 0, all)
    const enc = this.device.createCommandEncoder(), pass = enc.beginComputePass()
    const go = (pipe: string, bind: string, size: [number, number, number?], slot?: number) => {
      pass.setPipeline(this.pipes[pipe]!)
      pass.setBindGroup(0, this.binds[bind]!, slot === undefined ? [] : [slot * SLOT])
      pass.dispatchWorkgroups(...size)
    }
    if (this.fresh) go('body', 'body', [SIDE / 4, SIDE / 4, SIDE / 4])
    if (this.clearOld) {
      go('trans', 'trans', [32, 8], 0)
      go('multi', 'multi', [4, 4], 0)
      go('air', 'air', [64, 32], 0)
    }
    if (field) go('field', 'field', [FIELD / 8, FIELD / 8], turns.length ? 1 : 0)
    turns.forEach((_, i) => go('dome', 'dome' + back, [Math.ceil(this.size[0] / 128), Math.ceil(this.size[1] / 64)], i + 1))
    const turned = done && (this.hurry || this.envOld || this.ready)
    if (done) {
      this.front = back
      this.step = this.again ? FADE : this.hurry ? FADE - 1 : 0
      this.hurry = this.again
      this.again = false
    }
    const light = this.envOld || turned
    if (light && (this.ready || done)) {
      go('env', 'env' + this.front, [ENV[0] / 8, ENV[1] / 8], 0)
      this.env.needsPMREMUpdate = true
      this.envOld = false
    }
    pass.end()
    this.device.queue.submit([enc.finish()])
    this.fresh = this.clearOld = false
    if (done) this.ready = true
    return true
  }

  get settled() {
    return this.ready && !this.hurry && !this.envOld
  }

  dispose() {
    for (const t of this.made) t.destroy()
    for (const t of [this.sky, this.env, this.noise, ...this.domes]) t.dispose()
    this.params.destroy()
  }
}
