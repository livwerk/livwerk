import { parse, type Program } from 'acorn'
import type { Project } from '~/lib/project'
import { check, describe, record, safe, type Release } from './card'

export const message = (e: unknown) => e instanceof Error ? e.message : String(e)
export const semver = (s: unknown): s is string => typeof s === 'string' && /^(?:0|[1-9]\d{0,7})(?:\.(?:0|[1-9]\d{0,7})){2}$/.test(s)
export const validName = (s: unknown): s is string => typeof s === 'string' && s.length <= 140 &&
  /^(?:@[a-z0-9][a-z0-9_.-]*\/)?[a-z0-9][a-z0-9_.-]*$/.test(s) && !['livwerk', 'forge', 'node_modules', 'prototype'].includes(s) && !(s in Object.prototype)
const portable = (s: string) => s.length <= 240 && s.split('/').every(bit => safe(bit) && /^[a-z0-9][a-z0-9_.-]*$/i.test(bit) &&
  !/^(?:package.json|livwerk.source.json|node_modules|(?:con|prn|aux|nul|com\d|lpt\d)(?:\..*)?)$/i.test(bit) && !bit.endsWith('.'))
export const validEntry = (s: string) => portable(s) && s.endsWith('.livwerk.js')
export const parent = (s: string) => s.slice(0, s.lastIndexOf('/') + 1)
export const relative = (from: string, to: string) => './' + '../'.repeat(from.split('/').length - 1) + to
export const increment = (s: string) => s.replace(/\d+$/, n => String(Number(n) + 1))

function path(from: string, spec: string) {
  const bits = from.split('/').slice(0, -1)
  for (const part of spec.split('/')) {
    if (part === '..') check(bits.pop(), 'Path escapes the package: ' + spec)
    else if (part && part !== '.') bits.push(part)
  }
  return bits.join('/')
}

function workspace(files: Project['files'], spec: string) {
  for (const [p, text] of Object.entries(files)) {
    if (!p.endsWith('/package.json')) continue
    try {
      const pkg = JSON.parse(text)
      if (typeof pkg.name !== 'string' || !(spec === pkg.name || spec.startsWith(pkg.name + '/'))) continue
      const sub = '.' + spec.slice(pkg.name.length)
      const target = pkg.exports?.[sub] ?? (sub === '.' ? pkg.exports ?? pkg.module ?? pkg.main ?? './index.js' : sub)
      const to = typeof target === 'string' ? target : target?.livwerk ?? target?.import ?? target?.default
      if (typeof to === 'string') return path(p, to)
    } catch {}
  }
}

function resolve(files: Project['files'], from: string, spec: string, main: string) {
  if (spec.startsWith('./') || spec.startsWith('../')) {
    const p = path(from, spec)
    return Object.hasOwn(files, p) ? p : p + '.js'
  }
  if (/^part:[a-z0-9][a-z0-9-]*$/.test(spec)) {
    const base = parent(main) + 'parts/' + spec.slice(5)
    return Object.hasOwn(files, base + '.livwerk.js') ? base + '.livwerk.js' : base + '/part.livwerk.js'
  }
  const target = !spec.includes(':') && workspace(files, spec)
  check(target, 'Use local JS or JSON dependencies. Cannot bundle ' + spec)
  return target
}

