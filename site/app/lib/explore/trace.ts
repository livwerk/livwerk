import type { Project } from '~/lib/project'
import type { ForgeRuntime } from '~/forge/types'
import { trace } from '../directedit/trace'
import type { Details } from './query'

function inspect(mark: string) {
  return `
;import { scene as ${mark}, livwerk as ${mark}api } from 'livwerk'
{
  const pieces = ${mark}.select('*')
  ${mark}api.stage.list({})
  const info = new Map(pieces.map(p => [p, ${mark}.describe(p, { source: true })]))
  const pathOf = p => info.get(p)?.source?.path
  for (const p of pieces) {
    const path = pathOf(p)
    if (!path) continue
    const { source, params, note, title } = info.get(p)
    const links = []
    const link = (q,kind) => {
      const at = pathOf(q) || pathOf(q?.piece) || pathOf(q?.of?.piece)
      if (at && at !== path && !links.some(x => x.path === at)) links.push({ path:at, kind })
    }
    link(p.base, 'placement')
    if (['tube','limb','ribbon'].includes(p.born?.title)) {
      const points = p.born.args[0]
      if (Array.isArray(points)) for (const q of points) link(q, 'path')
    }
    for (const q of [].concat(p.opts?.over ?? [])) link(q, 'drape')
    console.log("${mark}" + JSON.stringify({path, links, params, note, title, slot:source.slot, tags:p.tagged}))
  }
}
`
}

export async function inspectScene(engine: ForgeRuntime, project: Project, check: boolean) {
  const mark = '__lwExplore' + Math.random().toString(36).slice(2)
  const details: Details[] = []
  const files = { ...project.files }
  files[project.entry] += inspect(mark)
  const off = engine.onLog(({text}) => {
    const i = text.indexOf(mark)
    if (i < 0) return
    try {
      const row = JSON.parse(text.slice(i + mark.length)) as Details
      if (typeof row.path === 'string' && Array.isArray(row.links)) details.push(row)
    } catch {}
  })
  try {
    const {data,glb} = await trace(engine,{...project,files},check)
    return {parts:data.parts, report:data.report, details, glb}
  } finally { off() }
}
