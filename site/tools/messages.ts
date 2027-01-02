import { readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { basename, join } from 'node:path'
import { type Node, parse } from 'acorn'

type Part = string | null
type Row = { text: string; from: string }

const site = join(import.meta.dir, '..')
const src = join(site, '../apps/forge/src'), mesh = join(site, '../apps/forge-mesh/src')
const han = /[\u4e00-\u9fff]/
const MOST = 32
const SKIP = /^(blend|fbx|reel|cmd_film|cmd_reel|help|serve|cli|vary|fit|live|usda|cards|card_|cmd_card|lock|bale|talk|steps|describe|figure|cmd_ref|refcam|cmd_blend|gpu|main|sheet|still|outro|cmd_anim|cmd_rig|cmd_char|cmd_clip|cmd_morph|cmd_pose|gltf_in|glb_in|model_in|import|obj|types|sections|digest|version|voice|studio|inspect|print|compare|npz|exr|kd)/

const join2 = (a: Part[][], b: Part[][]) => a.flatMap((x) => b.map((y) => [...x, ...y])).slice(0, MOST)

const pieces = (n: any): Part[][] => {
  if (n.type === 'Literal') return [[typeof n.value === 'string' ? n.value : null]]
  if (n.type === 'TemplateLiteral') return n.quasis.reduce((all: Part[][], q: any, i: number) => join2(join2(all, [[q.value.cooked]]), i < n.expressions.length ? pieces(n.expressions[i]) : [[]]), [[]])
  if (n.type === 'BinaryExpression' && n.operator === '+') return join2(pieces(n.left), pieces(n.right))
  if (n.type === 'ConditionalExpression') return [...pieces(n.consequent), ...pieces(n.alternate)]
  if (n.type === 'LogicalExpression' && n.operator !== '&&') return [...pieces(n.left), ...pieces(n.right)]
  if (n.type === 'ParenthesizedExpression') return pieces(n.expression)
  return [[null]]
}

const shown = (parts: Part[]): string => {
  let n = 0
  let out = ''
  let hole = false
  for (const p of parts) {
    if (p === null) {
      if (!hole) out += `{${++n}}`
      hole = true
    } else if (p !== '') {
      out += p
      hole = false
    }
  }
  return out
}

const texts = (n: any): boolean => n.type === 'Literal' ? typeof n.value === 'string' : n.type === 'TemplateLiteral' || (n.type === 'BinaryExpression' && n.operator === '+') || n.type === 'ConditionalExpression' || (n.type === 'LogicalExpression' && n.operator !== '&&')

const kit = (file: string): Row[] => {
  const code = readFileSync(file, 'utf8')
  const out: Row[] = []
  const walk = (n: any, top: boolean): void => {
    if (!n || typeof n.type !== 'string') return
    const own = texts(n)
    if (own && top) for (const p of pieces(n)) if (han.test(shown(p))) out.push({ text: shown(p), from: `${basename(file)}:${n.loc.start.line}` })
    for (const [k, v] of Object.entries(n)) {
      if (k === 'loc') continue
      const inner = own && ['left', 'right', 'consequent', 'alternate', 'expressions', 'quasis'].includes(k)
      for (const x of Array.isArray(v) ? v : [v]) if (x && typeof x === 'object') walk(x, !(inner && texts(x)))
    }
  }
  walk(parse(code, { ecmaVersion: 'latest', sourceType: 'script', locations: true }) as Node, true)
  return out
}

const rust = (file: string): Row[] => {
  const out: Row[] = []
  readFileSync(file, 'utf8').split('\n').forEach((line, i) => {
    for (const m of line.matchAll(/"((?:[^"\\]|\\.)*)"/g)) {
      if (!han.test(m[1] as string)) continue
      const before = line.slice(0, m.index)
      if (/\.(opt|arg|ret|example|field)\((?:"(?:[^"\\]|\\.)*",\s*)*$|command\([^)]*$|voice::lap\($|cry!\($|tell!\($|expect\($/.test(before)) continue
      let n = 0
      const text = (m[1] as string).replace(/\\n/g, '\n').replace(/\\"/g, '"').replace(/\\\\/g, '\\').replace(/\{\{/g, '\u0001').replace(/\}\}/g, '\u0002').replace(/\{[^{}]*\}/g, () => `{${++n}}`).replace(/(\{\d+\})(?:\{\d+\})+/g, '$1').replaceAll('\u0001', '{').replaceAll('\u0002', '}')
      out.push({ text, from: `${basename(file)}:${i + 1}` })
    }
  })
  return out
}

const rows: Row[] = []
const kitDir = join(src, 'kit')
for (const f of readdirSync(kitDir)) if (f.endsWith('.js') && f !== 'film.js') rows.push(...kit(join(kitDir, f)))
rows.push(...kit(join(src, 'script.js')))
for (const dir of [src, mesh]) for (const f of readdirSync(dir)) if (f.endsWith('.rs') && !SKIP.test(f)) rows.push(...rust(join(dir, f)))

rows.push(...rust(join(site, '../core/mesh/src/check.rs')))

const all = new Map<string, string[]>()
for (const r of rows) all.set(r.text, [...(all.get(r.text) ?? []), r.from])
const [, , locale = 'en', out] = process.argv
const book = JSON.parse(readFileSync(join(site, `app/forge/engine/${locale}.json`), 'utf8')) as Record<string, string>
const missing = [...all].filter(([t]) => book[t] === undefined)
const stale = Object.keys(book).filter((t) => !all.has(t))
const count = (l: [string, string[]][], js: boolean) => l.filter(([, f]) => (f[0] as string).includes('.js') === js).length
console.log(`${locale}: ${all.size - missing.length}/${all.size} (kit ${count([...all], true) - count(missing, true)}/${count([...all], true)}, rust ${count([...all], false) - count(missing, false)}/${count([...all], false)}), stale ${stale.length}`)
if (out) writeFileSync(out, JSON.stringify({ missing: Object.fromEntries(missing), stale }, null, 1))
