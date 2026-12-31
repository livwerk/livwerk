import { defineStore } from 'pinia'
import type { ForgeError, ForgeIssue, ForgeLog, ForgeReport, ForgeRuntime, ForgeStatus, RunResult } from '~/forge/types'
import { useProject } from './project'
import { usePrefs } from './prefs'

export interface Spot {
  file: string
  line: number
  column?: number
  tick: number
  focus: boolean
}

export interface LogLine extends ForgeLog {
  key: number
}

const LOG_LIMIT = 1000
const SETTLE = 300

type Preview = 'sketch' | 'run'
type Mode = Preview | 'export'

export const useRun = defineStore('run', () => {
  const files = useProject()
  const prefs = usePrefs()
  const villa = computed(() => files.project.from === 'example:villa' || ('shots.livwerk.js' in files.project.files && 'garden/planting.livwerk.js' in files.project.files))
  const gpuReady = ref(false)
  const progress = ref<number | null>(null)
  let download: AbortController | undefined
  let cached = false
  const status = ref<ForgeStatus>({ stage: 'download', progress: 0 })
  const version = ref('')
  const running = ref(false)
  const stale = ref(false)
  const since = ref(0)
  const glb = shallowRef<ArrayBuffer | null>(null)
  const report = shallowRef<ForgeReport | null>(null)
  const checked = shallowRef<ForgeReport | null>(null)
  const rough = ref(false)
  const error = shallowRef<ForgeError | null>(null)
  const ms = shallowRef<RunResult['ms'] | null>(null)
  const logs = shallowRef<LogLine[]>([])
  const selected = ref('')
  const spot = shallowRef<Spot | null>(null)
  const types = shallowRef<{ path: string; text: string }[]>([])
  const owner = ref(-1)

  let runtime: ForgeRuntime | null = null
  let turn = 0
  let count = 0
  let timer: ReturnType<typeof setTimeout> | undefined
  let settle: ReturnType<typeof setTimeout> | undefined
  let job: Mode | null = null
  let next: Preview | null = null
  let queue: LogLine[] = []
  let frame = 0

  function log(line: ForgeLog) {
    queue.push({ ...line, key: ++count })
    frame ||= requestAnimationFrame(() => {
      frame = 0
      logs.value = [...logs.value, ...queue].slice(-LOG_LIMIT)
      queue = []
    })
  }

  async function boot(locale: string) {
    if (runtime) return
    const { createForge } = await import('~/forge')
    runtime = createForge({ locale })
    runtime.onStatus((s) => (status.value = s))
    runtime.onLog(log)
    runtime.ready.then(
      async (r) => {
        version.value = r.version
        types.value = (await runtime?.types().catch(() => [])) ?? []
      },
      (e) => (status.value = { stage: 'failed', message: String(e?.message ?? e) }),
    )
  }

  function hush() {
    clearTimeout(timer)
    clearTimeout(settle)
    next = null
  }

  watch(() => prefs.saved.auto, (auto) => {
    if (!auto) hush()
  }, { flush: 'sync' })

  async function call(mode: Mode): Promise<RunResult | null> {
    if (!runtime || !files.loaded) return null
    if (villa.value && !gpuReady.value) return null
    download?.abort()
    download = undefined
    progress.value = null
    cached = false
    const mine = ++turn
    if (running.value) runtime.stop()
    next = null
    job = mode
    running.value = true
    stale.value = false
    since.value = performance.now()
    logs.value = []
    queue = []
    const { entry, files: sources, vars } = files.project
    let result: RunResult
    try {
      if (villa.value) {
        const controller = download = new AbortController()
        const { villaCache } = await import('~/lib/viewer/villa-cache')
        const preview = await villaCache(files.project, controller.signal, p => { if (mine === turn) progress.value = p })
        if (mine !== turn) return null
        progress.value = null
        download = undefined
        if (preview) {
          cached = true
          running.value = false
          return { id: mine, ok: true, cancelled: false, error: null, ...preview, ms: {total: 0, script: 0} }
        }
      }
      result = await runtime.run({
        files: { ...sources },
        entry,
        vars: { ...vars },
        sketch: mode === 'sketch',
        check: mode === 'run' && prefs.saved.check,
      })
    } catch (e) {
      result = { id: 0, ok: false, cancelled: false, glb: null, report: null, error: { message: String((e as Error)?.message ?? e) }, ms: { total: 0, script: 0 } }
    }
    if (mine !== turn) return null
    progress.value = null
    download?.abort()
    download = undefined
    running.value = false
    job = null
    if (!result.cancelled) return result
    stale.value = true
    return null
  }

  async function launch(mode: Preview) {
    const epoch = files.epoch
    const result = await call(mode)
    if (!result) return
    error.value = result.error
    if (result.ok && result.report) {
      report.value = result.report
      rough.value = mode === 'sketch'
      if (mode === 'run') {
        ms.value = result.ms
        checked.value = result.report
      }
    }
    if (result.glb) {
      glb.value = result.glb
      owner.value = epoch
    }
    if (next) launch(next)
  }

  function ask(mode: Preview) {
    if (running.value && job === 'sketch') next = mode
    else launch(mode)
  }

  function start() {
    hush()
    return launch('run')
  }

  function live() {
    clearTimeout(timer)
    clearTimeout(settle)
    if (villa.value) {
      stale.value = true
      timer = setTimeout(start, 550)
      return
    }
    ask('sketch')
    settle = setTimeout(() => ask('run'), SETTLE)
  }

  function soon(delay = 350) {
    hush()
    stale.value = true
    if (villa.value) {
      timer = setTimeout(start, Math.max(delay, 1500))
      return
    }
    timer = setTimeout(() => {
      launch('sketch')
      settle = setTimeout(() => ask('run'), SETTLE)
    }, delay)
  }

  async function finest() {
    hush()
    if (cached && !stale.value && glb.value) return glb.value
    const result = await call('export')
    if (result?.error) error.value = result.error
    return result?.glb ?? null
  }

  function stop() {
    hush()
    turn++
    download?.abort()
    download = undefined
    progress.value = null
    job = null
    runtime?.stop()
    running.value = false
    stale.value = true
  }

  function clear() {
    stop()
    cached = false
    glb.value = null
    report.value = null
    checked.value = null
    rough.value = false
    error.value = null
    ms.value = null
    logs.value = []
    selected.value = ''
  }

  function shutdown() {
    stop()
    runtime?.dispose()
    runtime = null
    version.value = ''
    status.value = { stage: 'download', progress: 0 }
  }

  function goto(file: string | undefined, line: number | undefined, column?: number, focus = true) {
    if (!line) return
    const path = file && file in files.project.files ? file : files.project.entry
    files.show(path)
    spot.value = { file: path, line, column, focus, tick: Date.now() }
  }

  function gotoPart(id: string, focus = false) {
    const at = report.value?.lines[id]
    if (at) goto(at.file, at.line, undefined, focus)
    return !!at
  }

  const issues = computed<ForgeIssue[]>(() => (error.value ? [] : (checked.value?.issues ?? [])))
  const warnings = computed<string[]>(() => (error.value ? [] : (checked.value?.warnings ?? [])))
  const booting = computed(() => ['download', 'boot'].includes(status.value.stage) && !version.value)

  return { villa, gpuReady, progress, status, version, running, stale, since, glb, report, rough, error, ms, logs, selected, spot, types, owner, issues, warnings, booting, boot, start, live, soon, finest, stop, clear, shutdown, goto, gotoPart }
})
