import { existsSync, openSync, readSync, closeSync } from 'node:fs'

export function webpSize(path: string): [number, number] | null {
  if (!existsSync(path)) return null
  const b = Buffer.alloc(30)
  const f = openSync(path, 'r')
  readSync(f, b, 0, 30, 0)
  closeSync(f)
  if (b.toString('latin1', 8, 12) !== 'WEBP') return null
  const kind = b.toString('latin1', 12, 16)
  if (kind === 'VP8X') return [b.readUIntLE(24, 3) + 1, b.readUIntLE(27, 3) + 1]
  if (kind === 'VP8 ') return [b.readUInt16LE(26) & 0x3fff, b.readUInt16LE(28) & 0x3fff]
  if (kind === 'VP8L') {
    const bits = b.readUInt32LE(21)
    return [(bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1]
  }
  return null
}
