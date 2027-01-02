import * as T from 'three/webgpu'
import { cameraPosition, float, instanceIndex, mix, normalize, positionGeometry, positionWorld, smoothstep, texture, transformNormalToView, uniform, varying, vec3, wgslFn } from 'three/tsl'
import type { Live } from '../live'
import code from './school.wgsl?raw'

export interface SchoolOptions { count: number; groups?: number; low: [number, number, number]; high: [number, number, number]; size?: number; back?: number; belly?: number }

const head = 'state: texture_2d<f32>, i: u32, p: vec3f, size: f32'
const body = (out: string) => `{
  let at = vec2i(i32(i) % 256, (i32(i) / 256) * 2);
  let a = textureLoad(state, at, 0);
  let b = textureLoad(state, at + vec2i(0, 1), 0);
  let f = normalize(b.xyz + vec3f(0.0, 0.0, 1e-4));
  let s = normalize(cross(vec3f(0.0, 1.0, 0.0), f));
  let u = cross(f, s);
  let k = size * (0.7 + 0.6 * a.w);
  let tail = 0.5 - p.z;
  let sway = sin(b.w - tail * 3.4) * tail * tail * 0.2;
  ${out}
}`
const place = wgslFn(`fn school_place(${head}) -> vec3f ${body('return a.xyz + (s * (p.x + sway) + u * p.y + f * p.z) * k;')}`)
const face = wgslFn(`fn school_face(${head}) -> vec3f ${body('return normalize(s * p.x + u * p.y + f * p.z + f * sway * 0.0 * k);')}`)

function fish() {
  const rows: [number, number, number, number][] = [[0.5, 0.005, 0.008, 0], [0.44, 0.035, 0.05, 0.004], [0.32, 0.062, 0.1, 0.006], [0.15, 0.075, 0.135, 0.006], [-0.05, 0.062, 0.12, 0.003], [-0.22, 0.036, 0.075, 0], [-0.34, 0.014, 0.034, 0], [-0.38, 0.008, 0.03, 0]]
  const sides = 8, at: number[] = [], index: number[] = []
  for (const [z, w, h, y] of rows) for (let i = 0; i < sides; i++) {
    const a = i / sides * 2 * Math.PI
    at.push(Math.sin(a) * w, Math.cos(a) * h + y, z)
  }
  for (let r = 0; r + 1 < rows.length; r++) for (let i = 0; i < sides; i++) {
    const a = r * sides + i, b = r * sides + (i + 1) % sides
    index.push(a, a + sides, b, b, a + sides, b + sides)
  }
  const fin = (...p: number[]) => {
    const from = at.length / 3
    at.push(...p)
    for (let i = 1; i + 1 < p.length / 3; i++) index.push(from, from + i, from + i + 1)
  }
  fin(0, 0, -0.33, 0, 0.14, -0.52, 0, 0.02, -0.44, 0, -0.14, -0.52)
  fin(0, 0.12, 0.2, 0, 0.2, 0.02, 0, 0.17, -0.1, 0, 0.1, -0.12)
  fin(0, -0.1, -0.05, 0, -0.17, -0.17, 0, -0.06, -0.24)
  fin(0.06, -0.02, 0.22, 0.17, -0.07, 0.06, 0.06, -0.05, 0.12)
  fin(-0.06, -0.02, 0.22, -0.17, -0.07, 0.06, -0.06, -0.05, 0.12)
  const g = new T.InstancedBufferGeometry()
  g.setAttribute('position', new T.Float32BufferAttribute(at, 3))
  g.setIndex(index)
  g.computeVertexNormals()
  return g
}

export class School {
  readonly mesh: T.Mesh<T.InstancedBufferGeometry, T.MeshStandardNodeMaterial>
  private ask: GPUBuffer
  private state: GPUBuffer
  private texture: GPUTexture
  private map: T.ExternalTexture
  private pipes: GPUComputePipeline[] = []
  private bind: GPUBindGroup
  private fresh = true
  private last = -1
  private stop: () => void

