import { strFromU8, strToU8, unzipSync, zipSync } from 'fflate'
import type { Project } from './project'
import { cleanPath, pickEntry } from './project'

const TEXT = /\.(m?js|ts|json|md|txt|svg|csv|toml|lock|css|obj)$/i
const SKIP = /(^|\/)(\.git|node_modules\/\.cache|__MACOSX|\.DS_Store)(\/|$)/
const MAX = 20_000_000

export function packZip(p: Project) {
  return zipSync(Object.fromEntries(Object.entries(p.files).map(([k, v]) => [k, strToU8(v)])), { level: 6 })
}

function common(paths: string[]) {
  const heads = new Set(paths.map((p) => p.split('/')[0]))
  return heads.size === 1 && paths.every((p) => p.includes('/')) ? [...heads][0] + '/' : ''
}

function build(name: string, raw: Record<string, string>): Project | null {
  const paths = Object.keys(raw)
  const cut = common(paths)
  const files: Record<string, string> = {}
  for (const p of paths) {
    const path = cleanPath(p.slice(cut.length))
    if (path) files[path] = raw[p]!
  }
  const entry = pickEntry(Object.keys(files), files['package.json'])
  return entry ? { name, entry, files, vars: {}, from: 'file' } : null
}

export async function readFiles(list: File[]): Promise<{ project: Project | null; skipped: string[] }> {
  const raw: Record<string, string> = {}
  const skipped: string[] = []
  let total = 0
  const take = (path: string, size: number, text: () => string) => {
    if (SKIP.test(path) || path.endsWith('/')) return
    total += size
    if (!TEXT.test(path) || total > MAX) skipped.push(path)
    else raw[path] = text()
  }
  for (const f of list) {
    if (/\.zip$/i.test(f.name)) {
      const inside = unzipSync(new Uint8Array(await f.arrayBuffer()), { filter: (e) => e.originalSize < MAX && !SKIP.test(e.name) })
      for (const [path, bytes] of Object.entries(inside)) take(path, bytes.length, () => strFromU8(bytes))
    } else {
      const text = await f.text()
      take(f.webkitRelativePath || f.name, f.size, () => text)
    }
  }
  const name = (list[0]?.name ?? 'imported').replace(/(\.(livwerk|forge))?\.[^.]+$/, '')
  return { project: build(name, raw), skipped }
}

export function save(name: string, data: BlobPart, type: string) {
  const url = URL.createObjectURL(new Blob([data], { type }))
  const a = Object.assign(document.createElement('a'), { href: url, download: name })
  a.click()
  setTimeout(() => URL.revokeObjectURL(url), 10_000)
}
