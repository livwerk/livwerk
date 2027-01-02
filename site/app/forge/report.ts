import type { Outcome, Spot } from './protocol'
import type { ForgeIssue, ForgeParam, ForgeReport, ForgeVar } from './types'

type Raw = Record<string, unknown>

const param = (raw: Raw): ForgeParam => {
  const { now, value, ...rest } = raw
  return { ...rest, name: String(raw.name), default: value as ForgeVar, value: (now ?? value) as ForgeVar }
}

const issue = (raw: Raw | string, files: string[], lines: Record<string, Spot>): ForgeIssue => {
  if (typeof raw === 'string') return { kind: 'more', text: raw }
  const { line, ...rest } = raw
  const out = { ...rest, kind: String(raw.kind) } as ForgeIssue
  const m = typeof line === 'string' ? /^(.*):(\d+)$/.exec(line) : null
  const matches = m ? files.filter((f) => ('/model/' + f).endsWith('/' + m[1]) || ('/model/' + f.replace(/\s/g, encodeURIComponent)).endsWith('/' + m[1])) : []
  const file = matches.length === 1 ? matches[0] : undefined
  if (m && file) Object.assign(out, { file, line: Number(m[2]) })
  else {
    const at = lines[String(raw.who)] ?? lines[String(raw.who).split('.')[0] as string]
    if (at) Object.assign(out, { file: at.file, line: at.line })
  }
  return out
}

export function reported(outcome: Outcome, files: string[]): ForgeReport | null {
  const raw = outcome.report
  if (!raw) return null
  const list = (key: string) => (Array.isArray(raw[key]) ? raw[key] : []) as Raw[]
  return {
    ...raw,
    tris: Number(raw.tris ?? 0),
    size: (raw.size ?? [0, 0, 0]) as [number, number, number],
    objects: list('objects') as unknown as ForgeReport['objects'],
    warnings: list('warnings') as unknown as string[],
    issues: list('issues').map((i) => issue(i, files, outcome.lines)),
    params: list('params').map(param),
    lines: outcome.lines as ForgeReport['lines'],
  }
}
