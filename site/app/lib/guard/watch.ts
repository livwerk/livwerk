import { computed, inject, onMounted, onScopeDispose, provide, ref, shallowRef, watch, type InjectionKey } from 'vue'
import { useProject } from '~/stores/project'
import { useRun } from '~/stores/run'
import { plain, type Project } from '~/lib/project'
import type { RunResult } from '~/forge/types'
import type { Snapshot } from '~/lib/review/snapshot'
import type { Assessment, AuditRequest } from './index'
import { parsePolicy, type Policy } from './policy'
import { register } from './gate'

type Anchor = { project: Project; snapshot: Snapshot; at: number }
const message = (e: unknown) => e instanceof Error ? e.message : String(e)

function session() {
  const files = useProject(), run = useRun()
  const pin = shallowRef<Anchor>()
  const arming = ref(false)
  const policy = shallowRef<Policy>({})
  const draft = ref<Policy>({})
  const report = shallowRef<Assessment>()
  const error = ref('')
  const safe = shallowRef<Project>()
  const changed = computed(() => JSON.stringify(policy.value) !== JSON.stringify(draft.value))
  const ids = computed(() => [...(pin.value?.snapshot.parts.keys() ?? [])].sort())
  let generation = 0, requested = -1
  const active = () => arming.value || !!pin.value

  function invalidate() {
    generation++
    error.value = ''
    report.value = undefined
  }

  function reset() {
    invalidate()
    arming.value = false
    pin.value?.snapshot.dispose()
    pin.value = undefined
    safe.value = undefined
    policy.value = {}
    draft.value = {}
  }

  function disable() {
    run.stop()
    reset()
  }

  watch(() => files.project, invalidate, { deep: true, flush: 'sync' })
  watch(() => run.phase, phase => {
    if (active() && (phase === 'export' || (phase && !run.target))) {
      report.value = undefined
      error.value = ''
    }
  }, { flush: 'sync' })
  files.$onAction(({ name }) => {
    if (name === 'open' || name === 'restore' || name === 'unshelve') reset()
  })

  async function check(result: RunResult, current: () => boolean) {
    const version = generation, base = pin.value
    const valid = () => version === generation && current()
    const first = !base && arming.value && requested === version
    let next: Snapshot | undefined
    try {
      if (!valid() || (!base && !first)) throw Error('Project changed. Protect again.')
      if (!result.ok || !result.report || result.cancelled || result.error) throw Error('Full build required.')
      if (run.villa) throw Error('Villa builds cannot be inspected.')
      const [{ snapshot }, { assess, invalid }] = await Promise.all([import('~/lib/review/snapshot'), import('./index')])
      if (!valid()) throw Error('Build cancelled.')
      next = await snapshot(result.glb, result.report)
      if (!valid()) throw Error('Build cancelled.')
      if (!base) {
        const problem = invalid(next)
        if (problem) throw Error(problem)
      }
      const assessment = assess(base?.snapshot ?? next, next, policy.value)
      report.value = assessment
      if (!assessment.ok) throw Error(assessment.errors.join(' · '))
      const accepted = plain(files.project)
      if (!base) {
        pin.value = { project: accepted, snapshot: next, at: Date.now() }
        next = undefined
      }
      safe.value = accepted
      error.value = ''
    } catch (e) {
      if (valid()) error.value = message(e)
      throw Error('Guard: ' + message(e))
    } finally {
      next?.dispose()
    }
  }

  const unregister = register(files, { active, check })
  async function protect() {
    if (!files.loaded || active() || run.villa || run.running || run.target) return
    invalidate()
    const mine = requested = generation
    arming.value = true
    try {
      await run.start()
      if (requested === mine && arming.value && !pin.value && !error.value) {
        error.value = run.error?.message || 'Could not protect this build. Run a full checked model and try again.'
      }
    } finally {
      if (requested === mine) arming.value = false
    }
  }

  function apply() {
    if (!pin.value) return
    try {
      const next = parsePolicy(draft.value)
      run.stop()
      invalidate()
      policy.value = next
      draft.value = parsePolicy(next)
      safe.value = undefined
      return full()
    } catch (e) {
      error.value = message(e)
    }
  }

  function full() {
    return run.target ? run.preview(null) : run.start()
  }

  function restore(project: Project) {
    if (!pin.value || (project !== pin.value.project && project !== safe.value)) return
    run.stop()
    files.project = plain(project)
    files.tabs = files.tabs.filter(p => Object.hasOwn(project.files, p))
    if (!files.tabs.includes(files.active)) files.show(project.entry)
    return full()
  }

  function status() {
    const failure = error.value || run.error?.message || null
    const state = {
      ok: !!report.value?.ok && !failure && !run.running && !run.target,
      armed: !!pin.value, at: pin.value?.at, ids: ids.value, policy: policy.value,
      pending: changed.value, running: run.running, isolated: !!run.target,
      report: report.value ?? null, error: failure,
    }
    return JSON.parse(JSON.stringify(state)) as typeof state
  }

  const api = {
    status,
    audit: async (input: AuditRequest, signal?: AbortSignal) => (await import('./index')).audit(input, signal),
  }
  onMounted(() => { window.livwerkGuard = api })
  onScopeDispose(() => {
    unregister()
    reset()
    if (typeof window !== 'undefined' && window.livwerkGuard === api) delete window.livwerkGuard
  })
  return { files, run, pin, safe, protect, arming, ids, disable, policy, draft, changed, apply, full, restore, report, error, api }
}

type Session = ReturnType<typeof session>
declare global {
  interface Window {
    livwerkGuard?: {
      status: () => Record<string, unknown>
      audit: (input: AuditRequest, signal?: AbortSignal) => Promise<unknown>
    }
  }
}
const key: InjectionKey<Session> = Symbol('livwerk-guard')
export function useGuard() {
  const guard = session()
  provide(key, guard)
  return guard
}
export const useGuardPanel = () => inject(key)!
