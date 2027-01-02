import { computed, ref, shallowRef, watch, onMounted, onBeforeUnmount } from 'vue'
import type { ForgeRuntime } from '~/forge/types'
import { useRun } from '~/stores/run'
import { useProject } from '~/stores/project'
import { type DesignEdit, STORE, drop, put, readEdits, typed, writeEdits } from './edits'

export interface DesignPart { path: string; kind: string; size?: number[]; editable: Record<string, Record<string, unknown>>; relations: { kind: string; sources: string[]; [key: string]: unknown }[] }
export interface DesignIssue { path: string; relation: string; status: string; message?: string; reason?: string }
export interface DesignCheck { ok: boolean; satisfied: number; violated: number; unchecked: number; unresolved: number; issues: DesignIssue[] }
interface Study { parts: DesignPart[]; check: DesignCheck }

const message = (e: unknown) => e instanceof Error ? e.message : String(e)

async function study(engine: ForgeRuntime, files: ReturnType<typeof useProject>): Promise<Study> {
  const mark = '__lwDesign' + Math.random().toString(36).slice(2)
  const { entry, vars } = files.project, edits = readEdits(vars)
  const sources = { ...files.project.files }
  sources[entry] += `\n;import { scene as ${mark} } from 'livwerk'\n{\n${edits.length ? mark + '.edit(' + JSON.stringify(edits) + ')' : ''}\nconsole.log('${mark}' + JSON.stringify({ parts: ${mark}.design().parts, check: ${mark}.checkDesign() }))\n}\n`
  const found: { value?: Study } = {}
  const off = engine.onLog(({ text }) => {
    const i = text.indexOf(mark)
    if (i >= 0) try { found.value = JSON.parse(text.slice(i + mark.length)) as Study } catch {}
  })
  try {
    const rest = Object.fromEntries(Object.entries(vars).filter(([k]) => k !== STORE))
    const result = await engine.run({ entry, files: sources, vars: rest, sketch: true })
    if (!found.value) throw new Error(result.error?.message || 'This project did not report a design.')
    return found.value
  } finally { off() }
}

export function useDesign() {
  const run = useRun(), files = useProject()
  const ready = ref(false), busy = ref(false), error = ref(''), path = ref('')
  const data = shallowRef<Study>()
  const stamp = computed(() => JSON.stringify([files.epoch, files.project.entry, files.project.files, files.project.vars]))
  const read = ref('')
  const edits = computed(() => readEdits(files.project.vars))
  const fresh = computed(() => !!data.value && read.value === stamp.value)
  const part = computed(() => data.value?.parts.find(p => p.path === path.value))
  const blocked = computed(() => {
    if (!ready.value || run.running) return 'Waiting for the model…'
    if (run.villa) return 'Use a smaller standalone scene.'
    if (run.error && !edits.value.length) return 'Fix the script error first.'
    return ''
  })
  let engine: ForgeRuntime | undefined, turn = 0
  function stop() {
    turn++
    if (busy.value) engine?.stop()
    busy.value = false
  }
  async function load() {
    if (blocked.value || busy.value) return
    const mine = ++turn, at = stamp.value
    busy.value = true
    error.value = ''
    try {
      const { createForge } = await import('~/forge')
      if (mine !== turn) return
      engine ??= createForge({ locale: 'en' })
      await engine.ready
      const next = await study(engine, files)
      if (mine !== turn) return
      data.value = next
      read.value = at
      if (!next.parts.some(p => p.path === path.value)) follow()
    } catch (e) {
      if (mine === turn) error.value = message(e)
    } finally { if (mine === turn) busy.value = false }
  }
  function follow() {
    const id = run.selected, list = data.value?.parts ?? []
    const hit = list.find(p => p.path === id) ?? list.find(p => id && p.path.startsWith(id)) ?? list.find(p => id.startsWith(p.path + '.'))
    path.value = hit?.path ?? list.find(p => Object.keys(p.editable).length)?.path ?? ''
  }
  function save(list: DesignEdit[]) {
    files.setVar(STORE, writeEdits(list))
    void run.start()
  }
  function change(relation: string, field: string, text: string) {
    const value = typed(text)
    if (part.value && value !== undefined) save(put(edits.value, part.value.path, relation, field, value))
  }
  const undo = (at: number, field: string) => save(drop(edits.value, at, field))
  const clear = () => save([])
  watch(() => run.selected, follow)
  watch([blocked, stamp], () => { if (!blocked.value && data.value && !fresh.value) void load() }, { flush: 'post' })
  onMounted(() => { ready.value = true })
  watch(blocked, b => { if (!b && !data.value) void load() }, { flush: 'post' })
  onBeforeUnmount(() => {
    stop()
    engine?.dispose()
  })
  return { run, data, part, path, edits, busy, error, blocked, fresh, load, stop, change, undo, clear }
}
