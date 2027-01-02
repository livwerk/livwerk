import { defineStore } from 'pinia'
import type { ForgeError, ForgeIssue, ForgeLog, ForgeReport, ForgeRuntime, ForgeStatus, RenderMode, RunResult } from '~/forge/types'
import { useProject } from './project'
import { usePrefs } from './prefs'
import { guarded, guardResult } from '~/lib/guard/gate'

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
const SETTLE = 320

type Preview = 'sketch' | 'run'
type Mode = Preview | 'export' | RenderMode
export type Target = { part: string } | { file: string } | { section: string }

export const useRun = defineStore('run', () => {
  const files = useProject()
  const prefs = usePrefs()
  const villa = computed(() => files.project.from === 'example:villa' || ('shots.livwerk.js' in files.project.files && 'garden/planting.livwerk.js' in files.project.files))
  const gpuReady = ref(false)
  const progress = ref<number | null>(null)
  let download: AbortController | undefined
  const target = shallowRef<Target | null>(null)
  const quality = ref<'progressive' | 'draft' | 'full'>('progressive')
  const phase = ref<Mode | null>(null)
  const draftMs = shallowRef<RunResult['ms'] | null>(null)
  let session = 0
  let language = 'en'
  let practice: Promise<unknown> | undefined
  const status = ref<ForgeStatus>({ stage: 'download', progress: 0 })
  const version = ref('')
  const running = ref(false)
  const stale = ref(false)
  const since = ref(0)
  const glb = shallowRef<ArrayBuffer | null>(null)
  const cloud = shallowRef<ArrayBuffer | null>(null)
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
  const initialSheet = shallowRef<Pick<ForgeReport, 'lines' | 'params'>>()
  const sheet = computed(() => report.value ?? initialSheet.value)
  const initialDirection = shallowRef<[number, number, number]>()

  let runtime: ForgeRuntime | null = null
  let turn = 0
  let count = 0
  let timer: ReturnType<typeof setTimeout> | undefined
  let queue: LogLine[] = []
  let frame = 0

  function log(line: ForgeLog) {
    if (!running.value) return
    queue.push({ ...line, key: ++count })
    if (queue.length > LOG_LIMIT) queue.shift()
    frame ||= requestAnimationFrame(() => {
      frame = 0
      logs.value = [...logs.value, ...queue].slice(-LOG_LIMIT)
      queue = []
    })
  }

  async function boot(locale: string, warm?: ForgeRuntime | null) {
    if (runtime) return
    const mine = ++session
    language = locale
    const host = warm ?? (await import('~/forge')).createForge({ locale })
    if (mine !== session) return host.dispose()
    runtime = host
    host.onStatus(s => { if (runtime === host) status.value = s })
    host.onLog(log)
    host.ready.then(async r => {
      if (runtime !== host) return
      version.value = r.version
      const list = await host.types().catch(() => [])
      if (runtime === host) types.value = list
    }, e => {
      if (runtime === host) status.value = { stage: 'failed', message: String(e?.message ?? e) }
    })
  }

  function cancel() {
    clearTimeout(timer)
    turn++
    download?.abort()
    download = undefined
    progress.value = null
    if (running.value) runtime?.stop()
    phase.value = null
    running.value = false
    queue = []
  }

  function stop() {
    cancel()
    stale.value = true
  }

  function resetView() {
    glb.value = null
    cloud.value = null
    report.value = null
    checked.value = null
    rough.value = false
    error.value = null
    ms.value = null
    draftMs.value = null
    logs.value = []
    owner.value = -1
    initialDirection.value = undefined
    initialSheet.value = undefined
  }

  function clear() {
    stop()
    runtime?.reset()
    resetView()
    target.value = null
    spot.value = null
    selected.value = ''
  }

  function shutdown() {
    session++
    clear()
    runtime?.dispose()
    runtime = null
    version.value = ''
    types.value = []
    status.value = { stage: 'download', progress: 0 }
  }

  async function compile(mode: Mode, mine: number, host: ForgeRuntime): Promise<RunResult> {
    const protectedBuild = guarded(files)
    const render = mode === 'image' || mode === 'video' ? mode : undefined
    const formal = mode === 'export' || !!render || protectedBuild
    const scope = formal ? null : target.value
    const project = files.project
    const module = scope && 'file' in scope ? scope.file : ''
    const isolate = scope && 'part' in scope ? scope.part : undefined
    const vars = { ...project.vars }
    if (scope && 'section' in scope) vars.only = scope.section
    if (!scope && !render && (!formal || villa.value)) {
      const controller = download = new AbortController()
      const { sampleOf } = await import('~/lib/viewer/sample')
      const sample = await sampleOf(project, villa.value, language, controller.signal, p => { if (mine === turn) progress.value = p }).catch((e) => {
        if (villa.value || controller.signal.aborted) throw e
        return null
      })
      controller.signal.throwIfAborted()
      if (mine === turn) progress.value = null
      if (sample) return { id: mine, ok: true, cancelled: false, error: null, ...sample, ms: { total: performance.now() - since.value, script: 0, sample: 1 } }
    }
    await practice
    if (mine !== turn) throw new Error('Superseded')
    const result = await host.run({
      files: project.files,
      entry: module || project.entry,
      vars: module ? {} : vars,
      sketch: mode === 'sketch',
      bare: prefs.saved.live && !formal,
      check: protectedBuild || (mode === 'run' && !scope && prefs.saved.check),
      preview: !formal,
      cold: formal,
      render,
      isolate,
    })
    if (module && result.report) result.report.params = []
    return result
  }

  async function build(mode: Mode) {
    cancel()
    const formal = mode === 'export' || mode === 'image' || mode === 'video'
    if (!runtime || !files.loaded || (villa.value && !gpuReady.value && !formal)) return null
    const mine = turn
    const epoch = files.epoch
    const protect = guarded(files)
    if (protect && !formal) mode = 'run'
    running.value = true
    phase.value = mode
    since.value = performance.now()
    logs.value = []
    try {
      const result = await compile(mode, mine, runtime)
      if (mine !== turn || epoch !== files.epoch || result.cancelled) return null
      if (!result.ok || result.error || !result.report) {
        error.value = result.error ?? { message: 'Preview unavailable' }
        stale.value = true
        checked.value = null
        return null
      }
      if (protect || guarded(files)) {
        const current = () => mine === turn && files.epoch === epoch
        await guardResult(files, result, current)
        if (!current()) return null
      }
      error.value = null
      if (formal) return result
      stale.value = false
      initialSheet.value = undefined
      report.value = result.report
      rough.value = mode === 'sketch' && !result.ms.sample
      if (rough.value) draftMs.value = result.ms
      ms.value = result.ms
      checked.value = rough.value ? null : result.report
      owner.value = epoch
      if (mode === 'run' && selected.value && !result.report.objects.some(o => o.id === selected.value)) selected.value = ''
      glb.value = result.glb
      if (result.ms.sample) practice = rehearse().catch(() => undefined)
      return result
    } catch (e) {
      if (mine !== turn) return null
      error.value = { message: String((e as Error)?.message ?? e) }
      stale.value = true
      checked.value = null
      return null
    } finally {
      if (mine === turn) {
        progress.value = null
        download?.abort()
        download = undefined
        running.value = false
        phase.value = null
      }
    }
  }

  async function rehearse() {
    const host = runtime, mine = turn, project = files.project
    const { connection, deviceMemory = 4, hardwareConcurrency } = navigator as Navigator & { connection?: { saveData?: boolean }; deviceMemory?: number }
    if (!host || villa.value || guarded(files) || connection?.saveData || deviceMemory < 4 || hardwareConcurrency < 4) return
    await host.ready
    await new Promise((done) => setTimeout(done, 600))
    if (mine !== turn || runtime !== host || running.value || document.hidden) return
    await host.run({ files: project.files, entry: project.entry, vars: { ...project.vars }, sketch: true, preview: true })
  }

  async function start() {
    draftMs.value = null
    await build(quality.value === 'draft' && (!villa.value || target.value) ? 'sketch' : 'run')
  }

  async function progressive() {
    if (guarded(files) || quality.value !== 'progressive') return start()
    const began = performance.now()
    const work = build('sketch')
    const mine = turn
    const made = await work
    if (turn !== mine || !runtime || made?.ms.sample || report.value?.worlds) return
    const lag = Math.max(60, SETTLE - (performance.now() - began))
    timer = setTimeout(() => { if (mine === turn) void build('run') }, lag)
  }

  function soon(delay = 180) {
    stop()
    const mine = turn
    const large = villa.value && !target.value
    timer = setTimeout(() => {
      if (mine !== turn) return
      if (large) void start()
      else void progressive()
    }, large ? Math.max(500, delay) : Math.min(180, delay))
  }

  function live() {
    soon(32)
  }

  function preview(scope: Target | null) {
    if (scope && guarded(files)) {
      error.value = { message: 'Local builds are disabled while protection is active.' }
      return Promise.resolve()
    }
    stop()
    target.value = scope
    resetView()
    selected.value = scope && 'part' in scope ? scope.part : ''
    return villa.value && !scope ? start() : progressive()
  }

  async function finest() {
    return (await build('export'))?.glb
  }

  async function render(mode: RenderMode) {
    return (await build(mode))?.media
  }

  function invalidate() {
    stop()
    logs.value = []
    error.value = null
    checked.value = null
    draftMs.value = null
    if (files.loaded && prefs.saved.auto && runtime) soon()
  }

  watch(() => files.epoch, clear, { flush: 'sync' })
  watch([() => files.project.entry, () => files.project.files], invalidate, { deep: true, flush: 'sync' })
  watch(() => JSON.stringify(files.project.vars, (key, v) => villa.value && key === 'shot' ? undefined : v), invalidate, { flush: 'sync' })
  watch(() => files.project.vars.shot, () => {
    if (villa.value && ['export', 'image', 'video'].includes(phase.value ?? '')) stop()
  }, { flush: 'sync' })
  watch(() => prefs.saved.auto, auto => {
    if (!auto) {
      clearTimeout(timer)
      if (phase.value === 'sketch') stop()
    } else if (stale.value) soon()
  }, { flush: 'sync' })

  function goto(file: string | undefined, line: number | undefined, column?: number, focus = true) {
    if (!line) return
    const path = file && file in files.project.files ? file : files.project.entry
    files.show(path)
    spot.value = { file: path, line, column, focus, tick: Date.now() }
  }

  function gotoPart(id: string, focus = false) {
    const at = sheet.value?.lines[id]
    if (at) goto(at.file, at.line, undefined, focus)
    return !!at
  }

  const issues = computed<ForgeIssue[]>(() => (error.value ? [] : (checked.value?.issues ?? [])))
  const warnings = computed<string[]>(() => (error.value ? [] : (checked.value?.warnings ?? [])))
  const booting = computed(() => ['download', 'boot'].includes(status.value.stage) && !version.value)

  return { target, quality, phase, draftMs, preview, villa, gpuReady, progress, status, version, running, stale, since, glb, cloud, report, rough, error, ms, logs, selected, spot, types, owner, initialDirection, initialSheet, sheet, checked, issues, warnings, booting, boot, start, live, soon, finest, render, stop, clear, shutdown, goto, gotoPart }
})
