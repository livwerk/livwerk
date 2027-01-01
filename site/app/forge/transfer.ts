import type { Block, Outcome } from './protocol'
import { join } from './batches'

export class Frame {
  private parts = new Map<string, Uint8Array>()
  private order: string[] = []
  private last: ArrayBuffer | null = null

  keys() {
    return this.last?.byteLength ? Array.from(this.parts.keys()) : []
  }

  accept({ blocks, glb, ms, split }: Outcome) {
    if (!blocks) {
      ms.sentBytes = ms.glbBytes = glb?.byteLength ?? 0
      this.parts.clear()
      this.order = []
      this.last = null
      return glb
    }
    const before = performance.now()
    const next = new Map<string, Uint8Array>()
    let at = 0
    const buffers = blocks.map(({ key, bytes, length }) => {
      const data = glb ? new Uint8Array(glb, at, length) : bytes ? new Uint8Array(bytes) : next.get(key) ?? this.parts.get(key)
      if (!data?.byteLength) throw new Error('Missing preview data')
      at += data.byteLength
      next.set(key, data)
      return data
    })
    ms.sentBytes = glb?.byteLength ?? blocks.reduce((n, b) => n + (b.bytes?.byteLength ?? 0), 0)
    ms.reusedBlocks = glb ? 0 : blocks.filter(b => !b.bytes).length
    ms.blocks = blocks.length
    const same = this.last?.byteLength && this.order.length === blocks.length && blocks.every((b, i) => b.key === this.order[i])
    const data = glb ?? (same ? this.last! : split ? join(buffers.map(b => b.buffer as ArrayBuffer)) : this.patch(blocks, buffers, at))
    if (!split && !glb && !same) {
      at = 0
      for (const [i, b] of buffers.entries()) {
        next.set(blocks[i]!.key, new Uint8Array(data, at, b.byteLength))
        at += b.byteLength
      }
    }
    this.order = blocks.map(b => b.key)
    this.parts = next
    this.last = data
    ms.glbBytes = data.byteLength
    ms.assemble = performance.now() - before
    return data
  }

  private patch(blocks: Block[], buffers: Uint8Array[], length: number) {
    const stable = this.last?.byteLength === length && blocks.some((b, i) => b.key === this.order[i])
    const next = new Uint8Array(stable ? this.last!.slice(0) : new ArrayBuffer(length))
    let at = 0
    for (const [i, part] of buffers.entries()) {
      if (!stable || this.order[i] !== blocks[i]!.key || part.byteOffset !== at || part.buffer !== this.last) next.set(part, at)
      at += part.length
    }
    return next.buffer
  }
}
