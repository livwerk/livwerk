import { deflateSync, inflateSync, strFromU8, strToU8 } from 'fflate'
import type { Project } from './project'
import { cleanPath } from './project'

const LIMIT = 2_000_000
export const LONG_LINK = 8_000
export const MAX_LINK = 60_000

function toText(bytes: Uint8Array) {
  let s = ''
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000))
  return btoa(s).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '')
}

function toBytes(text: string) {
  const s = atob(text.replace(/-/g, '+').replace(/_/g, '/'))
  return Uint8Array.from(s, (c) => c.charCodeAt(0))
}

export function packLink(p: Project) {
  const body = JSON.stringify({ n: p.name, e: p.entry, f: p.files, v: p.vars })
  return '#p1=' + toText(deflateSync(strToU8(body), { level: 9, mem: 9 }))
}

export function readLink(hash: string): Project | null {
  if (!hash.startsWith('#p1=')) return null
  const raw = JSON.parse(strFromU8(inflateSync(toBytes(hash.slice(4)), { out: new Uint8Array(LIMIT) }))) as { n?: unknown; e?: unknown; f?: unknown; v?: unknown }
  if (!raw.f || typeof raw.f !== 'object') throw new Error('files')
  const files: Record<string, string> = {}
  for (const [k, v] of Object.entries(raw.f)) {
    const path = cleanPath(k)
    if (path && typeof v === 'string') files[path] = v
  }
  const entry = cleanPath(String(raw.e ?? ''))
  if (!(entry in files)) throw new Error('entry')
  const vars = Object.fromEntries(Object.entries((raw.v ?? {}) as object).filter(([, v]) => ['number', 'string', 'boolean'].includes(typeof v)))
  return { name: String(raw.n ?? '').slice(0, 80) || 'shared', entry, files, vars, from: 'link' }
}
