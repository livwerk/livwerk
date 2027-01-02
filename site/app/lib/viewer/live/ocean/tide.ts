import * as T from 'three/webgpu'
import type { Sea } from '../air/read'
import code from './tide.wgsl?raw'

export const BANDS = 3
const N = 256, CELLS = N * N * BANDS, LEVELS = 9, G = 9.81, TAU = Math.PI * 2, FORMAT = 'rgba16float'

const jonswap = (w: number, peak: number, gamma: number) => {
  if (w < 1e-4) return 0
  const d = (w - peak) / ((w <= peak ? 0.07 : 0.09) * peak), q = peak / w
  return G * G / w ** 5 * Math.exp(-1.25 * q ** 4) * gamma ** Math.exp(-0.5 * d * d)
}
const turn = (a: number, b: number) => {
  const d = (a - b) / TAU
  return (d - Math.round(d)) * TAU
}
const fan = (theta: number, sharp: number) => Math.max(Math.abs(Math.cos(theta / 2)), 1e-6) ** (2 * sharp)
const ladder = Array.from({ length: 48 }, (_, k) => 60 ** (k / 47) * 0.5).map(s => {
  let sum = 0
  for (let k = 0; k < 180; k++) sum += fan((k + 0.5) / 180 * TAU - Math.PI, s) * TAU / 180
  return [s, sum] as const
})
const near = (s: number) => ladder.reduce((a, b) => Math.abs(b[0] - s) < Math.abs(a[0] - s) ? b : a)

export function sizesOf(sea: Sea) {
  const long = Math.max(...sea.waves.map(w => TAU / Math.hypot(w[0], w[1]))), wide = Math.min(640, Math.max(60, long * 5))
  return [wide, wide / 6.13, wide / 41.7] as const
}

function spectrum(sea: Sea, wind: number, toward: number, seed: number) {
  const sizes = sizesOf(sea), edge = [0, TAU / sizes[1] * 4, TAU / sizes[2] * 4, Infinity]
  const high = 4 * Math.sqrt(sea.waves.reduce((s, w) => s + w[2] * w[2], 0) / 2), long = Math.max(...sea.waves.map(w => TAU / Math.hypot(w[0], w[1])))
  const fetch = 60000, peak = Math.max(22 * (G * G / (Math.max(wind, 0.5) * fetch)) ** (1 / 3), Math.sqrt(G * TAU / long)), roll = Math.sqrt(G * TAU / long)
  const raw = new Float64Array(CELLS * 2)
  let own = 0, far = 0
  for (let b = 0; b < BANDS; b++) {
    const dk = TAU / sizes[b]!
    for (let z = 1; z < N; z++) for (let x = 1; x < N; x++) {
      const kx = (x - N / 2) * dk, kz = (z - N / 2) * dk, k = Math.hypot(kx, kz)
      if (k < dk * 0.5 || k < edge[b]! || k >= edge[b + 1]!) continue
      const w = Math.sqrt(G * k), slope = 0.5 * G / w, theta = Math.atan2(kx, kz), q = w / peak
      const [sharp, sum] = near(Math.min(30, Math.max(0.5, q < 1 ? 6.97 * q ** 4.06 : 9.77 * q ** -2.1))), [s2, sum2] = near(26)
      const at = ((b * N + z) * N + x) * 2
      raw[at] = jonswap(w, peak, 3.3) * fan(turn(theta, toward), sharp) / sum * slope / k * dk * dk * Math.exp(-((k * 0.012) ** 2))
      raw[at + 1] = jonswap(w, roll, 8) * fan(turn(theta, toward + 0.5), s2) / sum2 * slope / k * dk * dk
      own += raw[at]!
      far += raw[at + 1]!
    }
  }
  const fit = (want: number, have: number) => have > 0 ? want * want / 16 / have : 0
  const gOwn = fit(high * 0.85, own), gFar = fit(high * 0.5, far)
  let state = seed * 0x9E3779B1 >>> 0 || 1
  const dice = () => {
    state = state + 0x6D2B79F5 >>> 0
    let t = Math.imul(state ^ state >>> 15, 1 | state)
    t = t + Math.imul(t ^ t >>> 7, 61 | t) ^ t
    return ((t ^ t >>> 14) >>> 0) / 2 ** 32
  }
  const amp = new Float32Array(CELLS * 2)
  for (let i = 0; i < CELLS; i++) {
    const r = Math.sqrt(-2 * Math.log(Math.max(dice(), 1e-7))), a = dice() * TAU, s = Math.sqrt(Math.max(0, raw[i * 2]! * gOwn + raw[i * 2 + 1]! * gFar) * 0.5) * Math.SQRT1_2
    amp[i * 2] = r * Math.cos(a) * s
    amp[i * 2 + 1] = r * Math.sin(a) * s
  }
  const out = new Float32Array(CELLS * 4)
  for (let b = 0; b < BANDS; b++) for (let z = 0; z < N; z++) for (let x = 0; x < N; x++) {
    const at = (b * N + z) * N + x, back = (b * N + (N - z) % N) * N + (N - x) % N
    out.set([amp[at * 2]!, amp[at * 2 + 1]!, amp[back * 2]!, -amp[back * 2 + 1]!], at * 4)
  }
  return out
}

