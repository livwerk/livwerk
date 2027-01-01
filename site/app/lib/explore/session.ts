import { computed, ref, shallowRef, watch, onMounted, onBeforeUnmount } from 'vue'
import type { ForgeRuntime } from '~/forge/types'
import { useRun } from '~/stores/run'
import { usePrefs } from '~/stores/prefs'
import { useProject } from '~/stores/project'
import { activeView, sceneInfo } from '../viewer/active'
import { aligned, compare, unique, verifyScene } from '../directedit/preview'
import { snapshot } from '../review/snapshot'
import { explore, variantProject, type ExploreInput, type Strength, type Variant } from './index'
import { validate, type Result } from './validate'
import { inspectScene } from './trace'

interface Undo { stamp: string; file: string; text: string; line: number }
const saved = new WeakMap<object,Undo>()
const message = (e: unknown) => e instanceof Error ? e.message : String(e)

export function useExplore() {
  const run = useRun(), files = useProject(), prefs = usePrefs()
  const ready = ref(false), busy = ref(''), error = ref(''), note = ref('')
  const trace = shallowRef<Pick<ExploreInput,'details'|'parts'>>()
  const results = shallowRef<Record<string,Result>>({})
  const shown = shallowRef<Variant>()
  const strength = ref<Strength>('subtle')
  const last = shallowRef(saved.get(files))
  const stamp = computed(() => JSON.stringify([files.epoch,files.project.entry,files.project.files,files.project.vars]))
  const canRestore = computed(() => last.value?.stamp === stamp.value && !busy.value && !run.running && !shown.value)
  let engine: ForgeRuntime | undefined, layer: Awaited<ReturnType<typeof compare>> | undefined
  const cache = new Map<string,ArrayBuffer>()
  let token = 0
  const blocked = computed(() => {
    if (!ready.value || run.running) return 'Waiting for the model…'
    if (run.target || run.rough) return 'Run the full scene, not a draft or isolation.'
    if (run.stale || run.error || run.owner !== files.epoch || !run.report || !run.glb) return 'Run the current project first.'
    if (run.villa || run.report.objects.length > 1500) return 'Use a standalone scene with up to 1,500 parts.'
    return ''
  })
  const viewIssue = computed(() => {
    if (!activeView.value) return 'Open the 3D view to verify parts.'
    if (activeView.value.model.clips.length) return 'Animated scenes are read-only.'
    if (sceneInfo.value && sceneInfo.value.scope !== 'All') return 'Switch scene visibility to All for previews.'
    return ''
  })
  const input = computed<ExploreInput | undefined>(() => {
    if (blocked.value || !run.report || !run.selected) return
    return { project:files.project, report:run.report, id:run.selected, ...trace.value }
  })
  const output = computed(() => input.value && explore({...input.value,strength:strength.value}))
  const answer = computed(() => output.value?.ok ? output.value.answer : undefined)
  const choices = computed<readonly Variant[]>(() => trace.value && output.value?.ok ? output.value.choices : [])
  const issue = computed(() => {
    const out = output.value
    if (!out) return ''
    if (!out.ok) return out.error
    if (viewIssue.value) return viewIssue.value
    if (!trace.value) return ''
    if ('blocked' in out) return out.blocked
    try { unique(activeView.value!.model,run.selected) } catch (e) { return message(e) }
    return ''
  })
  function original() {
    layer?.dispose()
    layer = undefined
    shown.value = undefined
  }
  function stop() {
    token++
    if (busy.value) engine?.stop()
    busy.value = error.value = ''
    original()
  }
  function clear() {
    stop()
    results.value = {}
    cache.clear()
  }
  async function inspect() {
    const view = activeView.value, report = run.report
    if (!input.value || busy.value || viewIssue.value || !view || !report || trace.value) return
    const mine = ++token
    error.value = ''
    busy.value = 'Tracing local scene…'
    try {
      const { createForge } = await import('~/forge')
      if (mine !== token) return
      engine ??= createForge({locale:'en'})
      const ready = await engine.ready
      if (mine !== token) return
      if (ready.version !== run.version) throw new Error('Runtime changed. Reload the Playground.')
      const result = await inspectScene(engine,files.project,prefs.saved.check)
      if (mine !== token) return
      if (!aligned(result.report,report)) throw new Error('Trace differs from the full build. Check for unstable outputs.')
      await verifyScene(view,result.glb,result.report)
      if (mine === token) trace.value = {parts:result.parts, details:result.details}
    } catch (e) {
      if (mine === token) error.value = message(e)
    } finally { if (mine === token) busy.value = '' }
  }
  function remember(key: string, glb: ArrayBuffer) {
    const limit = 48 * 1024 * 1024
    if (glb.byteLength > limit) return
    let total = glb.byteLength
    for (const data of cache.values()) total += data.byteLength
    for (const [k,data] of cache) {
      if (total <= limit) break
      total -= data.byteLength
      cache.delete(k)
    }
    cache.set(key,glb)
  }
  async function build(choice?: Variant) {
    const data = input.value, view = activeView.value, glb = run.glb, worker = engine
    if (issue.value || busy.value || !data || !worker || !view || !glb || !trace.value) return
    const part = data.parts?.find(p => p.id === data.id)
    if (!part) return
    stop()
    note.value = ''
    const mine = token
    const queue = choice ? [choice] : choices.value.filter(v => !results.value[v.key])
    let base: Awaited<ReturnType<typeof snapshot>> | undefined
    try {
      for (const v of queue) {
        busy.value = 'Checking ' + v.name + '…'
        let bytes = cache.get(v.key)
        try {
          if (!bytes) {
            base ??= await snapshot(glb,data.report)
            if (mine !== token) return
            const next = variantProject(data,v.key,strength.value)
            const r = await worker.run({entry:next.entry,files:next.files,vars:next.vars,check:prefs.saved.check})
            if (mine !== token) return
            if (!r.ok || !r.report || !r.glb) throw new Error(r.error?.message || 'Build failed.')
            const result = await validate(base,r.glb,r.report,data.id,v)
            if (mine !== token) return
            results.value = {...results.value,[v.key]:result}
            if (result.blocked) continue
            bytes = r.glb
            remember(v.key,bytes)
          }
          if (!choice) continue
          const preview = await compare(view,part,bytes,data.report)
          if (mine !== token || preview.changed.length) {
            preview.dispose()
            if (mine !== token) return
            throw new Error('Scene mismatch: ' + preview.changed.join(', '))
          }
          layer = preview
          layer.show()
          shown.value = v
        } catch (e) {
          if (mine !== token) return
          original()
          cache.delete(v.key)
          results.value = {...results.value,[v.key]:{blocked:message(e)}}
        }
      }
    } finally {
      base?.dispose()
      if (mine === token) busy.value = ''
    }
  }
  function adopt() {
    const v = shown.value, data = input.value
    if (!v || !data || busy.value || !layer || issue.value || !results.value[v.key] || results.value[v.key]?.blocked) return
    const {file,line,column} = v.patch
    const text = files.project.files[file]!
    const after = variantProject(data,v.key,strength.value).files[file]!
    original()
    files.write(file,after)
    last.value = { file, line, text, stamp:stamp.value }
    saved.set(files,last.value)
    run.goto(file,line,column,false)
    note.value = 'Adopted ' + v.name + ' · ' + file + ':' + line
    void run.start()
  }
  function restore() {
    const undo = last.value
    if (!undo || !canRestore.value) return
    clear()
    files.write(undo.file,undo.text)
    last.value = undefined
    saved.delete(files)
    run.goto(undo.file,Math.min(undo.line,undo.text.split('\n').length),1,false)
    note.value = 'Restored ' + undo.file
    void run.start()
  }
  watch([stamp,blocked,viewIssue,activeView,() => run.report,() => run.glb,() => prefs.saved.check],() => {
    clear()
    trace.value = undefined
  },{flush:'sync'})
  watch([() => run.selected,strength],() => {
    clear()
    note.value = ''
  },{flush:'sync'})
  watch([blocked,viewIssue,activeView,() => run.selected,() => run.report,() => prefs.saved.check],() => { void inspect() },{flush:'post'})
  const escape = (e: KeyboardEvent) => { if (e.key === 'Escape' && (shown.value || busy.value)) stop() }
  onMounted(() => {
    ready.value = true
    window.addEventListener('keydown',escape)
  })
  onBeforeUnmount(() => {
    window.removeEventListener('keydown',escape)
    clear()
    engine?.dispose()
  })
  return {run,answer,trace,choices,results,shown,strength,busy,error,note,issue,blocked,canRestore,inspect,stop,build,original,adopt,restore}
}
