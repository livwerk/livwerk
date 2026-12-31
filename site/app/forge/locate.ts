import type { ImportDeclaration, Node, Program } from 'acorn'
import type { Spot } from './protocol'

export interface Found extends Spot { text?: string }

const tree = async (code: string): Promise<{ program: Program | null; bad: { text: string; line: number; column: number } | null }> => {
  const { parse } = await import('acorn')
  try {
    return { program: parse(code, { ecmaVersion: 'latest', sourceType: 'module', allowHashBang: true, locations: true }), bad: null }
  } catch (error) {
    const e = error as { message: string; loc: { line: number; column: number } }
    return { program: null, bad: { text: e.message.replace(/ \(\d+:\d+\)$/, ''), line: e.loc.line, column: e.loc.column + 1 } }
  }
}

export async function locateSyntax(files: Record<string, string>, first: string[]): Promise<Found | null> {
  const names = [...new Set(first)]
  for (const file of names) {
    const code = files[file]
    if (code === undefined) continue
    const { bad } = await tree(code)
    if (bad) return { file, ...bad }
  }
  return null
}

export async function locateExport(files: Record<string, string>, modules: string[], name: string, from: string): Promise<Found | null> {
  const target = from.replace(/^part-of:\/model\//, '')
  let spare: Found | null = null
  for (const file of modules) {
    const { program } = await tree(files[file] ?? '')
    for (const node of program?.body ?? []) {
      if (node.type !== 'ImportDeclaration' && node.type !== 'ExportNamedDeclaration') continue
      const { source, specifiers } = node as ImportDeclaration
      if (!source) continue
      const hit = (specifiers as Node[]).find((s) => {
        const own = s as Node & { imported?: { name?: string }; local?: { name?: string } }
        return s.type === 'ImportDefaultSpecifier' ? name === 'default' : (own.imported ?? own.local)?.name === name
      })
      if (!hit?.loc) continue
      const found = { file, line: hit.loc.start.line, column: hit.loc.start.column + 1 }
      const spec = String(source.value)
      if (spec === target) return found
      if (spec.startsWith('.')) {
        const parts = file.split('/').slice(0, -1)
        for (const p of spec.split('/')) {
          if (p === '..') parts.pop()
          else if (p && p !== '.') parts.push(p)
        }
        const path = parts.join('/')
        if (target === path || target === path + '.js' || target === path + '.ts') return found
      }
      spare ??= found
    }
  }
  return spare
}
