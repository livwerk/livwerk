import type { ForgeReport, ForgeVar } from '~/forge/types'
import type { Project } from '../project'
import type { Site } from '../directedit/source'
import type { Trace } from '../directedit/trace'
import { sources, type Evidence } from './source'

export interface Details {
  path: string
  links: { path: string; kind: string }[]
  title?: string
  note?: string
  params?: Record<string, { value: ForgeVar; min?: number; max?: number; unit?: string; note?: string }>
  tags?: string[]
  slot?: { part: string; name: string; path?: string }
}
export interface ExploreInput {
  project: Project
  report: ForgeReport
  parts?: Trace[]
  details?: Details[]
  id: string
}
interface Edge { id: string; kind: string; evidence?: Evidence }
const only = <T>(items: T[]) => items.length === 1 ? items[0] : undefined
const literal = (s: Site) => {
  const name = s.call.arguments[0]
  return name?.type === 'Literal' && typeof name.value === 'string' ? name.value : undefined
}
const leaf = (s: string) => s.split('.').at(-1)!.split('#')[0]!
const same = (s: Site, t: Site) => s.file === t.file && s.start === t.start && s.code === t.code
const guide: Record<string,string> = {
  box:'Edit size [width, height, depth] along local X, Y, Z. Keep round below half the shortest edge.',
  ball:'Change radius (half the diameter), or use three radii for an ellipsoid.',
  lathe:'Edit profile pairs [radius, height]. Move the widest radius for girth and the highest point for height.',
  plate:'Edit the outline points and extrusion thickness independently.',
  torus:'Change radius for the ring and tube for the thickness of its section.',
  tube:'Edit path for reach, radius or section for thickness. Move referenced anchors at their source.',
  ribbon:'Edit path for reach and width / thick for the cross-section.',
  limb:'Edit the path and its radii. Anchored endpoints follow their drivers.',
  loft:'Move the sections and resize their outlines at the source.',
}
const list = (ids: string[]) => ids.slice(0,5).join(', ') + (ids.length > 5 ? ' + ' + (ids.length-5) : '')