export class Tide {
  readonly map: T.Texture
  readonly sizes: readonly [number, number, number]
  private texture: GPUTexture
  private params: GPUBuffer
  private buffers: GPUBuffer[] = []
  private pipes: GPUComputePipeline[] = []
  private main: GPUBindGroup
  private halves: GPUBindGroup[] = []
  private clock = -1

  constructor(private device: GPUDevice, private sea: Sea, wind: { speed: number; from: number }) {
    this.sizes = sizesOf(sea)
    const buffer = (size: number, usage: number) => {
      const b = device.createBuffer({ size, usage })
      this.buffers.push(b)
      return b
    }
    const still = buffer(CELLS * 16, 128 | 8), field = buffer(CELLS * 32, 128), froth = buffer(CELLS * 4, 128)
    this.params = buffer(32, 64 | 8)
    device.queue.writeBuffer(still, 0, spectrum(sea, wind.speed, (wind.from + 180) * Math.PI / 180, 7))
    const module = device.createShaderModule({ code }), C = 4
    const store: GPUBindGroupLayoutEntry = { binding: 4, visibility: C, storageTexture: { format: FORMAT, viewDimension: '2d-array' } }
    const main = device.createBindGroupLayout({ entries: [{ binding: 0, visibility: C, buffer: {} }, { binding: 1, visibility: C, buffer: { type: 'read-only-storage' } }, { binding: 2, visibility: C, buffer: { type: 'storage' } }, { binding: 3, visibility: C, buffer: { type: 'storage' } }, store] })
    const half = device.createBindGroupLayout({ entries: [store, { binding: 5, visibility: C, texture: { sampleType: 'unfilterable-float', viewDimension: '2d-array' } }] })
    for (const entryPoint of ['evolve', 'rows', 'columns', 'finish', 'shrink']) {
      this.pipes.push(device.createComputePipeline({ layout: device.createPipelineLayout({ bindGroupLayouts: [entryPoint === 'shrink' ? half : main] }), compute: { module, entryPoint } }))
    }
    this.texture = device.createTexture({ size: [N, N, 2 * BANDS], mipLevelCount: LEVELS, format: FORMAT, usage: 4 | 8 })
    const level = (k: number) => this.texture.createView({ dimension: '2d-array', baseMipLevel: k, mipLevelCount: 1 })
    this.main = device.createBindGroup({ layout: main, entries: [{ binding: 0, resource: { buffer: this.params } }, { binding: 1, resource: { buffer: still } }, { binding: 2, resource: { buffer: field } }, { binding: 3, resource: { buffer: froth } }, { binding: 4, resource: level(0) }] })
    for (let k = 1; k < LEVELS; k++) this.halves.push(device.createBindGroup({ layout: half, entries: [{ binding: 4, resource: level(k) }, { binding: 5, resource: level(k - 1) }] }))
    const map = this.map = new T.ExternalTexture(this.texture as unknown as ConstructorParameters<typeof T.ExternalTexture>[0])
    Object.assign(map, { isArrayTexture: true, image: { width: N, height: N, depth: 2 * BANDS }, type: T.HalfFloatType, generateMipmaps: false, anisotropy: 8 })
    map.wrapS = map.wrapT = T.RepeatWrapping
    map.minFilter = T.LinearMipmapLinearFilter
    map.magFilter = T.LinearFilter
  }

  run(clock: number) {
    if (clock === this.clock) return
    const dt = this.clock < 0 ? 0 : Math.min(0.5, Math.max(0, clock - this.clock)), { device, sea } = this
    this.clock = clock
    device.queue.writeBuffer(this.params, 0, new Float32Array([...this.sizes, 0, clock, sea.chop * 1.1, sea.foam > 0 ? 0.3 + 0.36 * sea.foam : -10, Math.exp(-dt / 2.6)]))
    const enc = device.createCommandEncoder(), pass = enc.beginComputePass()
    pass.setBindGroup(0, this.main)
    ;[[N / 8, N / 8, BANDS], [N, BANDS, 1], [N, BANDS, 1], [N / 8, N / 8, BANDS]].forEach((d, k) => {
      pass.setPipeline(this.pipes[k]!)
      pass.dispatchWorkgroups(d[0]!, d[1], d[2])
    })
    pass.setPipeline(this.pipes[4]!)
    this.halves.forEach((g, k) => {
      const side = Math.ceil(Math.max(1, N >> (k + 1)) / 8)
      pass.setBindGroup(0, g)
      pass.dispatchWorkgroups(side, side, 2 * BANDS)
    })
    pass.end()
    device.queue.submit([enc.finish()])
  }

  dispose() {
    this.map.dispose()
    this.texture.destroy()
    for (const b of this.buffers) b.destroy()
  }
}
