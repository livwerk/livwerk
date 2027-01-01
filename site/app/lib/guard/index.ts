import { plain, type Project } from '~/lib/project'
import { build, snapshot, type Snapshot } from '~/lib/review/snapshot'
import { differences, materialFields } from '~/lib/review/diff'
import type { Part } from '~/lib/review/metrics'
import { matches, parsePolicy, type Policy } from './policy'
import { checkRule } from './measure'
import { quality } from './quality'

export { parsePolicy, type Policy, type Rule } from './policy'
export interface AuditRequest {
  before: Project
  after: Project
  policy?: Policy
}

function metrics(part?: Part) {
  if (!part) return null
  const { box, triangles } = part
  return {
    triangles,
    size: box.getSize(box.min.clone()).toArray(),
    center: box.getCenter(box.min.clone()).toArray(),
  }
}

function basic(s: Snapshot) {
  return { parts: s.parts.size, triangles: s.triangles, bytes: s.bytes }
}

export function invalid(s: Snapshot) {
  if (!s.parts.size || !s.triangles) return 'No mesh triangles to inspect.'
  for (const part of s.parts.values()) {
    const { min, max } = part.box
    if (part.box.isEmpty() || ![...min.toArray(), ...max.toArray()].every(Number.isFinite)) return 'Invalid bounds: ' + part.id
  }
  return ''
}

export function assess(before: Snapshot, after: Snapshot, input: Policy = {}) {
  const policy = parsePolicy(input)
  const freeze = policy.freeze ?? []
  const errors: string[] = []
  const left = invalid(before), right = invalid(after)
  if (left) errors.push('Baseline: ' + left)
  if (right) errors.push('Candidate: ' + right)
  for (const pattern of freeze) {
    if (![...before.parts.keys()].some(id => matches(pattern, id))) errors.push('Not in baseline: ' + pattern)
  }
  const changes = (before === after ? [] : differences(before, after)).map(c => {
    const reason = freeze.some(p => matches(p, c.id)) ? 'frozen'
      : policy.only && !policy.only.some(p => matches(p, c.id)) ? 'outside scope' : null
    return {
      id: c.id, kinds: c.kinds, reason, materialFields: materialFields(before, after, c),
      before: metrics(c.before), after: metrics(c.after),
    }
  })
  const checks = (policy.rules ?? []).map(rule => checkRule(before, after, rule))
  const findings = quality(before, after)
  const blocked = changes.filter(c => c.reason).length
  const failed = checks.filter(c => !c.ok).length
  const regressions = findings.added.length + findings.worsened.length
  const unacceptable = policy.quality === 'all' ? findings.current.length : policy.quality === 'report' ? 0 : regressions
  if (blocked) errors.push('Out-of-scope changes: ' + blocked)
  if (failed) errors.push('Failed rules: ' + failed)
  if (unacceptable) errors.push('Quality violations: ' + unacceptable)
  return {
    ok: !errors.length, errors, policy, before: basic(before), after: basic(after),
    blocked, failed, regressions, changes, checks, quality: findings,
  }
}

export type Assessment = ReturnType<typeof assess>

async function compile(project: Project, signal: AbortSignal) {
  signal.throwIfAborted()
  const result = await build(project, signal)
  signal.throwIfAborted()
  return snapshot(result.glb, result.report)
}

export async function audit(request: AuditRequest, signal = new AbortController().signal) {
  let stage = 'policy'
  let before: Snapshot | undefined, after: Snapshot | undefined
  try {
    const policy = parsePolicy(request.policy === undefined ? {} : request.policy)
    stage = 'projects'
    const base = plain(request.before), next = plain(request.after)
    stage = 'baseline'
    before = await compile(base, signal)
    stage = 'candidate'
    after = await compile(next, signal)
    signal.throwIfAborted()
    stage = 'comparison'
    return assess(before, after, policy)
  } catch (e) {
    return { ok: false as const, stage, cancelled: signal.aborted, errors: [e instanceof Error ? e.message : String(e)] }
  } finally {
    after?.dispose()
    before?.dispose()
  }
}
