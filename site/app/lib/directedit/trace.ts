import type { Project } from '~/lib/project'
import type { ForgeRuntime, ForgeReport } from '~/forge/types'
import { instrument, type Site } from './source'

export type Triple = [number, number, number]
export type Frame = { t: Triple; m: Triple[]; flip: boolean; s: number }
export type Point = { index: number; xy: number[]; round?: number }
export type Curve = 'profile' | 'outline' | 'path'
export interface Trace {
  id: string
  path: string
  kind: string
  name: string
  shape: string
  index?: number
  owner?: { path?: string; part: string }
  world: Frame
  space?: Frame
  stretch: Triple
  mid: Triple
  shift: Triple
  extent: Triple
  curve?: Curve
  count: number
  points: Point[]
  editable: boolean
  fields: Record<string, number | number[]>
  shared: boolean
  site?: Site
}

export interface Study {
  parts: Trace[]
  sites: Site[]
  report: ForgeReport
}

function hook(mark: string) {
  return `
;import { scene as __lwScene, livwerk as __lwAPI } from 'livwerk'
{
  const mark = ${JSON.stringify(mark)}
  const parts = __lwScene.select('*')
  __lwAPI.stage.list({})
  const source = p => p && __lwScene.describe(p, { source: true }).source
  for (const p of parts) {
    if (p.kind === 'group' || p.ids?.length !== 1) continue
    const {path, owner} = source(p) || {}
    if (!path) continue
    const shape = p.born?.title || p.kind
    const [x, o] = p.born?.args || []
    const fields = {}
    const main = {box:'size',ball:'radius',lathe:'profile',plate:'outline',tube:'path',limb:'path',ribbon:'path'}[shape]
    const args = main ? { ...o, [main]:x } : x
    for (const k of ['size','radius','height','depth','tube','thick','width','round','top']) {
      const v = args?.[k]
      if (Number.isFinite(v) || Array.isArray(v) && v.length <= 64 && v.every(Number.isFinite)) fields[k] = v
    }
    const points = []
    const curve = ['path','outline','profile'].includes(main) ? main : null
    if (curve && Array.isArray(x) && x.length <= 150) x.forEach((q,index) => {
      const xy = Array.isArray(q) ? q : curve === 'profile' ? [q?.radius,q?.height] : q?.at
      if (Array.isArray(xy) && xy.length === (curve === 'path' ? 3 : 2) && xy.every(Number.isFinite)) points.push({xy,index,round:Number.isFinite(q.round) ? q.round : undefined})
    })
    let shift = [0,0,0], movable = true
    try {
      const result = (p.nudges || []).reduce((v, fn) => fn(v), {t:shift})
      if (result.m || !result.t.every(Number.isFinite)) movable = false
      else shift = result.t
    } catch { movable = false }
    const row = {id:p.ids[0], index:p[Symbol.for(mark)],
      name:p.name, path, owner, shape, kind:p.kind, fields, curve, points, count:curve ? x?.length : 0, shared:!!p.shared,
      editable:movable && !p.held && !p.guest && !p.twin && !p.game?.hinge && !p.game?.rail,
      shift, mid:p.mid, extent:p.extent, stretch:p.stretch, world:p.world(), space:p.parent?.world()}
    console.log(mark + JSON.stringify(row))
  }
}
`
}

export async function trace(engine: ForgeRuntime, project: Project, check: boolean) {
  const mark = 'lwSource' + Math.random().toString(36).slice(2)
  const { traced, sites } = instrument(project.files, mark)
  traced[project.entry] += hook(mark)
  const parts: Trace[] = []
  const off = engine.onLog(({ text }) => {
    const i = text.indexOf(mark)
    if (i < 0) return
    try {
      const p = JSON.parse(text.slice(i + mark.length)) as Trace
      if (typeof p.id === 'string' && p.path && p.world) parts.push(p)
    } catch {}
  })
  try {
    const result = await engine.run({ entry: project.entry, files: traced, vars: { ...project.vars }, check })
    if (!result.ok || !result.report || !result.glb) throw new Error(result.error?.message || 'Could not trace this project.')
    for (const p of parts) if (p.index !== undefined) p.site = sites[p.index]
    return { data: { parts, sites, report: result.report }, glb: result.glb }
  } finally { off() }
}

export function targetOf(study: Study, id: string) {
  const matches = study.parts.filter(p => p.id === id)
  const p = matches[0]
  if (!p) throw new Error('No verified piece. Use named, unmerged Livwerk shapes before build.')
  if (matches.length !== 1 || p.shared || study.parts.filter(q => q.path === p.path).length !== 1) throw new Error('Merged or instanced geometry: separate the instances first.')
  if (!p.editable) throw new Error('Joint, twin or assembly placement: edit its driver instead.')
  return p
}
