import type { Expression, Program } from 'acorn'
import type { ForgeParam, ForgeVar } from '~/forge/types'

export type Values = Record<string, ForgeVar>
export interface Card {
  title: string
  note: string
  provide: string
  slots: Record<string, { type: string; note?: string; match?: Record<string, number> }>
  params: ForgeParam[]
  presets: Record<string, Values>
}
export interface Release extends Card {
  name: string
  version: string
  license: string
  entry: string
  files: Record<string, string>
}
export const key = (r: Pick<Release, 'name' | 'version'>) => r.name + '@' + r.version
export const newest = (a: Release, b: Release) => b.version.localeCompare(a.version, 'en', { numeric: true })
export const same = (a: Release, b: Release) => a.entry === b.entry && a.license === b.license &&
  Object.keys(a.files).length === Object.keys(b.files).length && Object.entries(a.files).every(([p, text]) => b.files[p] === text)
export const record = (x: unknown): x is Record<string, unknown> => !!x && typeof x === 'object' && !Array.isArray(x)
export const scalar = (x: unknown): x is ForgeVar => typeof x === 'boolean' || Number.isFinite(x) || (typeof x === 'string' && x.length <= 2048)
export const safe = (s: string) => !!s && s.length <= 100 && !(s in Object.prototype) && s !== 'prototype' && !/[\x00-\x1f]/.test(s)
export function check(ok: unknown, why: string): asserts ok {
  if (!ok) throw new Error(why)
}

function literal(e: Expression, depth = 0): unknown {
  const why = 'Use a literal part card (no variables, spreads or computed fields).'
  check(depth < 15, why)
  if (e.type === 'Literal' && (scalar(e.value) || e.value === null)) return e.value
  if (e.type === 'UnaryExpression' && e.operator === '-' && e.argument.type === 'Literal' && typeof e.argument.value === 'number') return -e.argument.value
  if (e.type === 'ArrayExpression') return e.elements.map(x => {
    check(x && x.type !== 'SpreadElement', why)
    return literal(x, depth + 1)
  })
  check(e.type === 'ObjectExpression', why)
  const out: Record<string, unknown> = Object.create(null)
  for (const prop of e.properties) {
    check(prop.type === 'Property' && prop.kind === 'init' && !prop.computed, why)
    const k = prop.key.type === 'Identifier' ? prop.key.name : prop.key.type === 'Literal' ? prop.key.value : null
    check(typeof k === 'string' && safe(k) && !(k in out), why)
    out[k] = literal(prop.value as Expression, depth + 1)
  }
  return out
}

export function fits(p: ForgeParam, value: ForgeVar) {
  if (p.of) return p.of.includes(value)
  if (typeof p.value !== typeof value) return false
  if (p.type === 'color') return /^#[\da-f]{6}$/i.test(String(value))
  if (typeof value !== 'number') return true
  if (p.type === 'int' && (value - (p.min ?? 0)) % p.step!) return false
  return Number.isFinite(value) && value >= (p.min ?? -Infinity) && value <= (p.max ?? Infinity)
}

export function mismatch(card: Card, values: Values) {
  for (const [name, value] of Object.entries(values)) {
    const p = card.params.find(p => p.name === name)
    if (!p || !scalar(value) || !fits(p, value)) return 'Incompatible override: ' + name
  }
  return ''
}

function parameter(name: string, raw: unknown): ForgeParam {
  const why = 'Invalid or unsupported parameter: ' + name
  const d: Record<string, unknown> = record(raw) ? raw : { value: raw }
  const { value, of, min, max, step } = d
  check(name !== 'preset' && scalar(value), why)
  check(of === undefined || (Array.isArray(of) && of.length <= 256 && of.every(scalar)), why)
  check(min === undefined || (typeof min === 'number' && Number.isFinite(min)), why)
  check(max === undefined || (typeof max === 'number' && Number.isFinite(max)), why)
  check(step === undefined || (typeof step === 'number' && Number.isFinite(step) && step > 0), why)
  check(min === undefined || max === undefined || min < max, why)
  const type = of ? 'enum' : typeof value === 'number' ? (step && [value, min ?? 0, max ?? 0, step].every(Number.isInteger) ? 'int' : 'number')
    : typeof value === 'boolean' ? 'bool' : /^#[\da-f]{6}$/i.test(value) ? 'color' : 'text'
  const p: ForgeParam = { name, type, value, min, max, step, of }
  for (const k of ['unit', 'note', 'role'] as const) if (typeof d[k] === 'string') p[k] = d[k]
  check(fits(p, value), why)
  return p
}

export function describe(tree: Program, file: string): Card {
  const why = 'Expected export const part = { … } and a default factory in ' + file
  let raw: unknown
  for (const node of tree.body) {
    if (node.type !== 'ExportNamedDeclaration' || node.declaration?.type !== 'VariableDeclaration' || node.declaration.kind !== 'const') continue
    const first = node.declaration.declarations[0]
    if (first?.id.type === 'Identifier' && first.id.name === 'part' && first.init) raw = literal(first.init)
  }
  check(record(raw) && tree.body.some(n => n.type === 'ExportDefaultDeclaration'), why)
  const { name, note, provide = raw.provides, params = {}, presets = {}, slots = {} } = raw
  check(record(params) && Object.keys(params).length <= 128 && record(presets) && record(slots), why)
  const card: Card = {
    title: typeof name === 'string' && name.trim() ? name : file.split('/').pop()!,
    note: typeof note === 'string' ? note : '', provide: typeof provide === 'string' ? provide : '',
    slots: {}, params: Object.entries(params).map(([n, d]) => parameter(n, d)), presets: {},
  }
  for (const [name, set] of Object.entries(presets)) {
    check(record(set) && !mismatch(card, set as Values), 'Invalid preset: ' + name)
    card.presets[name] = set as Values
  }
  for (const [name, slot] of Object.entries(slots)) {
    check(record(slot) && typeof slot.type === 'string', 'Invalid slot: ' + name)
    card.slots[name] = { type: slot.type, note: typeof slot.note === 'string' ? slot.note : undefined }
    if (record(slot.match) && Object.values(slot.match).every(Number.isFinite)) card.slots[name]!.match = slot.match as Record<string, number>
  }
  return card
}
