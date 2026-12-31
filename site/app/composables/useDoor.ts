import { examples, loadExample } from '~/lib/examples'
import { showcases } from '~/lib/showcase'
import { type Project, blank } from '~/lib/project'
import { readLink } from '~/lib/share'
import { readFiles } from '~/lib/zip'
import { useProject } from '~/stores/project'
import { useRun } from '~/stores/run'

export function useDoor() {
  const { t } = useI18n()
  const toast = useToast()
  const files = useProject()
  const run = useRun()
  const route = useRoute()
  const textOf = useLocaleText()

  function enter(next: Project, label: string) {
    run.clear()
    const old = files.open(next)
    run.start()
    if (!old) return
    const kept = files.shelf[0]!
    toast.add({
      title: t('door.opened', { name: label }),
      description: t('door.kept', { name: old.name }),
      duration: 9000,
      actions: [{ label: t('play.undo'), color: 'neutral', variant: 'outline', onClick: () => back(kept) }],
    })
  }

  function back(kept: (typeof files.shelf)[number]) {
    run.clear()
    files.unshelve(kept)
    run.start()
  }

  async function example(id: string, finish?: string) {
    const p = await loadExample(id)
    if (p && finish && showcases.find(s => s.source?.example === id)?.shots.some(shot => shot.finish === finish)) p.vars.finish = finish
    if (p) enter(p, textOf(examples.find((e) => e.id === id)?.text).title ?? id)
    return !!p
  }

  async function bring(list: File[]) {
    try {
      const { project, skipped } = await readFiles(list)
      if (!project) return toast.add({ title: t('door.noEntry'), color: 'error' })
      enter(project, project.name)
      if (skipped.length) toast.add({ title: t('door.skipped', { names: skipped.slice(0, 5).join(', ') }), color: 'warning' })
    } catch (e) {
      toast.add({ title: t('door.badFile'), description: String((e as Error)?.message ?? e), color: 'error' })
    }
  }

  async function arrive() {
    const { hash, query } = route
    const id = typeof query.example === 'string' ? query.example : ''
    let link: Project | null = null
    try {
      link = readLink(hash)
    } catch {
      toast.add({ title: t('door.badLink'), color: 'error' })
    }
    const had = await files.restore()
    if (had) files.loaded = true
    if (hash || id) history.replaceState(history.state, '', location.pathname)
    if (link) return enter(link, link.name)
    if (id && (await example(id, typeof query.finish === 'string' ? query.finish : undefined))) return
    if (had) return void run.start()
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

  return { enter, back, example, bring, arrive, again }
}
