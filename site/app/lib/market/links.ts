import type { Project } from '~/lib/project'
import { isScript } from '~/lib/project'
import { message, relative, semver, validName } from './bundle'
import { check, key, mismatch, record, safe, scalar, type Release, type Values } from './card'

export interface Link {
  id: string
  name: string
  version: string
  pinned: boolean
  values: Values
}
export const prefix = (id: string) => 'packages/lw-' + id + '/'
export const lockPath = (id: string) => prefix(id) + 'link.json'
export const instance = (id: string) => 'Asset_' + id
const format = (x: unknown) => JSON.stringify(x, null, 2) + '\n'
export function factory(path: string, values: Values) {
  return 'import Original from "./' + path + '"\nexport default Original.derive(' + JSON.stringify(values) + ')\n'
}
function mount(r: Release, link: Link) {
  const problem = mismatch(r, link.values)
  check(!problem, problem)
  const base = prefix(link.id)
  const files: Project['files'] = {
    [base + 'package.json']: format({ name: '@market/lw-' + link.id, version: r.version, private: true, license: r.license,
      exports: { '.': './src/' + r.entry, './instance': './instance.js' } }),
    [base + 'instance.js']: factory('src/' + r.entry, link.values),
    [lockPath(link.id)]: format(link),
  }
  for (const [p, text] of Object.entries(r.files)) {
    const path = ['LICENSE', 'NOTICE', 'COPYING'].includes(p) ? p + '.txt' : 'src/' + p
    files[base + path] = text
  }
  return files
}
function snippet(entry: string, id: string) {
  const spec = relative(entry, prefix(id) + 'instance.js')
  return '\n;import ' + instance(id) + ' from ' + JSON.stringify(spec) + '\n' + instance(id) + '()\n'
}
export function insert(project: Project, r: Release, values: Values, pinned: boolean) {
  const { entry, files } = project
  const id = Array.from(crypto.getRandomValues(new Uint8Array(6)), n => n.toString(16).padStart(2, '0')).join('')
  const source = files[entry]
  check(typeof source === 'string' && isScript(entry), 'Select a project with a script entry.')
  check(!source.includes(instance(id)) && !Object.keys(files).some(p => p.startsWith(prefix(id)) || prefix(id).startsWith(p + '/')), 'Package path already taken.')
  const link: Link = { id, name: r.name, version: r.version, pinned, values }
  return { ...files, ...mount(r, link), [entry]: source + snippet(entry, id) }
}
function decode(text: string, id: string): Link {
  const l = JSON.parse(text)
  check(l.id === id && validName(l.name) && semver(l.version) && typeof l.pinned === 'boolean' && record(l.values) &&
    Object.entries(l.values).every(([k, v]) => safe(k) && scalar(v)), 'Invalid link: ' + id)
  const { name, version, pinned, values } = l
  return { id, name, version, pinned, values }
}
function inspect(project: Project, link: Link, current?: Release) {
  if (!current) return 'Version not in this library. Import the exact release to reconnect.'
  const { files, entry } = project
  const base = prefix(link.id)
  if (entry.startsWith(base) || !files[entry]?.includes(JSON.stringify(relative(entry, base + 'instance.js')))) return 'Missing import in project entry.'
  const expected = mount(current, link)
  for (const p of Object.keys(files)) if (p.startsWith(base) && !(p in expected)) return 'Extra file: ' + p
  for (const [p, text] of Object.entries(expected)) if (files[p] !== text) return 'Edited or missing: ' + p
  return ''
}
export interface Row {
  link: Link
  versions: Release[]
  current?: Release
  issue: string
  pending?: Release
  incompatible?: string
}
export function references(project: Project, library: Release[]) {
  const errors: string[] = []
  const rows: Row[] = []
  for (const p of Object.keys(project.files)) {
    const id = /^packages\/lw-([a-f0-9]{12})\/link\.json$/.exec(p)?.[1]
    if (!id) continue
    try {
      const link = decode(project.files[p]!, id)
      const versions = library.filter(r => r.name === link.name)
      const current = versions.find(r => key(r) === key(link))
      const issue = inspect(project, link, current)
      const latest = versions[0]
      const pending = latest && current && current !== latest ? latest : undefined
      rows.push({ link, versions, current, issue, pending, incompatible: pending && mismatch(pending, link.values) })
    } catch (e) { errors.push(p + ': ' + message(e)) }
  }
  return { rows, errors }
}
export function replace(project: Project, row: Row, next: Release, pinned: boolean, values = row.link.values) {
  const { link, current } = row
  const problem = inspect(project, link, current)
  check(!problem && next.name === link.name, problem || 'Package mismatch.')
  const files = { ...project.files }
  for (const p of Object.keys(files)) if (p.startsWith(prefix(link.id))) delete files[p]
  const updated = { ...link, pinned, values, version: next.version }
  return { ...files, ...mount(next, updated) }
}
export function unlink(project: Project, row: Row, remove: boolean) {
  const { entry } = project, files = { ...project.files }
  const { link } = row
  check(files[lockPath(link.id)] === format(link), 'Link changed. Refresh and retry.')
  delete files[lockPath(link.id)]
  if (remove) {
    const block = snippet(entry, link.id)
    check(!inspect(project, link, row.current) && files[entry]?.includes(block), 'Edited reference. Detach to keep local code instead.')
    files[entry] = files[entry]!.replace(block, '')
    for (const p of Object.keys(files)) if (p.startsWith(prefix(link.id))) delete files[p]
  }
  return files
}
