import { computed, shallowRef, ref, watch, onBeforeUnmount, onMounted } from 'vue'
import type { ForgeRuntime } from '~/forge/types'
import { activeView } from '~/lib/viewer/active'
import { useRun } from '~/stores/run'
import { useProject } from '~/stores/project'
import { usePrefs } from '~/stores/prefs'
import { handles, type Mode } from './handles'
import { type Action, type Patch, patch } from './change'
import { aligned, compare, unique, verifyScene } from './preview'
import { type Study, type Trace, targetOf, trace } from './trace'
import { check, instruction } from './language'

interface Undo { epoch: number; file: string; before: string; after: string; line: number; entry: string }
const stacks = new WeakMap<object, Undo[]>()
const message = (e: unknown) => e instanceof Error ? e.message : String(e)

export function useDirectEdit() {
  const run = useRun(), files = useProject(), prefs = usePrefs()
  const mode = ref<Mode>('Move')
  const index = ref(0)
  const live = shallowRef<Action>()
  const note = ref('')
  const issue = ref('')
  const mounted = ref(false)
  const busy = ref('')
  const study = shallowRef<Study>()
  const pending = shallowRef<Patch>()
  const affected = shallowRef<string[]>([])
  const accept = ref(false)
  const stack = stacks.get(files) ?? []
  stacks.set(files, stack)
  const last = shallowRef(stack.at(-1))
  const canUndo = computed(() => {
    const u = last.value
    return u && files.epoch === u.epoch && files.project.entry === u.entry && files.project.files[u.file] === u.after
  })
  let engine: ForgeRuntime | undefined
  let preview: Awaited<ReturnType<typeof compare>> | undefined
  let turn = 0
  const stamp = computed(() => JSON.stringify([files.epoch, files.project.entry, files.project.files, files.project.vars]))
  const blocked = computed(() => {
    if (!mounted.value || run.running) return 'Waiting for the model…'
    if (run.target) return 'Return to the full scene before editing.'
    if (run.rough) return 'Use a full run, not a draft.'
    if (run.stale || run.error || run.owner !== files.epoch || !run.report || !run.glb) return 'Run the current project before editing.'
    if (!activeView.value) return 'Open the viewport to edit.'
    if (activeView.value.model.clips.length) return 'Animated scenes are read-only here.'
    if (run.villa || run.report.objects.length > 1500) return 'Use a smaller standalone scene (up to 1,500 objects).'
    return ''
  })
  const selected = computed<{ p?: Trace; problem?: string }>(() => {
    if (!study.value || !run.selected || blocked.value || !activeView.value) return {}
    try {
      const p = targetOf(study.value,run.selected)
      unique(activeView.value.model,p.id)
      return { p }
    } catch (e) { return { problem: message(e) } }
  })
  const target = computed<Trace | undefined>(() => selected.value.p)
  function discard() {
    turn++
    if (busy.value) engine?.stop()
    busy.value = ''
    preview?.dispose()
    preview = undefined
    pending.value = undefined
    affected.value = []
    accept.value = false
    issue.value = ''
  }
  async function map() {
    if (blocked.value || busy.value || study.value || !run.report) return
    const mine = ++turn
    const src = stamp.value
    busy.value = 'Locating source…'
    issue.value = ''
    try {
      const { createForge } = await import('~/forge')
      if (mine !== turn) return
      engine ??= createForge({ locale:'en' })
      const ready = await engine.ready
      if (mine !== turn) return
      if (ready.version !== run.version) throw new Error('Runtime changed. Reload the Playground.')
      const {data, glb} = await trace(engine, files.project, prefs.saved.check)
      if (mine !== turn || src !== stamp.value) return
      if (!aligned(data.report,run.report)) throw new Error('Trace and model differ. Run the full project again.')
      if (!data.parts.length) throw new Error('No traceable shapes. Use Livwerk pieces, not raw meshes or batches.')
      if (!activeView.value) return
      await verifyScene(activeView.value,glb,data.report)
      if (mine === turn && src === stamp.value) study.value = data
    } catch (e) {
      if (mine === turn) issue.value = message(e)
    } finally {
      if (mine === turn) busy.value = ''
    }
  }
  watch([blocked, stamp, activeView, () => run.report, () => run.glb], () => {
    discard()
    study.value = undefined
  }, {flush:'sync'})
  watch([blocked, activeView, () => run.report, () => run.glb, stamp], () => {
    if (!blocked.value) void map()
  }, {flush:'post'})
  watch(() => run.selected, () => {
    if (busy.value !== 'Locating source…') discard()
    note.value = ''
  }, {flush:'sync'})
  watch(target, p => {
    index.value = p?.points[0]?.index ?? 0
    if (p && !p.points.length && mode.value === 'Points') mode.value = 'Move'
  })
  watch([target, activeView, mode, index, busy, pending], (_, __, cleanup) => {
    if (!activeView.value || !target.value || pending.value || busy.value) return
    cleanup(handles(activeView.value,target.value,mode.value,index.value, {
      live: a => { live.value = a }, point: i => { index.value = i }, preview: a => void propose(a),
    }))
  },{ flush:'post' })

  async function propose(input: Action | string) {
    if (blocked.value || busy.value || !study.value || !activeView.value || !engine || pending.value) return
    const data = study.value, view = activeView.value
    const src = stamp.value
    note.value = issue.value = ''
    let mine = turn
    try {
      const parsed = typeof input === 'string' ? instruction(input, data, run.selected) : undefined
      const p = targetOf(data,parsed?.id ?? run.selected)
      unique(view.model,p.id)
      const action = check(parsed ? parsed.request(p) : input as Action)
      const edit = patch(files.project, data, p, action)
      if (edit.next === files.project.files[edit.file]) throw new Error('No changes.')
      run.selected = p.id
      mine = ++turn
      busy.value = 'Building preview…'
      pending.value = edit
      const result = await engine.run({ entry: files.project.entry, files: {...files.project.files,[edit.file]:edit.next}, vars: {...files.project.vars}, check:prefs.saved.check })
      if (mine !== turn || stamp.value !== src) return
      if (!result.ok || !result.report || !result.glb) throw new Error(result.error?.message ?? 'No preview.')
      const ids = new Set(result.report.objects.map(o => o.id))
      if (ids.size !== data.report.objects.length || result.report.objects.length !== ids.size || data.report.objects.some(o => !ids.has(o.id))) throw new Error('This edit changes part identities. Edit the source manually.')
      const draft = await compare(view,p,result.glb,data.report)
      if (mine !== turn || stamp.value !== src) return draft.dispose()
      const others = new Set(draft.changed)
      const unsafe = data.parts.find(q => others.has(q.id) && (q.name === p.name || q.index !== undefined && q.index === p.index || q.shared || q.owner && q.owner.part === p.owner?.part))
      if (unsafe) {
        draft.dispose()
        throw new Error('Another shared or same-name part would change: ' + unsafe.path + '. Nothing written.')
      }
      affected.value = draft.changed
      preview = draft
      preview.show()
    } catch (e) {
      if (mine === turn) {
        preview?.dispose()
        preview = undefined
        pending.value = undefined
        issue.value = message(e)
      }
    } finally {
      if (mine === turn) busy.value = ''
    }
  }
  function commit() {
    const edit = pending.value
    if (!edit || !preview || blocked.value || busy.value || (affected.value.length && !accept.value)) return
    const {file,line,column,next} = edit
    const before = files.project.files[file]!
    discard()
    last.value = {file,line,before,after:next,entry:files.project.entry,epoch:files.epoch}
    stack.push(last.value)
    if (stack.length > 20) stack.shift()
    files.write(file,next)
    run.goto(file,line,column,false)
    note.value = 'Applied to ' + file + ':' + line
    void run.start()
  }
  function undo() {
    if (!canUndo.value || !last.value || busy.value || pending.value || run.running) return
    const u = last.value
    discard()
    stack.pop()
    last.value = stack.at(-1)
    files.write(u.file,u.before)
    run.goto(u.file,Math.min(u.line,u.before.split('\n').length),1,false)
    note.value = 'Restored ' + u.file
    void run.start()
  }
  function escape(e: KeyboardEvent) { if (e.key === 'Escape' && pending.value) discard() }
  onMounted(() => {
    mounted.value = true
    window.addEventListener('keydown', escape)
  })
  onBeforeUnmount(() => {
    window.removeEventListener('keydown', escape)
    discard()
    engine?.dispose()
  })
  return {run, index, mode, target, selected, issue, note, pending, blocked, busy, live, study, affected, accept, canUndo, undo, propose, discard, commit, map}
}
