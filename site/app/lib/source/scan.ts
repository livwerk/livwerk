import { parser as base } from '@lezer/javascript'
import type { SyntaxNode, Tree } from '@lezer/common'
import type { Project } from '~/lib/project'
import { isScript } from '~/lib/project'
import type { ForgeVar } from '~/forge/types'

export interface Knob {
  name: string
  from: number
  to: number
  value: ForgeVar | undefined
}

const parser = base.configure({ dialect: 'ts' })

function kids(node: SyntaxNode) {
  const out: SyntaxNode[] = []
  for (let k = node.firstChild; k; k = k.nextSibling) out.push(k)
  return out
}

function literal(text: string): ForgeVar | undefined {
  if (/^-?[\d.]+(e[+-]?\d+)?$/i.test(text)) return Number(text)
  if (text === 'true' || text === 'false') return text === 'true'
  if (/^(["'`]).*\1$/s.test(text)) return text.slice(1, -1)
}

function props(node: SyntaxNode, src: string) {
  return kids(node)
    .filter((k) => k.name === 'Property')
    .map((p) => {
      const all = kids(p)
      const key = all.find((k) => ['PropertyDefinition', 'String', 'Number'].includes(k.name))
      const value = all[all.length - 1]
      return key && value && key !== value ? { name: src.slice(key.from, key.to).replace(/^["']|["']$/g, ''), value } : null
    })
    .filter((p) => !!p)
}

function knob(name: string, node: SyntaxNode, src: string): Knob | null {
  const at = node.name === 'ObjectExpression' ? props(node, src).find((p) => p.name === 'value')?.value : node
  if (!at) return null
  const value = literal(src.slice(at.from, at.to))
  return value === undefined ? null : { name, from: at.from, to: at.to, value }
}

export function scan(src: string): Knob[] {
  const tree: Tree = parser.parse(src)
  const out: Knob[] = []
  const table = (node: SyntaxNode | undefined) => {
    if (node?.name !== 'ObjectExpression') return
    for (const p of props(node, src)) {
      const k = knob(p.name, p.value, src)
      if (k) out.push(k)
    }
  }
  tree.iterate({
    enter: (ref) => {
      if (ref.name === 'CallExpression') {
        const [head, list] = kids(ref.node)
        const name = head ? src.slice(head.from, head.to) : ''
        if (!list || (name !== 'tune' && name !== 'params')) return
        const args = kids(list).filter((k) => !['(', ')', ','].includes(k.name))
        if (name === 'params') table(args[0])
        else if (args[0]?.name === 'String' && args[1]) {
          const k = knob(src.slice(args[0].from + 1, args[0].to - 1), args[1], src)
          if (k) out.push(k)
        }
      }
      if (ref.name === 'VariableDefinition' && src.slice(ref.from, ref.to) === 'part') {
        const body = kids(ref.node.parent!).find((k) => k.name === 'ObjectExpression')
        if (body) table(props(body, src).find((p) => p.name === 'params')?.value)
      }
    },
  })
  return out
}

export function print(value: ForgeVar) {
  return typeof value === 'number' ? String(Number(value.toPrecision(7))) : JSON.stringify(value)
}

export function setKnobs(src: string, values: Record<string, ForgeVar>) {
  const done = new Set<string>()
  const hits = scan(src).filter((k) => Object.hasOwn(values, k.name)).sort((a, b) => b.from - a.from)
  let text = src
  for (const k of hits) {
    text = text.slice(0, k.from) + JSON.stringify(values[k.name]!) + text.slice(k.to)
    done.add(k.name)
  }
  return { text, done }
}

export function bakeValues(project: Project, values = project.vars): Project {
  const files = { ...project.files }
  const vars = { ...values }
  const order = [project.entry, ...Object.keys(files).filter(path => path !== project.entry && isScript(path)).sort()]
  for (const path of order) {
    if (!Object.keys(vars).length) break
    const { text, done } = setKnobs(files[path]!, vars)
    files[path] = text
    for (const name of done) delete vars[name]
  }
  return { ...project, files, vars }
}