export function bundle(project: Pick<Project, 'files' | 'entry'>, entry: string, name: string, version: string, license: string): Release {
  check(validName(name), 'Use a lowercase package name, e.g. @local/lamp.')
  check(semver(version), 'Expected a version like 1.0.0.')
  check(typeof license === 'string' && /^[a-z0-9][a-z0-9.-]{0,63}$/i.test(license), 'Use a single license ID or UNLICENSED.')
  check(validEntry(entry), 'Choose a portable .livwerk.js path without spaces.')
  const files: Project['files'] = {}
  const visiting = new Set<string>()
  const names = new Set<string>()
  const bytes = new TextEncoder()
  let size = 0
  function add(p: string, text: string) {
    check(portable(p) && !names.has(p.toLowerCase()), 'Unsafe or duplicate path: ' + p)
    names.add(p.toLowerCase())
    const n = bytes.encode(text).length
    check(names.size <= 100 && n <= 1_048_576 && (size += n) <= 4_000_000, 'Limit: 100 files, 1 MiB each, 4 MB total.')
    files[p] = text
  }
  function visit(file: string): Program | undefined {
    check(!visiting.has(file), 'Circular import: ' + file)
    if (Object.hasOwn(files, file)) return
    const code = project.files[file]
    check(portable(file) && typeof code === 'string' && /\.(m?js|json)$/.test(file), 'Missing or unsupported file: ' + file)
    check(code.length <= 1_048_576 && names.size + visiting.size < 100, 'Source package too large.')
    if (file.endsWith('.json')) {
      JSON.parse(code)
      add(file, code)
      return
    }
    visiting.add(file)
    let last = ''
    const tree = parse(code, { sourceType: 'module', ecmaVersion: 'latest', onToken(token) {
      check(last !== 'import' || token.type.label !== '(', 'Dynamic imports cannot be packaged.')
      last = token.type.label
    } })
    let text = code
    for (const node of [...tree.body].reverse()) {
      if (node.type !== 'ImportDeclaration' && node.type !== 'ExportAllDeclaration' && node.type !== 'ExportNamedDeclaration') continue
      const at = node.source
      if (!at) continue
      const spec = String(at.value)
      if (spec === 'livwerk' || spec === 'forge') continue
      const target = resolve(project.files, file, spec, project.entry)
      visit(target)
      if (!spec.startsWith('.')) text = text.slice(0, at.start) + JSON.stringify(relative(file, target)) + text.slice(at.end)
    }
    visiting.delete(file)
    add(file, text)
    return tree
  }
  const card = describe(visit(entry)!, entry)
  for (const paper of ['LICENSE', 'NOTICE', 'COPYING']) {
    const text = project.files[parent(entry) + paper] ?? project.files[paper]
    if (typeof text === 'string') add(paper, text)
  }
  return { ...card, name, version, license, entry, files }
}

export function registry(r: Release) {
  const { name, version, license, entry, files, title, slots, provide } = r
  const params = Object.fromEntries(r.params.map(({ name, ...p }) => [name, { ...p, default: p.value }]))
  const presets = Object.keys(r.presets)
  const card = {
    format: 1, kind: 'factory', name: entry.split('/').pop()!.split('.')[0], entry, title,
    package: { name, version, import: name, declaredLicense: license },
    params, paramCount: r.params.length, slots, slotCount: Object.keys(slots).length,
    presets, presetCount: presets.length, provide: provide || undefined, derived: false,
  }
  return JSON.stringify({ format: 'livwerk.source/1', packages: [{ cards: [card], files, requires: {} }] }, null, 2)
}

export function unpack(text: string) {
  const data = JSON.parse(text)
  const why = 'Expected a livwerk.source/1 registry with factory cards.'
  check(data?.format === 'livwerk.source/1' && Array.isArray(data.packages) && data.packages.length <= 128, why)
  const items: Release[] = [], errors: string[] = []
  let count = 0, size = 0
  for (const pkg of data.packages) {
    check(record(pkg?.files) && Array.isArray(pkg.cards) && Object.keys(pkg.files).length <= 128, why)
    for (const [p, s] of Object.entries(pkg.files)) check(portable(p) && typeof s === 'string', 'Unsafe file: ' + p)
    for (const card of pkg.cards) {
      check(++count <= 128, 'Too many cards.')
      try {
        check(card?.format === 1 && card.kind === 'factory' && typeof card.entry === 'string' && validEntry(card.entry), why)
        const { name, version, declaredLicense, import: spec } = card.package ?? {}
        check(validName(name) && typeof spec === 'string' && (spec === name || spec.startsWith(name + '/')), why)
        const id = name + spec.slice(name.length).replaceAll('/', '--')
        const item = bundle({ entry: card.entry, files: pkg.files as Project['files'] }, card.entry, id, version, declaredLicense)
        size += Object.values(item.files).reduce((n, s) => n + s.length, 0)
        items.push(item)
      } catch (e) { errors.push(message(e)) }
      check(size <= 12_000_000, 'Registry expands past 12 MB.')
    }
  }
  check(count, why)
  return { items, errors }
}
