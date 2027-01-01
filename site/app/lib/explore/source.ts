import type { Node, Property, Identifier, CallExpression, MemberExpression, VariableDeclarator, ObjectPattern, ExpressionStatement } from 'acorn'
import { scanSite, syntax, visit, type Site } from '../directedit/source'

export interface Position { file: string; line: number; column: number }
export interface Evidence extends Position { code: string }
interface Definition { name: string; scope: Node; expr?: Node; param?: string; table?: boolean; at: Evidence }
interface Use { site: Site; roots: Node[]; edits: Node[]; binding?: Definition; generator?: string }
export interface Analysis {
  binding?: string
  generator?: string
  inputs: Map<Site, Evidence>
  controls: Map<string, Evidence>
  values: Map<string, Evidence>
  edits: Evidence[]
  fields: { key: string; expression: string; controls: string[] }[]
}

const contains = (a: Node, b: Node) => a.start <= b.start && a.end >= b.end
const key = (p: { computed?: boolean; key: Node }) => {
  if (p.computed) return ''
  if (p.key.type === 'Identifier') return (p.key as Identifier).name
  return p.key.type === 'Literal' ? String((p.key as Node & { value:unknown }).value) : ''
}
const member = (m: MemberExpression) => !m.computed && m.property.type === 'Identifier' ? m.property.name : m.property.type === 'Literal' ? String(m.property.value) : ''
const callName = (c: CallExpression) => c.callee.type === 'Identifier' ? c.callee.name : c.callee.type === 'MemberExpression' ? member(c.callee) : ''
const scope = (parents: Node[]) => parents.slice().reverse().find(x => /^(Program|BlockStatement|For.*Statement|.*Function.*)$/.test(x.type))!

