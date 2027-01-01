import { computed, onScopeDispose, ref, shallowRef, watch } from 'vue'
import { useProject } from '~/stores/project'
import { useRun } from '~/stores/run'
import { baseline } from '~/lib/history/baseline'
import { plain, type Project } from '~/lib/project'
import type { ForgeReport } from '~/forge'
import { build, snapshot, type Snapshot } from './snapshot'
import { differences } from './diff'

type Input = { glb: ArrayBuffer | null; report: ForgeReport }
type Anchor = { epoch: number; input: Input; name: string; history: Project | null }
const saved = new WeakMap<ReturnType<typeof useProject>, Anchor>()

function useSnapshot(get: () => Input | Project | undefined) {
  const result = shallowRef<Snapshot>()
  const error = ref('')
  const busy = ref(false)
  const retry = ref(0)
  watch([get, retry], async ([source], _, cleanup) => {
    result.value = undefined
    busy.value = !!source
    error.value = ''
    if (!source) return
    const controller = new AbortController()
    const { signal } = controller
    let current: Snapshot | undefined
    cleanup(() => {
      controller.abort()
      current?.dispose()
    })
    try {
      const input = 'report' in source ? source : await build(plain(source), signal)
      signal.throwIfAborted()
      current = await snapshot(input.glb, input.report)
      if (signal.aborted) current.dispose()
      else result.value = current
    } catch (e) {
      if (!signal.aborted) error.value = e instanceof Error ? e.message : String(e)
    } finally {
      if (!signal.aborted) busy.value = false
    }
  }, { immediate: true })
  return { result, busy, error, retry: () => retry.value++ }
}

export function useReview() {
  const files = useProject(), run = useRun()
  const last = saved.get(files)
  const pin = shallowRef(last && last.epoch === files.epoch && last.history === baseline.value ? last : undefined)
  if (!pin.value) saved.delete(files)
  const preview = shallowRef<Project>()
  const state = computed(() => {
    if (run.villa) return 'The villa uses a separate WebGPU viewer.'
    if (run.running) return 'Building…'
    if (run.error) return 'Fix the build before reviewing.'
    if (run.rough || run.stale || !run.report) return 'Run the full model to review it.'
    if (run.report.tris && (!run.glb || run.owner !== files.epoch)) return 'Waiting for the model…'
    return ''
  })
  const latest = shallowRef<Input>(), previous = shallowRef<Input>()
  function unpin() {
    saved.delete(files)
    pin.value = undefined
  }
  watch(baseline, unpin)
  watch(() => files.epoch, () => {
    latest.value = previous.value = undefined
    unpin()
  }, { flush: 'sync' })
  watch([state, () => run.report, () => run.glb], () => {
    if (state.value || !run.report || latest.value?.report === run.report) return
    previous.value = latest.value
    latest.value = { report: run.report, glb: run.report.tris ? run.glb : null }
  }, { immediate: true })
  watch([state, latest, baseline], () => { preview.value = undefined })
  watch(() => files.project, () => { preview.value = undefined }, { deep: true })
  const current = useSnapshot(() => latest.value)
  const reference = useSnapshot(() => run.villa || !latest.value ? undefined : pin.value?.input ?? baseline.value ?? previous.value)
  const draft = useSnapshot(() => preview.value)
  const from = computed(() => preview.value ? current.result.value : reference.result.value)
  const to = computed(() => preview.value ? draft.result.value : current.result.value)
  const changes = computed(() => from.value && to.value && !state.value ? differences(from.value, to.value) : [])
  const caption = computed(() => preview.value ? 'Current → proposed' : pin.value?.name ?? (baseline.value ? 'History · ' + baseline.value.name : previous.value ? 'Previous build' : ''))
  function record() {
    if (state.value || !latest.value) return
    pin.value = { epoch: files.epoch, input: latest.value, name: 'Pinned · ' + new Date().toLocaleTimeString('en-US'), history: baseline.value }
    saved.set(files, pin.value)
  }
  function apply() {
    const p = preview.value
    if (state.value || !draft.result.value || !p) return
    record()
    preview.value = undefined
    for (const [file, value] of Object.entries(p.files)) if (files.project.files[file] !== value) files.write(file, value)
    for (const key of new Set([...Object.keys(files.project.vars), ...Object.keys(p.vars)])) {
      if (p.vars[key] !== files.project.vars[key]) files.setVar(key, p.vars[key])
    }
    void run.start()
  }
  const job = computed(() => preview.value ? draft : reference)
  const error = computed(() => current.error.value || job.value.error.value)
  const busy = computed(() => current.busy.value || job.value.busy.value)
  const retry = () => current.error.value ? current.retry() : job.value.retry()
  onScopeDispose(() => { preview.value = undefined })
  return { files, run, pin, record, unpin, state, preview, apply, changes, caption, from, to, current: current.result, error, busy, retry }
}
