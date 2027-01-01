import type { ForgeVar } from '~/forge/types'

export interface Param {
  type: string
  value?: ForgeVar
  default?: ForgeVar
  min?: number
  max?: number
  step?: number
  of?: ForgeVar[]
  unit?: string
  note?: string
  role?: string
  locked?: boolean
}
export interface Slot {
  type: string
  note?: string
  match?: Record<string, number>
}
export interface PartCard {
  title?: string
  note?: string
  entry: string
  provide?: string
  params?: Record<string, Param>
  slots?: Record<string, Slot>
  package: { name: string; version: string; import: string; declaredLicense: string }
}
export interface View {
  preview: string
  tris: number
  size: [number, number, number]
}
export interface Listing {
  registry: string
  digest: string
  official: boolean
  cards: PartCard[]
  requires: Record<string, string>
  views: Record<string, View>
}
export interface Part {
  spec: string
  title: string
  card: PartCard
  view: View
  listing: Listing
}

export const home = 'livwerk/parts'
const branch = 'catalog'
const limit = 8_388_608

export function address(registry: string) {
  const [, repo, commit] = /^github:([\w-]+\/[\w.-]+)#([a-f0-9]{40})$/.exec(registry) ?? []
  if (!repo || !commit) throw new Error('Invalid source: ' + registry)
  return { repo, commit, owner: repo.split('/')[0]!.toLowerCase() }
}

export const mirrors = (repo: string, rev: string, file: string) => [
  `https://raw.githubusercontent.com/${repo}/${rev}/${file}`,
  `https://cdn.jsdelivr.net/gh/${repo}@${rev}/${file}`,
] as const
export const picture = (view: View) => mirrors(home, branch, view.preview)

async function digestOf(data: ArrayBuffer) {
  return Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', data)), (n) => n.toString(16).padStart(2, '0')).join('')
}

export async function load(repo: string, rev: string, file: string, digest?: string): Promise<unknown> {
  let problem: unknown
  for (const url of mirrors(repo, rev, file)) {
    try {
      const reply = await fetch(url, { signal: AbortSignal.timeout(15_000) })
      if (!reply.ok) throw new Error(url + ': HTTP ' + reply.status)
      const data = await reply.arrayBuffer()
      if (data.byteLength > limit) throw new Error(url + ' exceeds 8 MiB')
      if (digest && await digestOf(data) !== digest) throw new Error(url + ' does not match its recorded checksum')
      return JSON.parse(new TextDecoder().decode(data))
    } catch (e) { problem ??= e }
  }
  throw problem
}

let pending: Promise<Part[]> | undefined
export function directory() {
  pending ??= read().catch((e) => {
    pending = undefined
    throw e
  })
  return pending
}

async function read() {
  const data = await load(home, branch, 'index.json') as { format?: string; parts?: Listing[] }
  if (data.format !== 'livwerk.index/1' || !Array.isArray(data.parts)) throw new Error('Unsupported parts directory')
  return data.parts.flatMap((listing) => listing.cards.flatMap((card): Part[] => {
    const spec = card.package.import, view = listing.views[spec]
    return view ? [{ spec, card, view, listing, title: card.title || spec }] : []
  }))
}

export function matches(card: PartCard, slot: Slot) {
  if (!card.provide || card.provide !== slot.type) return false
  return Object.entries(slot.match ?? {}).every(([name, value]) => {
    const p = card.params?.[name]
    return !!p && !p.locked && value >= (p.min ?? -Infinity) && value <= (p.max ?? Infinity) && (!p.of || p.of.includes(value))
  })
}

export const identifier = (spec: string) => {
  const name = spec.split('/').pop()!.replace(/(?:^|[^a-zA-Z0-9]+)([a-zA-Z0-9])/g, (_, c: string) => c.toUpperCase())
  return /^[A-Z]/.test(name) ? name : 'Part' + name
}
