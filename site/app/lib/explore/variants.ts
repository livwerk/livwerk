import { scanSite, type Site } from '../directedit/source'
import { targetOf, type Trace } from '../directedit/trace'
import type { ExploreInput } from './query'

export type Strength = 'subtle' | 'bold'
export interface Variant {
  key: string
  name: string
  kind: 'shape' | 'finish'
  modifier: string
  note: string
  patch: { file: string; line: number; column: number; offset: number; insert: string }
}

function recipes(shape: string, strength: Strength, part?: Trace) {
  const bold = strength === 'bold'
  const options: Omit<Variant,'patch'>[] = []
  function add(key: string, name: string, modifier: string, note: string, kind: Variant['kind'] = 'shape') {
    options.push({ key, name, modifier, note, kind })
  }
  if (/^(box|cyl|rod|cone|cylinder)$/.test(shape) && part) {
    const size = part.fields.size, r = part.fields.radius, h = part.fields.height
    const min = Array.isArray(size) ? Math.min(...size) : typeof r === 'number' && typeof h === 'number' ? Math.min(r * 2,h) : 0
    const soft = +(min * (bold ? .38 : .24)).toFixed(7)
    if (soft > 0) {
      add('soft','Soft edge','.round(' + soft + ')','Round edges to ' + +(soft * 1000).toFixed(3) + ' mm.')
      if (part.fields.round) add('crisp','Crisp edge','.round(' + +(min * .055).toFixed(7) + ')','Set edge radius to 5.5% of the minor span.')
    }
  }
  const neck = bold ? 0.62 : 0.82
  add('taper','Taper', '.taper(' + neck + ', { from: "bottom" })', 'Keep the base, narrow the top to ' + Math.round(neck * 100) + '%.')
  add('waist','Waist', '.taper([1, ' + neck + ', 1], { from: "bottom" })', 'Pinch the middle and keep both ends.')
  if (!/^(ball|lathe|cyl|rod|cone|torus)$/.test(shape)) {
    const angle = bold ? 30 : 12
    add('twist','Twist','.twist(' + angle + ', { from: "bottom" })','Turn the top ' + angle + '° around local Y.')
  }
  add('slim','Slim',bold ? '.grow([0.72, 1, 0.72])' : '.grow([0.9, 1, 0.9])','Keep local height, narrow X and Z by ' + (bold ? 28 : 10) + '%.')
  add('broad','Broad stance',bold ? '.grow([1.32, 0.82, 1])' : '.grow([1.14, 0.94, 1])',bold ? '+32% width, −18% height.' : '+14% width, −6% height.')
  add('arch','Sweep',bold ? '.bend(28)' : '.bend(12)','Bend toward the front by ' + (bold ? 28 : 12) + '°.')
  add('ink','Ink enamel','.look({ color: "#23546d", rough: 0.24, metal: 0.4 })','Replace the finish on this part only.', 'finish')
  return options
}

function override(text: string, part: Trace, modifier: string) {
  let alias = 'variantScene'
  while (text.includes(alias)) alias += '_'
  return [
    '', ';import { scene as ' + alias + ' } from "livwerk"', '{',
    '  const pieces = ' + alias + '.select("*").filter(p => ' + alias + '.describe(p, { source: true }).source?.path === ' + JSON.stringify(part.path) + ')',
    '  const target = pieces[0]',
    '  if (pieces.length !== 1 || !target || target.kind !== ' + JSON.stringify(part.kind) + ') throw new Error("Variant target missing or ambiguous")',
    '  target' + modifier, '}', '',
  ].join('\n')
}

export function variants(input: ExploreInput, strength: Strength = 'subtle'): Variant[] {
  const { project, id, report, parts } = input
  const file = project.entry, text = project.files[file]
  if (typeof text !== 'string' || !id || report.objects.filter(o => o.id === id).length !== 1) throw new Error('Missing entry or ambiguous part.')
  const sites = scanSite(file,text)
  let part: Trace | undefined, direct: Site | undefined
  const copies = Object.values(project.files).some(s => /\.(clone|instance)\s*\(/.test(s))
  if (parts) {
    part = targetOf({ parts, sites, report },id)
    const src = part.site
    if (src && project.files[src.file]?.slice(src.start,src.end) !== src.code) throw new Error('Source changed. Trace again.')
    if (!copies && !part.owner && src?.file === file && !parts.some(p => p.id !== id && p.index === part!.index)) {
      direct = sites.find(s => s.single && s.start === src.start && s.code === src.code && !/\.lay\s*\(/.test(s.code))
    }
  } else if (!copies) {
    const named = sites.filter(s => {
      const first = s.call.arguments[0]
      return first?.type === 'Literal' && first.value === id
    })
    if (named.length === 1 && named[0]?.single && named[0].name !== 'group') direct = named[0]
  }
  if (!direct && !part) throw new Error('Provide a runtime trace for generated, nested or ambiguous parts.')
  const offset = direct?.end ?? text.length
  const prefix = text.slice(0,offset).split('\n')
  const line = direct ? prefix.length : prefix.length + 1
  const column = direct ? prefix.at(-1)!.length + 1 : 1
  return recipes(part?.shape ?? direct!.name,strength,part).map(r => {
    const insert = direct ? r.modifier : override(text,part!,r.modifier)
    const warning = !part ? ' Source-only proposal; verify the target with a trace.' : direct ? '' : ' Path override; sibling order matters.'
    return { ...r, note:r.note + warning, patch:{ file, line, column, offset, insert } }
  })
}

export function variantProject(input: ExploreInput, key: string, strength: Strength = 'subtle') {
  const variant = variants(input,strength).find(v => v.key === key)
  if (!variant) throw new Error('Unavailable variant.')
  const { file,offset,insert } = variant.patch
  const p = input.project, before = p.files[file]!
  return { ...p, files:{ ...p.files,[file]:before.slice(0,offset) + insert + before.slice(offset) }, vars:{...p.vars} }
}
