import type { Block } from './protocol'

const decode = new TextDecoder()
const hash = crypto.subtle?.digest.bind(crypto.subtle)
const max = 512 * 1024

function boundaries(data: Uint8Array) {
  const size = new DataView(data.buffer, data.byteOffset).getUint32(12, true)
  const bin = 28 + size
  const offsets = [0]
  if (bin >= data.length) return offsets
  offsets.push(bin)
  const doc = JSON.parse(decode.decode(data.subarray(20, 20 + size)))
  const views = (doc.bufferViews ?? []) as { byteOffset?: number; byteLength: number; buffer?: number }[]
  const step = Math.min(65536, Math.max(1024, data.byteLength / 48))
  for (const view of views) {
    if (view.buffer) continue
    const start = bin + (view.byteOffset ?? 0)
    const last = offsets[offsets.length - 1]!
    if (start <= last || start >= data.length) continue
    if (view.byteLength >= step / 4 || start - last >= step) offsets.push(start)
  }
  return offsets
}

export async function diff(data: Uint8Array, reuse: string[]): Promise<Block[] | undefined> {
  if (!hash || data.byteLength < 1024) return
  const prior = new Set(reuse)
  const spans: Uint8Array[] = []
  const offsets = boundaries(data)
  for (const [i, at] of offsets.entries()) {
    const end = offsets[i + 1] ?? data.length
    for (let p = at; p < end; p += max) spans.push(data.subarray(p, Math.min(p + max, end)))
  }
  const blocks: Block[] = []
  for (let i = 0; i < spans.length; i += 16) {
    const keys = await Promise.all(spans.slice(i, i + 16).map(async span => {
      const digest = await hash('SHA-256', span as Uint8Array<ArrayBuffer>)
      return new Uint32Array(digest).join('.')
    }))
    for (const [j, key] of keys.entries()) {
      const span = spans[i + j]!
      if (!reuse.length) blocks.push({ key, length: span.length })
      else if (prior.has(key)) blocks.push({ key })
      else {
        blocks.push({ key, bytes: span.slice().buffer })
        prior.add(key)
      }
    }
  }
  return blocks
}
