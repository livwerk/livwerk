import { computed, inject, onBeforeUnmount, provide, ref, shallowRef, watch, type InjectionKey } from 'vue'
import { useProject } from '~/stores/project'
import { useRun } from '~/stores/run'
import { changed, incoming, picker, readFolder, type Snapshot } from './folder'
import type { Project } from '~/lib/project'

function follow() {
  const files = useProject()
  const run = useRun()
  const folder = shallowRef<Awaited<ReturnType<NonNullable<ReturnType<typeof picker>>>>>()
  const live = ref(false)
  const incomingState = shallowRef<Snapshot>()
  const base = shallowRef<Project>()
  const scanning = ref(false)
  const error = ref('')
  const last = shallowRef<string[]>([])
  const generation = ref(0)
  const pending = computed(() => base.value && incomingState.value ? incoming(base.value, files.project, incomingState.value.project) : undefined)
  const edited = computed(() => base.value ? changed(base.value, files.project) : [])
  let timer: ReturnType<typeof setTimeout> | undefined
  let previous: Snapshot | undefined
  let opening = false

  function disconnect() {
    clearTimeout(timer)
    generation.value++
    folder.value = undefined
    base.value = undefined
    incomingState.value = undefined
    previous = undefined
    last.value = []
    scanning.value = false
    live.value = false
    error.value = ''
  }
  watch(() => files.epoch, () => { if (!opening) disconnect() }, { flush: 'sync' })
  onBeforeUnmount(disconnect)

  function apply() {
    const next = incomingState.value?.project
    if (!next || error.value) return
    const plan = pending.value
    if (!plan) {
      if (!files.loaded || !window.confirm('Open this folder as a separate project? Your current edits will be kept in the Playground.')) return
      opening = true
      try {
        run.clear()
        files.open({ ...next, files: { ...next.files } })
        base.value = next
      } finally { opening = false }
    } else {
      if (!plan.paths.length || plan.conflicts.length) return
      last.value = plan.paths
      base.value = next
      files.project.files = plan.files
      files.project.entry = plan.entry
      files.tabs = files.tabs.filter(t => Object.hasOwn(plan.files, t))
      if (!files.tabs.includes(files.active)) files.show(plan.entry)
    }
    void run.start()
  }

  async function scan() {
    if (!folder.value || scanning.value) return
    clearTimeout(timer)
    const session = generation.value
    const current = () => generation.value === session
    scanning.value = true
    try {
      const next = await readFolder(folder.value, current)
      if (!current()) return
      const stable = previous && !changed(previous.project, next.project).length
      previous = next
      error.value = ''
      if (stable || !base.value) {
        incomingState.value = next
        if (live.value && base.value) apply()
      } else incomingState.value = undefined
    } catch (e) {
      if (current()) {
        previous = undefined
        incomingState.value = undefined
        error.value = e instanceof Error ? e.message : String(e)
      }
    } finally {
      if (current()) {
        scanning.value = false
        timer = setTimeout(scan, document.hidden ? 4000 : 900)
      }
    }
  }

  async function choose() {
    const open = picker()
    if (!open) return
    try {
      const root = await open({ mode: 'read' })
      disconnect()
      folder.value = root
      await scan()
    } catch (e) {
      if (!(e instanceof DOMException && e.name === 'AbortError')) error.value = String(e)
    }
  }
  return { choose, folder, disconnect, scan, apply, live, base, incomingState, last, pending, edited, error, scanning }
}
const key: InjectionKey<ReturnType<typeof follow>> = Symbol('local-team')
export function useTeam() {
  const team = follow()
  provide(key, team)
  return team
}
export const useLocalFolder = () => inject(key)!
