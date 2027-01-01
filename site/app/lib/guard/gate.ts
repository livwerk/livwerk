import type { RunResult } from '~/forge/types'
import type { useProject } from '~/stores/project'

type Files = ReturnType<typeof useProject>
type Gate = {
  active: () => boolean
  check: (result: RunResult, current: () => boolean) => Promise<void>
}
const gates = new WeakMap<Files, Gate>()

export function register(files: Files, gate: Gate) {
  gates.set(files, gate)
  return () => { if (gates.get(files) === gate) gates.delete(files) }
}

export const guarded = (files: Files) => gates.get(files)?.active() ?? false

export async function guardResult(files: Files, result: RunResult, current: () => boolean) {
  const gate = gates.get(files)
  if (!gate?.active()) throw Error('Guard changed during the build. Run again.')
  await gate.check(result, current)
}
