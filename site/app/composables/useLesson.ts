import type { ForgeParam, ForgeReport, ForgeRuntime, ForgeStatus, ForgeVar } from '~/forge/types'
import type { Project } from '~/lib/project'

export interface LessonSheet {
  params: ForgeParam[]
  lines: ForgeReport['lines']
}

interface Handoff {
  search: string
  runtime?: ForgeRuntime
  picked: string
  sheet: LessonSheet
  direction?: [number, number, number]
}

let pending: Handoff | undefined
let expiry: ReturnType<typeof setTimeout> | undefined

function drop() {
  clearTimeout(expiry)
  pending?.runtime?.dispose()
  pending = undefined
}

export function takeLesson(search: string) {
  if (pending?.search !== search) return
  clearTimeout(expiry)
  const lesson = pending
  pending = undefined
  return lesson
}

export function useLesson(id: string, section: string) {
  const { locale } = useI18n()
  const vars = ref<Record<string, ForgeVar>>({})
  const sheet = shallowRef<LessonSheet>({ params: [], lines: {} })
  const model = shallowRef<ArrayBuffer | null>(null)
  const patch = shallowRef<ArrayBuffer | null>(null)
  const project = shallowRef<Project | null>(null)
  const status = ref<ForgeStatus>({ stage: 'idle' })
  const busy = ref(false)
  const failed = ref('')
  const took = ref(0)
  let runtime: ForgeRuntime | undefined
  let waking: Promise<void> | undefined
  let detach: (() => void) | undefined
  let opening: Promise<Project> | undefined
  let again = false
  let gone = false
  const leaving = new AbortController()

  const open = () => (opening ??= import('~/lib/examples').then(async ({ loadExample }) => {
    const found = await loadExample(id)
    if (!found) throw new Error(id)
    return (project.value = found)
  }))

  async function show() {
    const [found, { sampleOf }] = await Promise.all([open(), import('~/lib/viewer/sample')])
    const sample = await sampleOf(found, false, locale.value, leaving.signal, () => {})
    if (gone || !sample) return
    sheet.value = { params: sample.report.params, lines: sample.report.lines }
    model.value = sample.glb
  }

  async function wake() {
    status.value = { stage: 'download', progress: 0 }
    const { createForge } = await import('~/forge')
    if (gone) return
    detach?.()
    runtime?.dispose()
    runtime = createForge({ locale: locale.value })
    detach = runtime.onStatus((s) => (status.value = s))
    await runtime.ready
  }

  function warm() {
    if (gone) return
    waking ??= wake()
    waking.catch(() => (waking = undefined))
  }

  function handoff(search: string, picked: string, direction?: Handoff['direction']) {
    gone = true
    detach?.()
    runtime?.stop()
    drop()
    pending = { search, runtime, picked, direction, sheet: sheet.value }
    runtime = undefined
    expiry = setTimeout(drop, 30000)
  }

  async function run() {
    again = true
    if (busy.value) return
    busy.value = true
    try {
      const [{ files, entry }] = await Promise.all([open(), (waking ??= wake())])
      while (again && !gone) {
        again = false
        const began = performance.now()
        const res = await runtime!.run({ files, entry, vars: { ...vars.value, only: section }, sketch: true })
        if (gone) return
        failed.value = res.error && !res.cancelled ? res.error.message : ''
        if (!res.glb || !res.report || again) continue
        took.value = (performance.now() - began) / 1000
        sheet.value = { params: res.report.params, lines: { ...sheet.value.lines, ...res.report.lines } }
        patch.value = res.glb
      }
    } catch (e) {
      waking = undefined
      failed.value = String((e as Error)?.message ?? e)
    } finally {
      busy.value = false
    }
  }

  function set(name: string, value: ForgeVar) {
    if (vars.value[name] === value) return
    vars.value = { ...vars.value, [name]: value }
    void run()
  }

  onBeforeUnmount(() => {
    gone = true
    leaving.abort()
    detach?.()
    runtime?.dispose()
  })

  return { vars, sheet, model, patch, project, status, busy, failed, took, open, show, set, warm, handoff }
}