export function queryPart(input: ExploreInput) {
  const {project,report,id,parts = [],details = []} = input
  const object = only(report.objects.filter(o => o.id === id))
  if (!object) throw new Error('Select one unique part from this report.')
  const {all,sites,skipped} = sources(project.files,report.params.map(p => p.name))
  const rows = new Map<string,Trace[]>()
  const info = new Map(details.map(d => [d.path,d]))
  for (const p of parts) {
    const l = rows.get(p.id) ?? []
    l.push(p)
    rows.set(p.id,l)
  }
  const byPath = new Map<string,string>()
  const bySite = new Map<Site,string[]>()
  const found = new Map<string,Site>()
  const traces = new Map<string,Trace>()
  function resolve(key: string) {
    const t = only(rows.get(key) ?? [])
    if (t) {
      traces.set(key,t)
      byPath.set(t.path,key)
      if (t.site) return sites.find(s => same(s,t.site!))
    }
    const loc = report.lines[key]
    const candidates = loc ? sites.filter(s => s.file === loc.file && s.line <= loc.line && loc.line <= s.line + s.code.split('\n').length - 1) : []
    const name = t?.name ?? leaf(key)
    return only(candidates.filter(s => literal(s) === name)) ?? only(candidates) ?? only(sites.filter(s => literal(s) === name))
  }
  for (const o of report.objects) {
    const s = resolve(o.id)
    if (!s) continue
    found.set(o.id,s)
    const l = bySite.get(s) ?? []
    l.push(o.id)
    bySite.set(s,l)
  }
  const t = traces.get(id), site = found.get(id)
  const analysis = site && all.get(site)
  const path = t?.path ?? id, detail = info.get(path), owner = info.get(t?.owner?.path ?? path)
  const shape = t?.shape ?? site?.name ?? 'unresolved shape'
  const parent = path.includes('.') ? path.slice(0,path.lastIndexOf('.')) : undefined
  const siblings = (site && bySite.get(site) || []).filter(x => x !== id)
  const loc = report.lines[id]
  const source: Evidence | undefined = site ? {file:site.file,line:site.line,column:site.column,code:site.code} : loc && {
    ...loc, column:1, code:project.files[loc.file]?.split('\n')[loc.line - 1] ?? '',
  }
  const edges = new Map<string,Edge[]>(), reverse = new Map<string,Edge[]>()
  const put = (map: Map<string,Edge[]>, key: string, edge: Edge) => {
    const a = map.get(key) ?? []
    a.push(edge)
    map.set(key,a)
  }
  for (const {id:key} of report.objects) {
    const p = traces.get(key), s = found.get(key)
    const links = new Map<string,Edge>()
    const exact = new Set<Site>()
    for (const link of info.get(p?.path ?? key)?.links ?? []) {
      const other = byPath.get(link.path)
      if (!other || other === key) continue
      links.set(other,{id:other, kind:link.kind})
      const q = found.get(other)
      if (q) exact.add(q)
    }
    for (const [q,evidence] of s && all.get(s)?.inputs || []) {
      const matches = bySite.get(q) ?? []
      for (const other of matches) {
        const known = links.get(other)
        if (known) known.evidence = evidence
        else if (other !== key && !exact.has(q)) links.set(other,{id:other,kind:matches.length > 1 ? 'possible family' : 'source',evidence})
      }
    }
    for (const edge of links.values()) {
      put(edges,key,edge)
      put(reverse,edge.id,{...edge,id:key})
    }
  }
  function walk(map: Map<string,Edge[]>) {
    const seen = new Set([id]), queue = [id], result: {id:string;via:string}[] = []
    for (const via of queue) for (const e of map.get(via) ?? []) if (!seen.has(e.id)) {
      seen.add(e.id)
      queue.push(e.id)
      if (via !== id) result.push({id:e.id,via})
    }
    return result
  }
  const inputs = edges.get(id) ?? [], dependents = reverse.get(id) ?? []
  const upstream = walk(edges), downstream = walk(reverse)
  const inherited = new Map<string,Evidence>()
  for (const [s,a] of all) {
    if (s.name !== 'group' || !site || !a.inputs.has(site)) continue
    for (const [k,v] of a.controls) inherited.set(k,v)
  }
  const used = new Map([...inherited,...(analysis?.controls ?? [])])
  const controls = Array.from(used,([name,at]) => {
    const local = owner?.params?.[name]
    const global = report.params.find(p => p.name === name)
    const config = local ?? global
    const also = new Set<string>()
    for (const [s,a] of all) if (a.controls.has(name)) {
      const targets = s.name === 'group' ? [...a.inputs.keys()] : [s]
      for (const q of targets) for (const x of bySite.get(q) ?? []) if (x !== id) also.add(x)
    }
    return { name, at, scope:local ? 'owner' : global ? 'project' : 'source', value:local?.value ?? project.vars[name] ?? global?.value,
      min:config?.min, max:config?.max, unit:typeof config?.unit === 'string' ? config.unit : '', note:config?.note,
      drives:analysis?.fields.filter(f => f.controls.includes(name)).map(f => f.key) ?? [], inherited:!analysis?.controls.has(name), also:[...also] }
  })
  const dimensions = analysis?.fields ?? []
  const driving = controls.filter(c => c.drives.length).map(c => c.name)
  const placement = site?.code ?? ''
  const how = [placement,...(analysis?.edits ?? []).map(e => e.code)].join(' ').match(/\.(on|under|at|center|hang|pin|against|beside|inside|lay)\s*\(/)?.[1]
  const why = [site || t ? 'Created as ' + shape + (analysis?.generator ? ' by ' + analysis.generator + '()' : '') + (parent ? ' in ' + parent : '') + '.' : 'Listed in the build; constructor not resolved.',
    driving.length ? 'Dimensions reference ' + list(driving) + '.' : '',
    how ? 'Placed with .' + how + '().' : '', inputs.length ? 'Uses ' + list(inputs.map(e => e.id)) + '.' : '',
    dependents.length ? 'Referenced by ' + list(dependents.map(e => e.id)) + '.' : '', owner?.note ?? ''].filter(Boolean).join(' ')
  const affected = [...dependents,...downstream].map(e => e.id)
  const change = affected.length ? 'Resizing or moving may shift anchors or rebuild ' + list(affected) + '.' : 'No downstream reference found. Check contacts and any scripted lookups.'
  const deletion = [dependents.length ? 'Retarget references in ' + list(dependents.map(e => e.id)) + ' first; removing the binding can break the build.' : 'Check for dynamic references before removing the constructor.',
    parent ? 'Check the child list of ' + parent + '.' : '', siblings.length ? 'This call also produces ' + list(siblings) + '; do not remove the whole call.' : ''].filter(Boolean).join(' ')
  const resize = [/^(rod|cone|cyl|cylinder)$/.test(shape) ? 'Edit height on Y and radius for half the base diameter. top sets the tip radius.' : guide[shape] ?? 'Inspect the source dimensions or the owning factory.',
    driving.length ? 'For a parametric change, start with ' + list(driving) + ' in Controls. Check shared uses first.' : '',
    t?.editable ? 'For +10% local width only, use .grow([1.1, 1, 1]) before build.' : '',
    siblings.length ? 'Shared constructor: target this exact path, not the whole family.' : ''].filter(Boolean).join(' ')
  const warnings = ['Source links and control uses are estimates. Dynamic calls, branches, scopes and imported helpers may hide or overstate dependencies. Deletion is not executed.']
  if (!t) warnings.push('No unique runtime trace. Source inferred from report lines or a literal name.')
  if (!analysis) warnings.push('No matching JS constructor. Missing links do not prove independence.')
  if (skipped.length) warnings.push('Partial source coverage: ' + list(skipped) + '.')
  return { id, path, parent, shape, why, source, binding:analysis?.binding, generator:analysis?.generator, edits:analysis?.edits ?? [],
    owner:t?.owner, ownerTitle:owner?.title, slot:detail?.slot, tags:detail?.tags, controls, values:Array.from(analysis?.values ?? [],([name,at]) => ({name,at})),
    inputs, dependents, upstream, downstream, siblings, impact:{ change, deletion, affected },
    resize, dimensions, fields:t?.fields, size:object.size, triangles:object.tris,
    issues:report.issues.filter(i => i.who === id || i.with === id || i.who === path || i.with === path), warnings }
}
