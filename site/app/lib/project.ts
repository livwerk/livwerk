import type { ForgeVar } from '~/forge/types'
import { brand } from '~/brand'

export interface Project {
  name: string
  entry: string
  files: Record<string, string>
  vars: Record<string, ForgeVar>
  from?: string
}

export const blank = (): Project => ({
  name: 'untitled',
  entry: brand.entry,
  files: { [brand.entry]: '' },
  vars: {},
})

export const plain = (p: Project): Project => JSON.parse(JSON.stringify(p))

export function cleanPath(raw: string) {
  const out: string[] = []
  for (const bit of raw.replace(/\\/g, '/').split('/')) {
    const s = bit.trim()
    if (!s || s === '.') continue
    if (s === '..') return ''
    if (/[<>:"|?*\u0000-\u001f]/.test(s)) return ''
    out.push(s)
  }
  return out.join('/')
}

export const isScript = (p: string) => /\.m?[jt]s$/.test(p)

export function pickEntry(paths: string[], sheet?: string) {
  try {
    const pkg = JSON.parse(sheet ?? '{}')
    const told = cleanPath(String(pkg.livwerk?.entry ?? pkg.forge?.entry ?? ''))
    if (paths.includes(told)) return told
  } catch {}
  for (const main of [brand.entry, 'main.livwerk.ts', 'main.forge.js', 'main.forge.ts']) {
    if (paths.includes(main)) return main
  }
  const top = paths.filter((p) => /\.(livwerk|forge)\.[jt]s$/.test(p)).sort((a, b) => a.split('/').length - b.split('/').length || a.localeCompare(b))
  return top[0] ?? paths.find(isScript) ?? ''
}