export function analyzeFile(file: string, text: string, params: Set<string>, sites: Site[]) {
  const tree = syntax(text)
  const code = (n: Node) => text.slice(n.start, n.end)
  const at = (n: Node): Evidence => ({ file, line:n.loc!.start.line, column:n.loc!.start.column + 1, code:code(n).slice(0, 520) })
  const defs = new Map<string, Definition[]>()
  const uses = new Map<number, Use>(sites.map(site => [site.start, { site, roots:[], edits:[] }]))
  const writes: { name: Identifier; expr: Node }[] = []
  const add = (d: Definition) => {
    const list = defs.get(d.name) ?? []
    list.push(d)
    defs.set(d.name, list)
    return d
  }
  const find = (n: Identifier) => defs.get(n.name)?.filter(d => contains(d.scope,n)).sort((a,b) => b.scope.start - a.scope.start)[0]
  const declarations = new Map<Node,Definition>()
  const declare = (id: Node, expr: Node | undefined, area: Node, decl: Node, factory = false) => {
    const call = expr?.type === 'CallExpression' ? expr as CallExpression : undefined
    const fn = call && callName(call)
    const first = call?.arguments[0]
    if (id.type === 'Identifier') {
      const name = (id as Identifier).name
      const param = fn === 'tune' && first?.type === 'Literal' ? String(first.value) : undefined
      declarations.set(decl,add({ name, scope:area, expr, param, table:fn === 'params' || factory, at:at(decl) }))
    } else if (id.type === 'ObjectPattern') {
      for (const p of (id as ObjectPattern).properties) {
        if (p.type !== 'Property') continue
        const name = p.value.type === 'Identifier' ? p.value.name : p.value.type === 'AssignmentPattern' && p.value.left.type === 'Identifier' ? p.value.left.name : ''
        if (!name) continue
        const k = key(p)
        const prop = first?.type === 'ObjectExpression' && first.properties.find(q => q.type === 'Property' && key(q) === k)
        add({ name, scope:area, expr, param:fn === 'params' || factory ? k : undefined, at:at(prop || p) })
      }
    }
  }
  visit(tree,(node, parents) => {
    const parent = parents.at(-1)
    if (node.type === 'VariableDeclarator') {
      const d = node as VariableDeclarator
      declare(d.id,d.init ?? undefined,scope(parents),node)
    }
    if (/^(ArrowFunctionExpression|FunctionExpression|FunctionDeclaration)$/.test(node.type)) {
      const f = node as Node & { params: Node[] }
      f.params.forEach((id,i) => declare(id,undefined,node,id,!i && parent?.type === 'ExportDefaultDeclaration'))
    }
    if (node.type === 'ExpressionStatement') {
      const e = (node as ExpressionStatement).expression
      const m = e.type === 'CallExpression' ? e.callee : e.type === 'AssignmentExpression' ? e.left : undefined
      if (m?.type === 'MemberExpression' && m.object.type === 'Identifier' && /^(at|center|under|on|pin|inside|against|lay|shift|grow|set|round|bend|taper|twist|look|adjust|material|beside|hang|mirror|wrap)$/.test(member(m))) writes.push({name:m.object,expr:e})
    }
    const use = uses.get(node.start)
    if (!use || node.type !== 'CallExpression' || node.end !== use.site.call.end) return
    use.roots.push(node)
    for (const p of parents.slice().reverse()) {
      if (p.type === 'VariableDeclarator') {
        use.binding = declarations.get(p)
        if (use.binding) break
      }
      if (p.type === 'IfStatement' || p.type === 'ConditionalExpression') use.roots.push((p as Node & {test:Node}).test)
      if (p.type === 'ForStatement') {
        const test = (p as Node & {test?:Node}).test
        if (test) use.roots.push(test)
        use.generator ??= 'for'
      }
      if (p.type === 'AssignmentExpression' && use.site.name === 'group') use.roots.push((p as Node & {right:Node}).right)
      if (p.type !== 'CallExpression') continue
      const c = p as CallExpression
      if (c.end <= use.site.end) use.roots[0] = c
      else if (/^(row|around|both|corners|map|flatMap|forEach|grid|repeat|ring|array|along|pairs|from)$/.test(callName(c))) {
        use.generator ??= callName(c)
        if (c.callee.type === 'MemberExpression') use.roots.push(c.callee.object)
        use.roots.push(...c.arguments.filter(a => !contains(a,node)))
      }
    }
  })
  const bound = new Map<Definition,Use[]>()
  for (const u of uses.values()) if (u.binding) {
    const list = bound.get(u.binding) ?? []
    list.push(u)
    bound.set(u.binding,list)
  }
  for (const w of writes) {
    const d = find(w.name)
    if (d) for (const u of bound.get(d) ?? []) u.edits.push(w.expr)
  }
  const result = new Map<Site,Analysis>()
  for (const u of uses.values()) {
    const inputs = new Map<Site,Evidence>(), controls = new Map<string,Evidence>(), values = new Map<string,Evidence>()
    const collect = (roots: Node[]) => {
      const seen = new Set<Definition>(), names = new Set<string>()
      const control = (name: string, where: Evidence) => {
        names.add(name)
        if (!controls.has(name)) controls.set(name,where)
      }
      const read = (root: Node, depth = 0) => {
        if (depth > 22 || seen.size > 250) return
        visit(root,(node,parents) => {
          const parent = parents.at(-1)
          if (node.type === 'CallExpression') {
            const c = node as CallExpression, first = c.arguments[0]
            if (callName(c) === 'tune' && first?.type === 'Literal') control(String(first.value),at(c))
          }
          if (node.type !== 'Identifier') return
          const ref = node as Identifier
          const m = parent?.type === 'MemberExpression' ? parent as MemberExpression : undefined
          if (m && m.property === node && !m.computed) return
          if (parent?.type === 'Property' && (parent as Property).key === node && !(parent as Property).computed) return
          const d = find(ref)
          if (!d) {
            if (params.has(ref.name)) control(ref.name,at(ref))
            return
          }
          if (d.param) return control(d.param,d.at)
          if (d.table) {
            if (m && member(m)) control(member(m),at(m))
            return
          }
          if (seen.has(d) || d === u.binding) return
          seen.add(d)
          const parts = bound.get(d)
          if (parts) {
            for (const target of parts) if (target !== u) inputs.set(target.site,at(m ?? ref))
          } else if (d.expr) {
            values.set(d.name,d.at)
            read(d.expr,depth + 1)
          }
        })
      }
      for (const root of roots) read(root)
      return [...names]
    }
    collect([...u.roots,...u.edits])
    const fields: Analysis['fields'] = []
    for (const arg of u.site.call.arguments) if (arg.type === 'ObjectExpression') for (const p of arg.properties) {
      if (p.type === 'Property' && /^(size|radius|height|width|depth|top|tube|thick|round|path|outline|profile|sections|section|grow|scale)$/.test(key(p))) {
        fields.push({ key:key(p), expression:code(p.value).slice(0,320), controls:collect([p.value]) })
      }
    }
    result.set(u.site,{ binding:u.binding?.name, generator:u.generator, inputs, controls, values, edits:u.edits.map(at), fields })
  }
  return result
}

export function sources(files: Record<string,string>, names: string[]) {
  const all = new Map<Site,Analysis>()
  const skipped: string[] = []
  const params = new Set(names)
  for (const [file,text] of Object.entries(files)) {
    if (!/\.[cm]?[jt]s$/.test(file)) continue
    try {
      const sites = scanSite(file,text)
      if (sites.length) for (const [s,a] of analyzeFile(file,text,params,sites)) all.set(s,a)
      else if (/from\s*['"]livwerk['"]/.test(text)) skipped.push(file)
    } catch { skipped.push(file) }
  }
  return { all, sites:[...all.keys()], skipped }
}