  constructor(live: Live, o: SchoolOptions) {
    const { device } = live, n = Math.min(4096, Math.max(1, Math.round(o.count))), groups = Math.max(1, Math.min(n, o.groups ?? Math.ceil(n / 260)))
    this.ask = device.createBuffer({ size: 64, usage: 64 | 8 })
    this.state = device.createBuffer({ size: n * 32, usage: 128 })
    this.texture = device.createTexture({ size: [256, Math.ceil(n / 256) * 2], format: 'rgba32float', usage: 4 | 8 })
    const layout = device.createBindGroupLayout({ entries: [{ binding: 0, visibility: 4, buffer: {} }, { binding: 1, visibility: 4, buffer: { type: 'storage' } }, { binding: 2, visibility: 4, storageTexture: { format: 'rgba32float' } }] })
    const module = device.createShaderModule({ code })
    for (const entryPoint of ['begin', 'swim', 'show']) this.pipes.push(device.createComputePipeline({ layout: device.createPipelineLayout({ bindGroupLayouts: [layout] }), compute: { module, entryPoint } }))
    this.bind = device.createBindGroup({ layout, entries: [{ binding: 0, resource: { buffer: this.ask } }, { binding: 1, resource: { buffer: this.state } }, { binding: 2, resource: this.texture.createView() }] })
    this.map = new T.ExternalTexture(this.texture as unknown as ConstructorParameters<typeof T.ExternalTexture>[0])
    Object.assign(this.map, { image: { width: 256, height: Math.ceil(n / 256) * 2 }, type: T.FloatType, generateMipmaps: false })
    this.map.minFilter = this.map.magFilter = T.NearestFilter
    const g = fish(), size = o.size ?? 0.24
    g.instanceCount = n
    const material = new T.MeshStandardNodeMaterial({ side: T.DoubleSide, metalness: 0.35, roughness: 0.32 })
    material.name = 'fish'
    const own = { state: texture(this.map), i: instanceIndex, size: uniform(size) }
    material.positionNode = place({ ...own, p: positionGeometry }) as unknown as T.Node<'vec3'>
    const way = varying(face({ ...own, p: vec3(positionGeometry.x.mul(3), positionGeometry.y, 0).add(0.0001) }) as unknown as T.Node<'vec3'>)
    material.normalNode = transformNormalToView(normalize(way))
    const tall = varying(positionGeometry.y), tint = (c: number) => uniform(new T.Color(c)) as unknown as T.Node<'vec3'>
    material.colorNode = mix(mix(tint(o.belly ?? 0xdfe8ea), tint(0xe9c23a), smoothstep(0.018, 0, tall.sub(0.015).abs()).mul(0.7)), tint(o.back ?? 0x28506a), smoothstep(0, 0.07, tall))
    material.emissiveNode = tint(o.belly ?? 0xdfe8ea).mul(smoothstep(40, 0, positionWorld.sub(cameraPosition).length())).mul(float(0.012))
    this.mesh = new T.Mesh(g, material)
    Object.assign(this.mesh, { name: 'fish', frustumCulled: false, castShadow: false, receiveShadow: true, raycast: () => {} })
    this.mesh.userData.still = true
    live.scene.add(this.mesh)
    this.stop = live.every((_, time) => {
      const dt = this.last < 0 ? 0 : Math.min(0.05, Math.max(0, time - this.last)), { x, y, z } = live.camera.position
      this.last = time
      device.queue.writeBuffer(this.ask, 0, new Float32Array([time, dt, n, groups, ...o.low, 0, ...o.high, 0, x, y, z, 1.6]))
      const enc = device.createCommandEncoder(), pass = enc.beginComputePass()
      pass.setBindGroup(0, this.bind)
      for (const p of this.fresh ? this.pipes : this.pipes.slice(1)) {
        pass.setPipeline(p)
        pass.dispatchWorkgroups(Math.ceil(n / 64))
      }
      pass.end()
      device.queue.submit([enc.finish()])
      this.fresh = false
      return live.playing && live.alive
    }, 79)
  }

  dispose() {
    this.stop()
    this.mesh.removeFromParent()
    this.mesh.geometry.dispose()
    this.mesh.material.dispose()
    this.map.dispose()
    this.texture.destroy()
    this.state.destroy()
    this.ask.destroy()
  }
}
