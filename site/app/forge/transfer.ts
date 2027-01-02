import type { Block, Outcome } from './protocol'
import { join } from './batches'

export class Frame {
  private history = new Map<string, Uint8Array>()
  private historyBytes = 0
  private parts = new Map<string, Uint8Array>()
  private order: string[] = []
  private last: ArrayBuffer | null = null
  private view = ''

  keys() {
    return [...this.parts, ...this.history].filter(([, data]) => data.byteLength).map(([key]) => key)
  }

  private remember(next: Map<string, Uint8Array>) {
    const limit = 32 * 1024 * 1024
    for (const key of next.keys()) {
      const data = this.history.get(key)
      if (data) {
        this.history.delete(key)
        this.historyBytes -= data.byteLength
      }
    }
    for (const [key, data] of this.parts) {
      if (next.has(key) || !key.startsWith('batch:') || !data.byteLength || data.byteLength > limit) continue
      this.history.set(key, data.buffer === this.last ? data.slice() : data)
      this.historyBytes += data.byteLength
    }
    while (this.historyBytes > limit || this.history.size > 512) {
      const [key, data] = this.history.entries().next().value!
      this.history.delete(key)
      this.historyBytes -= data.byteLength
    }
  }

  accept({ blocks, glb, ms, split, report }: Outcome) {
    if (!blocks) {
      ms.sentBytes = ms.glbBytes = glb?.byteLength ?? 0
      this.remember(new Map())
      this.parts.clear()
      this.order = []
      this.last = null
      return glb
    }
    const before = performance.now()
    const next = new Map<string, Uint8Array>()
    let at = 0
    const buffers = blocks.map(({ key, bytes, length }) => {
      const data = glb ? new Uint8Array(glb, at, length) : bytes ? new Uint8Array(bytes) : next.get(key) ?? this.parts.get(key) ?? this.history.get(key)
      if (!data?.byteLength) throw new Error('Missing preview data')
      at += data.byteLength
      next.set(key, data)
      return data
    })
    ms.sentBytes = glb?.byteLength ?? blocks.reduce((n, b) => n + (b.bytes?.byteLength ?? 0), 0)
    ms.reusedBlocks = glb ? 0 : blocks.filter(b => !b.bytes).length
    ms.blocks = blocks.length
    const view = JSON.stringify(report?.view ?? null)
    const same = this.last?.byteLength && view === this.view && this.order.length === blocks.length && blocks.every((b, i) => b.key === this.order[i])
    const data = glb ?? (same ? this.last! : split ? join(buffers.map(b => b.buffer as ArrayBuffer), report?.view) : this.patch(blocks, buffers, at))
    if (!split && !glb && !same) {
      at = 0
      for (const [i, b] of buffers.entries()) {
        next.set(blocks[i]!.key, new Uint8Array(data, at, b.byteLength))
        at += b.byteLength
      }
    }
    ms.restoredBlocks = blocks.filter(b => !b.bytes && this.history.has(b.key)).length
    this.remember(next)
    this.order = blocks.map(b => b.key)
    this.parts = next
    this.last = data
    this.view = view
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
