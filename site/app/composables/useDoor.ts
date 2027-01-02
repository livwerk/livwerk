import { examples, loadExample } from '~/lib/examples'
import { showcases } from '~/lib/showcase'
import { type Project, blank } from '~/lib/project'
import { directory } from '~/lib/parts/directory'
import { playable } from '~/lib/parts/project'
import { readLink } from '~/lib/share'
import { readFiles } from '~/lib/zip'
import { usePrefs } from '~/stores/prefs'
import { useProject } from '~/stores/project'
import { useRun } from '~/stores/run'

export function useDoor() {
  const { t } = useI18n()
  const toast = useToast()
  const files = useProject()
  const run = useRun()
  const prefs = usePrefs()
  const route = useRoute()
  const textOf = useLocaleText()

  function enter(next: Project, label: string) {
    const old = files.open({ ...next, name: files.freshName(next.name) })
    if (!files.empty) void run.start()
    if (!old) return
    toast.add({
      title: t('door.opened', { name: label }),
      description: t('door.kept', { name: old.name }),
      duration: 9000,
      actions: [{ label: t('play.undo'), color: 'neutral', variant: 'outline', onClick: () => reopen(old.id) }],
    })
  }

  async function reopen(id: string, copy = false) {
    if (!copy && files.currentId === id) return true
    const item = await files.read(id)
    if (!item) {
      toast.add({ title: t('projects.unavailable'), color: 'error' })
      return false
    }
    if (copy) files.open({ ...item.project, name: files.freshName(t('projects.copyName', { name: item.project.name })) })
    else files.open(item.project, item)
    if (!files.empty) void run.start()
    return true
  }

  async function example(id: string, finish?: string, spokes = 0) {
    const p = await loadExample(id)
    if (p && id === 'supercar' && spokes >= 5 && spokes <= 14) p.vars.spokes = Math.round(spokes)
    if (p && finish && showcases.find(s => s.source?.example === id)?.shots.some(shot => shot.finish === finish)) p.vars.finish = finish
    if (p) enter(p, textOf(examples.find((e) => e.id === id)?.text).title ?? id)
    return !!p
  }

  async function part(spec: string, slot: string, other: string) {
    try {
      const all = await directory()
      const [main, swap] = [spec, other].map((s) => all.find((p) => p.spec === s))
      if (!main || (slot && !swap)) throw new Error('Not in the parts directory: ' + (main ? other : spec))
      enter(await playable(main, slot && swap ? { slot, part: swap } : undefined), main.title)
      return true
    } catch (e) {
      toast.add({ title: t('door.badPart', { name: spec }), description: String((e as Error)?.message ?? e), color: 'error' })
      return false
    }
  }

  async function bring(list: File[]) {
    try {
      const scan = list.find(f => /\.(ply|splat)$/i.test(f.name))
      if (scan) {
        run.cloud = await scan.arrayBuffer()
        prefs.saved.live = true
        return
      }
      const { project, skipped } = await readFiles(list)
      if (!project) return toast.add({ title: t('door.noEntry'), color: 'error' })
      enter(project, project.name)
      if (skipped.length) toast.add({ title: t('door.skipped', { names: skipped.slice(0, 5).join(', ') }), color: 'warning' })
    } catch (e) {
      toast.add({ title: t('door.badFile'), description: String((e as Error)?.message ?? e), color: 'error' })
    }
  }

  async function arrive(lesson?: ReturnType<typeof takeLesson>) {
    const { hash, query } = route
    const text = (value: unknown) => typeof value === 'string' ? value : ''
    const id = text(query.example), spec = text(query.part)
    let link: Project | null = null
    try {
      link = readLink(hash)
    } catch {
      toast.add({ title: t('door.badLink'), color: 'error' })
    }
    const had = await files.restore()
    if (had) files.loaded = true
    if (hash || id || spec) history.replaceState(history.state, '', location.pathname)
    if (link) return enter(link, link.name)
    if (id && (await example(id, typeof query.finish === 'string' ? query.finish : undefined, Number(query.spokes)))) {
      if (!lesson) return
      run.initialDirection = lesson.direction
      run.initialSheet = lesson.sheet
      run.selected = lesson.picked
      if (lesson.picked) run.gotoPart(lesson.picked)
      return
    }
    if (spec && (await part(spec, text(query.slot), text(query.with)))) return
    if (had) {
      if (!files.empty) void run.start()
      return
    }
    if (examples[0]) return void (await example(examples[0].id))
    enter(blank(), 'untitled')
  }

  async function again(e: HashChangeEvent) {
    const hash = new URL(e.newURL).hash
    if (!hash.startsWith('#p1=')) return
    try {
      const link = readLink(hash)
      if (link) enter(link, link.name)
    } catch {
      toast.add({ title: t('door.badLink'), color: 'error' })
    }
    history.replaceState(history.state, '', location.pathname)
  }

  return { enter, reopen, example, bring, arrive, again }
}
