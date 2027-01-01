import type { ForgeReport } from '~/forge/types'
import { examples, loadExample } from '../examples'
import type { Project } from '../project'

export async function readyMade(project: Project, signal: AbortSignal) {
  const id = project.from?.startsWith('example:') ? project.from.slice(8) : ''
  const base = examples.find((e) => e.id === id)?.ready
  if (!base || Object.keys(project.vars).length) return null
  const original = (await loadExample(id))?.files ?? {}
  const names = Object.keys(project.files)
  if (names.length !== Object.keys(original).length || names.some((name) => project.files[name] !== original[name])) return null
  const [glb, report] = await Promise.all([fetch(base + '.glb', { signal }), fetch(base + '.json', { signal })])
  if (!glb.ok || !report.ok) return null
  return { glb: await glb.arrayBuffer(), report: (await report.json()) as ForgeReport }
}
