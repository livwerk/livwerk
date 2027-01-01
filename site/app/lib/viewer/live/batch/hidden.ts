import * as T from 'three/webgpu'
import code from './reduce.wgsl?raw'

const W = 96, H = 54, BYTES = W * H * 4

export class Hidden {
  private pipe: GPUComputePipeline
  private made: GPUBuffer
  private spare: GPUBuffer[] = []
  private grid: Float32Array | null = null
  private matrix = new T.Matrix4()
  private place = new T.Vector3()
  private ahead = new T.Vector3()
  private live = false
  private corner = new T.Vector3()
  private dropped = 0

  constructor(private device: GPUDevice) {
    this.pipe = device.createComputePipeline({ layout: 'auto', compute: { module: device.createShaderModule({ code }), entryPoint: 'main' } })
    this.made = device.createBuffer({ size: BYTES, usage: 128 | 4 })
    for (let i = 0; i < 3; i++) this.spare.push(device.createBuffer({ size: BYTES, usage: 1 | 8 }))
  }

  take(depth: GPUTexture | undefined, view: T.Matrix4, camera: T.Camera) {
    const into = depth && this.spare.pop()
    if (!into) return
    const { device } = this, enc = device.createCommandEncoder(), pass = enc.beginComputePass()
    pass.setPipeline(this.pipe)
    pass.setBindGroup(0, device.createBindGroup({ layout: this.pipe.getBindGroupLayout(0), entries: [{ binding: 0, resource: depth.createView() }, { binding: 1, resource: { buffer: this.made } }] }))
    pass.dispatchWorkgroups(W / 8, H / 6)
    pass.end()
    enc.copyBufferToBuffer(this.made, 0, into, 0, BYTES)
    device.queue.submit([enc.finish()])
    const matrix = view.clone(), place = new T.Vector3().setFromMatrixPosition(camera.matrixWorld), ahead = camera.getWorldDirection(new T.Vector3())
    into.mapAsync(1).then(() => {
      this.grid = new Float32Array(into.getMappedRange().slice(0))
      into.unmap()
      this.matrix.copy(matrix)
      this.place.copy(place)
      this.ahead.copy(ahead)
      this.spare.push(into)
    }, () => {})
  }

  aim(camera: T.Camera) {
    const at = new T.Vector3().setFromMatrixPosition(camera.matrixWorld)
    this.live = !!this.grid && at.distanceTo(this.place) < 0.25 && camera.getWorldDirection(new T.Vector3()).dot(this.ahead) > 0.9985
    this.dropped = 0
  }

  get count() {
    return this.dropped
  }

  covers(center: T.Vector3, radius: number) {
    if (!this.live) return false
    let x0 = Infinity, x1 = -Infinity, y0 = Infinity, y1 = -Infinity, near = 0
    const e = this.matrix.elements
    for (let i = 0; i < 8; i++) {
      const v = this.corner.set(center.x + (i & 1 ? radius : -radius), center.y + (i & 2 ? radius : -radius), center.z + (i & 4 ? radius : -radius))
      const w = e[3]! * v.x + e[7]! * v.y + e[11]! * v.z + e[15]!
      if (w < 0.05) return false
      const x = (e[0]! * v.x + e[4]! * v.y + e[8]! * v.z + e[12]!) / w, y = (e[1]! * v.x + e[5]! * v.y + e[9]! * v.z + e[13]!) / w
      near = Math.max(near, (e[2]! * v.x + e[6]! * v.y + e[10]! * v.z + e[14]!) / w)
      x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = Math.max(y1, y)
    }
    if (x0 < -0.98 || x1 > 0.98 || y0 < -0.98 || y1 > 0.98) return false
    const a = Math.max(0, Math.floor((x0 * 0.5 + 0.5) * W) - 1), b = Math.min(W - 1, Math.floor((x1 * 0.5 + 0.5) * W) + 1)
    const c = Math.max(0, Math.floor((0.5 - y1 * 0.5) * H) - 1), d = Math.min(H - 1, Math.floor((0.5 - y0 * 0.5) * H) + 1)
    for (let y = c; y <= d; y++) for (let x = a; x <= b; x++) if (this.grid![y * W + x]! <= near) return false
    this.dropped++
    return true
  }

  dispose() {
    this.made.destroy()
    for (const s of this.spare) s.destroy()
  }
}
