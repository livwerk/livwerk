import type { ForgeError, ForgeIssue } from '~/forge/types'
import { useProject } from '~/stores/project'
import { useRun } from '~/stores/run'

export interface Mark {
  file: string
  line: number
  column?: number
  text: string
  hint?: string
  level: 'error' | 'warn'
}

export function errorText(e: ForgeError) {
  return e.hint ? `${e.message}\n${e.hint}` : e.message
}

export function useMarks() {
  const run = useRun()
  const files = useProject()
  const issueSpot = (i: ForgeIssue) => {
    if (i.line) return { file: i.file ?? files.project.entry, line: i.line }
    const at = i.who ? run.report?.lines[i.who] : undefined
    return at ? { file: at.file, line: at.line } : null
  }
  const marks = computed<Mark[]>(() => {
    const out: Mark[] = []
    if (run.error?.line) out.push({ file: run.error.file ?? files.project.entry, line: run.error.line, column: run.error.column, text: run.error.message, hint: run.error.hint, level: 'error' })
    if (!run.error) {
      for (const i of run.issues) {
        const at = issueSpot(i)
        if (at) out.push({ ...at, text: i.text ?? [i.who, i.kind, i.with].filter(Boolean).join(' '), level: 'warn' })
      }
    }
    return out
  })
  return { marks, issueSpot }
}
