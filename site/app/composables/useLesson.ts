import type { ForgeParam, ForgeReport, ForgeRuntime, ForgeStatus, ForgeVar } from '~/forge/types'
import type { Project } from '~/lib/project'

export interface LessonSheet {
  params: ForgeParam[]
  lines: ForgeReport['lines']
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
  let opening: Promise<Project> | undefined
  let again = false
  let gone = false

  const open = () => (opening ??= import('~/lib/examples').then(async ({ loadExample }) => {
    const found = await loadExample(id)
    if (!found) throw new Error(id)
    return (project.value = found)
  }))

  async function show() {
    const [bytes, info] = await Promise.all([
      fetch(`/hero/${id}.glb`).then((r) => (r.ok ? r.arrayBuffer() : null)),
      fetch(`/hero/${id}.json`).then((r) => (r.ok ? (r.json() as Promise<LessonSheet>) : null)),
    ])
    if (gone || !bytes || !info) return
    sheet.value = info
    model.value = bytes
  }

  async function wake() {
    status.value = { stage: 'download', progress: 0 }
    const { createForge } = await import('~/forge')
    if (gone) return
    runtime = createForge({ locale: locale.value })
    runtime.onStatus((s) => (status.value = s))
    await runtime.ready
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
    runtime?.dispose()
  })

  return { vars, sheet, model, patch, project, status, busy, failed, took, open, show, set }
}
