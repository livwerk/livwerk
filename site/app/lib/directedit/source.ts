import { parse, type Node, type CallExpression, type Expression, type ObjectExpression, type Program } from 'acorn'

export interface Site {
  file: string
  line: number
  column: number
  name: string
  binding?: string
  single: boolean
  start: number
  end: number
  call: CallExpression
  code: string
}

const shapes = new Set('box ball sphere torus cylinder cyl rod cone lathe revolve plate extrude slab limb tube pipe ribbon sweep surface loft solid mesh words gem group union subtract intersect'.split(' '))

export function visit(node: Node, fn: (n: Node, parents: Node[]) => void, parents: Node[] = []) {
  fn(node, parents)
  parents.push(node)
  for (const value of Object.values(node)) {
    for (const child of Array.isArray(value) ? value : [value]) {
      if (child && typeof child.type === 'string') visit(child, fn, parents)
    }
  }
  parents.pop()
}

export function syntax(text: string) {
  return parse(text, { ecmaVersion: 'latest', sourceType: 'module', locations: true })
}

export function scanSite(file: string, code: string) {
  let tree: Program
  try { tree = syntax(code) } catch { return [] }
  const imports = new Map<string, string>()
  for (const s of tree.body) {
    if (s.type !== 'ImportDeclaration' || s.source.value !== 'livwerk') continue
    for (const i of s.specifiers) {
      if (i.type === 'ImportSpecifier' && i.imported.type === 'Identifier' && shapes.has(i.imported.name)) imports.set(i.local.name, i.imported.name)
    }
  }
  const sites: Site[] = []
  visit(tree, (node, parents) => {
    if (node.type !== 'CallExpression') return
    const call = node as CallExpression
    if (call.callee.type !== 'Identifier' || call.optional) return
    const name = imports.get(call.callee.name)
    if (!name) return
    let root: Node = call
    let i = parents.length - 1
    while (parents[i]?.type === 'MemberExpression' && parents[i - 1]?.type === 'CallExpression') {
      const next = parents[i - 1] as CallExpression
      if (next.callee.type !== 'MemberExpression' || next.callee.object !== root || next.callee.property.type !== 'Identifier') break
      if (!/^(at|center|lay|shift|grow|look|adjust|on|pin|under|against|beside|inside|hang|tag|set|round|bend|taper|twist|mirror|named)$/.test(next.callee.property.name)) break
      root = next
      i -= 2
    }
    const decl = parents[i] as (Node & { id?: Expression }) | undefined
    const binding = decl?.type === 'VariableDeclarator' && decl.id?.type === 'Identifier' ? decl.id.name : undefined
    const single = !!(binding || decl?.type === 'ExpressionStatement') && parents.every(n => /^(Program|VariableDeclaration|VariableDeclarator|ExpressionStatement|ExportNamedDeclaration|CallExpression|MemberExpression)$/.test(n.type))
    const { line, column } = node.loc!.start
    sites.push({ file, line, column: column + 1, name, binding, single, start: node.start, end: root.end, call, code: code.slice(node.start, root.end) })
  })
  return sites
}

export function instrument(files: Record<string, string>, mark: string) {
  const sites: Site[] = []
  const traced = { ...files }
  for (const [file, code] of Object.entries(files)) {
    if (!/\.[cm]?[jt]s$/.test(file)) continue
    const edits: [number, string][] = []
    for (const site of scanSite(file, code)) {
      edits.push([site.start, 'Object.assign('], [site.call.end, ',{[Symbol.for(' + JSON.stringify(mark) + ')]:' + sites.length + '})'])
      sites.push(site)
    }
    let text = '', from = 0
    for (const [at, value] of edits.sort(([a], [b]) => a - b)) {
      text += code.slice(from, at) + value
      from = at
    }
    traced[file] = text + code.slice(from)
  }
  return { traced, sites }
}

export function property(node: Node | undefined, key: string) {
  if (node?.type !== 'ObjectExpression') return
  const obj = node as ObjectExpression
  if (obj.properties.some(p => p.type !== 'Property' || p.computed)) return
  const prop = obj.properties.find(p => p.type === 'Property' && (p.key.type === 'Identifier' ? p.key.name : p.key.type === 'Literal' ? p.key.value : '') === key)
  if (prop?.type === 'Property' && !prop.shorthand && prop.kind === 'init') return prop.value
}
