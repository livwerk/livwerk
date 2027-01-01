import { computed, inject, onBeforeUnmount, onMounted, provide, ref, shallowRef, watch, type InjectionKey } from 'vue'
import { plain, type Project } from '~/lib/project'
import { useProject } from '~/stores/project'
import { useRun } from '~/stores/run'
import { baseline } from './baseline'
import { vault } from '~/lib/vault'
import { Book, equal, importedOrigin, type Frame } from './frames'
import { Journal } from './journal'

function recorder() {
  const files = useProject()
  const run = useRun()
  const book = new Book()
  const journal = new Journal()
  const head = shallowRef<Frame>()
  const reference = shallowRef<Frame>()
  const preview = shallowRef<Frame>()
  const busy = ref(false)
  const loading = ref(true)
  const pending = ref(false)
  const message = ref('')
  const tips = computed(() => [...book.tips.values()].sort((a, b) => b.at - a.at))
  const branches = computed(() => tips.value.filter(f => f.root === head.value?.root))
  let installing = false
  let disposed = false
  let timer: ReturnType<typeof setTimeout> | undefined
  let since = 0
  let initial: { project: Project, resume: boolean } | undefined
  let original: string | undefined
  let opening = false
  let restoring = files.loaded
  let seekId = 0
  let tabs: string[] | undefined
  let active = ''

  function compare(frame?: Frame) {
    reference.value = frame
    baseline.value = frame ? plain(book.project(frame)) : null
  }

  function pin(frame?: Frame) {
    if (!head.value) return
    compare(frame)
    journal.put({ key: head.value.root, id: frame?.id ?? '' })
  }

  function focus(frame: Frame, fresh = true) {
    if (head.value?.root !== frame.root) compare(book.frames.get(journal.notes.get(frame.root)?.id ?? ''))
    head.value = frame
    preview.value = undefined
    journal.put({ key: 'active', id: frame.id }, fresh ? frame : undefined)
  }

  function install(frame: Frame, switchProject = false) {
    const project = plain(book.project(frame))
    installing = true
    try {
      const replay = !!preview.value
      if (replay) run.stop()
      else run.clear()
      if (switchProject) files.open(project)
      else {
        files.project = project
        files.tabs = (tabs ?? files.tabs).filter(p => Object.hasOwn(project.files, p))
        if (active) files.active = active
        if (!files.tabs.includes(files.active)) files.active = files.tabs[0] ?? project.entry
        if (!files.tabs.length) files.tabs = [project.entry]
        if (!replay) {
          files.epoch++
          void files.save()
        }
      }
      if (!replay) {
        tabs = undefined
        active = ''
      }
    } finally {
      installing = false
    }
    return run.start()
  }

  function unique(prefix: string) {
    const names = new Set(branches.value.map(f => f.name))
    let i = 1
    while (names.has(prefix + ' ' + i)) i++
    return prefix + ' ' + i
  }

  function snapshot(title = '') {
    clearTimeout(timer)
    pending.value = false
    if (!head.value || installing || !files.loaded) return
    const from = preview.value ?? head.value
    if (equal(book.project(from), files.project) && !title) return
    if (preview.value) {
      tabs = undefined
      active = ''
      focus(book.append(plain(files.project), from, 'Edited during replay', unique('Replay')))
      message.value = 'Your replay edit started a new branch.'
    } else focus(book.append(plain(files.project), from, title))
  }

  function changed() {
    if (installing || !files.loaded || !head.value) return
    if (preview.value) return snapshot()
    if (equal(book.project(head.value), files.project)) {
      clearTimeout(timer)
      pending.value = false
      return
    }
    clearTimeout(timer)
    if (!pending.value) since = Date.now()
    pending.value = true
    timer = setTimeout(snapshot, Math.min(380, Math.max(0, since + 1800 - Date.now())))
  }

  function attach(project: Project, resume: boolean) {
    clearTimeout(timer)
    pending.value = false
    tabs = undefined
    active = ''
    message.value = ''
    const note = journal.notes.get('active')
    const last = note && book.frames.get(note.id)
    const shown = note?.preview && book.frames.get(note.preview)
    const same = (f: Frame) => f.data.name === project.name && f.data.from === project.from && equal(book.project(f), project)
    if (resume && last && shown && same(shown) && equal(files.project, project)) {
      focus(last, false)
      void install(last)
      return
    }
    const match = last && same(last) ? last : tips.value.find(same)
    if (match) return focus(match, false)
    const roots = [...book.frames.values()].filter(f => !f.parent)
    const root = roots.find(same)
    if (root) {
      const branch = 'Reopen ' + (tips.value.filter(f => f.root === root.root).length + 1)
      focus(book.append(project, root, 'Reopened original', branch))
      return
    }
    const pristine = resume && files.dirty && importedOrigin(project, original)
    if (pristine) {
      const prior = roots.find(f => equal(book.project(f), pristine))
      const base = prior ?? book.append(pristine, undefined, 'Original')
      if (!prior) journal.put({ key: 'active', id: base.id }, base)
      const branch = prior ? 'Recovered ' + (tips.value.filter(f => f.root === base.root).length + 1) : ''
      focus(book.append(project, base, 'Recovered work', branch))
    } else focus(book.append(project, undefined, 'Original'))
  }

  async function load() {
    loading.value = true
    try {
      const [frames, origin] = await Promise.all([journal.load(), vault.get<string>('origin')])
      original = origin
      if (disposed) return
      for (const f of frames) book.index(f)
      journal.failed.value = false
      loading.value = false
      if (files.loaded) {
        attach(initial?.project ?? plain(files.project), initial?.resume ?? true)
        initial = undefined
        changed()
      }
    } catch {
      loading.value = false
      journal.failed.value = true
    }
  }

  watch(() => files.loaded ? files.epoch : -1, epoch => {
    if (installing || epoch < 0 || (!opening && !restoring && (initial || head.value))) return
    const project = plain(files.project)
    if (loading.value || (!head.value && journal.failed.value)) initial = { project, resume: restoring }
    else attach(project, restoring)
    restoring = false
    opening = false
  }, { immediate: true, flush: 'sync' })
  watch(() => files.project, changed, { deep: true })
  run.$onAction(({ name }) => {
    if (name === 'start' && !preview.value && !installing) snapshot()
  })
  files.$onAction(({ name }) => {
    if (!installing && (name === 'open' || name === 'restore' || name === 'unshelve')) {
      snapshot()
      finish()
      restoring = name === 'restore'
      opening = !restoring
    }
  })

  async function guard(change: (current: Frame) => void) {
    if (busy.value || !head.value) return false
    snapshot()
    const current = head.value
    const shown = preview.value
    message.value = ''
    busy.value = true
    try {
      if (!await journal.flush()) return false
      if (disposed || current !== head.value || shown !== preview.value || !equal(book.project(shown ?? current), files.project)) {
        message.value = 'The project changed. Review and try again.'
        return false
      }
      change(current)
      return true
    } finally {
      busy.value = false
    }
  }

  function checkout(target: Frame, fork = '', restore = false) {
    return guard(current => {
      const other = current.root !== target.root
      const frame = fork ? book.append(book.project(target), target, 'Fork · ' + target.name, fork)
        : restore ? book.append(book.project(target), current, 'Restore · ' + target.name + ' · ' + target.title.slice(0, 60), '', target.id) : target
      focus(frame, !!fork || restore)
      void install(frame, other)
    })
  }

  function commit(expected: Project, project: Project, title: string, source = '', merged = '') {
    if (preview.value || !equal(expected, files.project) || !Object.hasOwn(project.files, project.entry)) {
      message.value = 'Review again against the current project and check the entry file.'
      return Promise.resolve(false)
    }
    return guard(current => {
      const frame = book.append(plain(project), current, title, '', source, merged)
      focus(frame)
      void install(frame)
    })
  }

  async function seek(frame: Frame) {
    const id = ++seekId
    let rendered: Promise<void> | undefined
    const ok = await guard(current => {
      if (id !== seekId) return
      if (!preview.value) {
        tabs = [...files.tabs]
        active = files.active
      }
      preview.value = frame
      journal.put({ key: 'active', id: current.id, preview: frame.id })
      rendered = install(frame)
    })
    await rendered
    return ok && id === seekId && preview.value === frame
  }

  function finish() {
    seekId++
    if (!preview.value || !head.value) return
    snapshot()
    if (!preview.value) return
    focus(head.value, false)
    void install(head.value)
  }

  function leave() {
    snapshot()
    finish()
  }

  function hide() {
    if (document.hidden) snapshot()
  }

  onMounted(() => {
    void load()
    addEventListener('pagehide', leave)
    document.addEventListener('visibilitychange', hide)
  })
  onBeforeUnmount(() => {
    disposed = true
    leave()
    baseline.value = null
    removeEventListener('pagehide', leave)
    document.removeEventListener('visibilitychange', hide)
  })

  const retry = () => head.value ? journal.flush() : load()
  return {
    head, branches, tips, preview, reference, busy, loading, pending, message, book,
    failed: journal.failed, saving: journal.saving, retry, pin, snapshot, checkout, unique, commit, seek, finish,
  }
}

const key: InjectionKey<ReturnType<typeof recorder>> = Symbol('livwerk-history')

export function useRecording() {
  const history = recorder()
  provide(key, history)
  return history
}

export function useHistory() {
  return inject(key, null) ?? useRecording()
}
