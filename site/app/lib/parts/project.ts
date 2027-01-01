import { bundle } from '~/lib/market/bundle'
import type { Release } from '~/lib/market/card'
import type { Project } from '~/lib/project'
import { address, identifier, load, type Param, type Part, type PartCard } from './directory'

interface Package {
  cards: PartCard[]
  files: Record<string, string>
  requires: Record<string, string>
  origins?: Record<string, { registry: string; digest: string }>
}
type Source = { registry: string; digest: string }

async function open(source: Source, name: string) {
  const { repo, commit, owner } = address(source.registry)
  const data = await load(repo, commit, 'registry.json', source.digest) as { format?: string; packages?: Package[] }
  const pkg = data.format === 'livwerk.source/1' ? data.packages?.find((p) => p.cards[0]?.package.name === name) : undefined
  if (!pkg || !name.startsWith('@' + owner + '/')) throw new Error(name + ' is not available in ' + source.registry)
  return pkg
}

async function collect(source: Source, name: string, found = new Map<string, Package>()) {
  if (found.has(name)) return found
  const pkg = await open(source, name)
  found.set(name, pkg)
  for (const dep of Object.keys(pkg.requires)) await collect(pkg.origins?.[dep] ?? source, dep, found)
  return found
}

async function gather(parts: Part[]) {
  const found = new Map<string, Package>()
  for (const part of parts) await collect(part.listing, part.card.package.name, found)
  const files: Project['files'] = {}
  const folders = new Map<string, string>()
  for (const [name, pkg] of found) {
    const [scope, leaf] = name.slice(1).split('/') as [string, string]
    const folder = 'packages/' + ([...folders.values()].includes('packages/' + leaf + '/') ? scope + '-' + leaf : leaf) + '/'
    folders.set(name, folder)
    const exports = Object.fromEntries(pkg.cards.map((c) => ['.' + c.package.import.slice(name.length), './' + c.entry]))
    const { version, declaredLicense: license } = pkg.cards[0]!.package
    files[folder + 'package.json'] = JSON.stringify({ name, version, license, private: true, exports }, null, 2) + '\n'
    for (const [path, text] of Object.entries(pkg.files)) files[folder + path] = text
  }
  return { files, folders }
}

const usable = (p: Param) => !p.locked && ['number', 'int', 'enum', 'color', 'bool', 'text'].includes(p.type) && (p.value ?? p.default) !== undefined
function knobs(params: Record<string, Param>) {
  return Object.entries(params).filter(([, p]) => usable(p)).map(([name, p]) => {
    const { min, max, step, of, unit, note } = p
    const body = Object.entries({ value: p.value ?? p.default, min, max, step, of, unit, note }).filter(([, v]) => v !== undefined)
    return '  ' + (/^[a-z_$][\w$]*$/i.test(name) ? name : JSON.stringify(name)) + ': { ' + body.map(([k, v]) => k + ': ' + JSON.stringify(v)).join(', ') + ' },'
  })
}

export function usage(part: Part, swap?: { slot: string; part: Part }) {
  const name = identifier(part.spec)
  let other = swap ? identifier(swap.part.spec) : ''
  if (other === name) other += '2'
  const derived = swap ? name + '.derive({ slots: { ' + swap.slot + ': ' + other + ' } })' : name
  return {
    derived,
    imports: ['import ' + name + ' from ' + JSON.stringify(part.spec), ...(swap ? ['import ' + other + ' from ' + JSON.stringify(swap.part.spec)] : [])],
  }
}

export async function playable(part: Part, swap?: { slot: string; part: Part }): Promise<Project> {
  const { files } = await gather(swap ? [part, swap.part] : [part])
  const { imports, derived } = usage(part, swap)
  const lines = knobs(part.card.params ?? {})
  const main = lines.length
    ? ['import { params } from "livwerk"', ...imports, '', derived + '(params({', ...lines, '}))', '']
    : [...imports, '', derived + '()', '']
  const entry = 'main.livwerk.js'
  const sheet = { name: part.spec.split('/').pop(), private: true, workspaces: ['packages/*'], livwerk: { entry: './' + entry } }
  return { name: part.title, entry, vars: {}, files: { [entry]: main.join('\n'), 'package.json': JSON.stringify(sheet, null, 2) + '\n', ...files }, from: 'part:' + part.spec }
}

export async function release(part: Part): Promise<Release> {
  const { files, folders } = await gather([part])
  const { name, version, declaredLicense } = part.card.package
  const entry = folders.get(name)! + part.card.entry
  return bundle({ entry, files }, entry, name + part.spec.slice(name.length).replaceAll('/', '--'), version, declaredLicense)
}
