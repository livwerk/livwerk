import { Euler, Matrix4, Quaternion, Vector3 } from 'three'
import type { ArrayExpression, Node } from 'acorn'
import type { Project } from '~/lib/project'
import { property, type Site } from './source'
import type { Frame, Point, Study, Trace, Triple } from './trace'

export type Action =
  | { kind: 'move' | 'rotate' | 'scale'; value: Triple }
  | { kind: 'point'; point: Point }
  | { kind: 'field'; key: string; value: number | number[] }
  | { kind: 'color'; value: string }
  | { kind: 'shape'; shape: 'ball' | 'box' | 'cone' | 'cyl' }
  | { kind: 'twist' | 'bend' | 'taper' | 'round'; value: number }

export type Patch = { file: string; line: number; column: number; before: string; after: string; next: string; note: string }
export const clean = (n: number) => +n.toFixed(7)
export const xyz = (v: Vector3) => v.toArray().map(clean) as Triple
export const vec = (a: number[]) => new Vector3().fromArray(a)
const format = (v: unknown) => JSON.stringify(v, (_, x) => typeof x === 'number' ? clean(x) : x).replace(/,/g, ', ')

export function frame(f?: Frame) {
  if (!f) return new Matrix4()
  return new Matrix4().makeBasis(vec(f.m[0]!), vec(f.m[1]!), vec(f.m[2]!))
    .scale(new Vector3(f.flip ? -f.s : f.s, f.s, f.s)).setPosition(vec(f.t))
}

export const origin = (p: Trace) => vec(p.mid).applyMatrix4(frame(p.world))
export const turn = (a: Triple) => new Matrix4().makeRotationFromEuler(new Euler(a[0] * Math.PI / 180, a[1] * Math.PI / 180, a[2] * Math.PI / 180, 'ZXY'))
export const controlFrame = (p: Trace) => frame(p.world).scale(vec(p.stretch))
export const control = (p: Trace, q: Point) => vec(q.xy.length === 3 ? q.xy : [...q.xy, 0]).applyMatrix4(controlFrame(p))

export function visual(p: Trace, action: Action) {
  const change = new Matrix4()
  if (action.kind === 'move') return change.makeTranslation(...action.value)
  const pivot = origin(p)
  const at = new Matrix4().makeTranslation(pivot.x, pivot.y, pivot.z)
  if (action.kind === 'scale') {
    const axes = frame(p.world).setPosition(0, 0, 0)
    change.copy(axes).scale(vec(action.value)).multiply(axes.invert())
  }
  if (action.kind === 'rotate') change.copy(turn(action.value))
  return change.premultiply(at).multiply(at.clone().invert())
}

function pose(p: Trace, value: Triple) {
  const inv = frame(p.space).invert()
  const local = inv.clone().multiply(turn(value)).multiply(frame(p.world))
  const e = new Euler().setFromQuaternion(new Quaternion().setFromRotationMatrix(new Matrix4().extractRotation(local.scale(new Vector3(local.determinant() < 0 ? -1 : 1, 1, 1)))), 'ZXY')
  const deg = (a: number) => clean(a * 180 / Math.PI)
  const center = origin(p).applyMatrix4(inv).sub(vec(p.shift))
  return '.center(' + format(xyz(center)) + ', { spin: ' + deg(e.y) + ', lean: { front: ' + deg(e.x) + ', right: ' + deg(e.z) + ' } })'
}

function method(p: Trace, action: Action) {
  switch (action.kind) {
    case 'move': {
      const inv = frame(p.space).invert().setPosition(0, 0, 0)
      const [x, y, z] = xyz(vec(action.value).applyMatrix4(inv))
      return '.shift({ left: ' + x + ', up: ' + y + ', front: ' + z + ' })'
    }
    case 'rotate': return pose(p, action.value)
    case 'scale': return '.grow(' + format(new Set(action.value).size === 1 ? action.value[0] : action.value) + ')'
    case 'shape': throw new Error('Shape changes require a standalone named primitive in the entry file.')
    case 'color': return '.look({ color: ' + format(action.value) + ' })'
    case 'field': return '.set({ ' + action.key + ': ' + format(action.value) + ' })'
    case 'point': {
      if (p.count !== p.points.length || !p.curve || !p.count) throw new Error('Mixed anchors require a single inline point array.')
      const coords = p.points.map(q => {
        const a = q.index === action.point.index ? action.point.xy : q.xy
        if (p.curve === 'profile') return { radius: a[0], height: a[1], round: q.round }
        return q.round === undefined ? a : { at: a, round: q.round }
      })
      return '.set({ ' + p.curve + ': ' + format(coords) + ' })'
    }
    default: return '.' + action.kind + '(' + clean(action.value) + ')'
  }
}

export function direct(study: Study, p: Trace, project: Project) {
  if (!p.site?.single || /\.lay\s*\(/.test(p.site.code) || p.owner || p.site.file !== project.entry || study.parts.some(q => q !== p && q.index === p.index)) return
  if (Object.values(project.files).some(src => /\.(clone|instance)\s*\(/.test(src))) return
  return p.site
}

function replacePoint(site: Site, p: Trace, point: Point) {
  const arg = site.call.arguments.find(a => a.type === 'ObjectExpression' || a.type === 'ArrayExpression')
  const rows = arg?.type === 'ArrayExpression' ? arg : property(arg, p.curve!)
  if (rows?.type !== 'ArrayExpression' || site.code.includes('.set(')) return
  const item = (rows as ArrayExpression).elements[point.index]
  if (!item || (rows as ArrayExpression).elements.length !== p.count || (rows as ArrayExpression).elements.some(x => x?.type === 'SpreadElement')) return
  const pair = item.type === 'ObjectExpression' ? property(item, 'at') : item
  const coords = pair?.type === 'ArrayExpression' ? (pair as ArrayExpression).elements : [property(item, 'radius'), property(item, 'height')]
  if (coords.length !== point.xy.length || coords.some(x => !x || x.type === 'SpreadElement')) return
  const original = p.points.find(q => q.index === point.index)!
  let text = site.code
  for (let i = coords.length - 1; i >= 0; i--) {
    const q = coords[i] as Node
    const v = point.xy[i]!, was = original.xy[i]!
    if (clean(v) === clean(was)) continue
    const old = site.code.slice(q.start - site.start, q.end - site.start)
    const value = /^-?[.\d]+$/.test(old) ? String(clean(v)) : '(' + old + ') + ' + clean(v - was)
    text = text.slice(0, q.start - site.start) + value + text.slice(q.end - site.start)
  }
  return text
}

function literal(site: Site, p: Trace, action: Action) {
  const obj = site.call.arguments.find(a => a.type === 'ObjectExpression')
  if (!obj || /\.(set|round)\s*\(/.test(site.code)) return
  const replace = (q: Node, value: unknown) => site.code.slice(0, q.start-site.start) + format(value) + site.code.slice(q.end-site.start)
  if (action.kind === 'color' && !/\.(look|adjust)\s*\(/.test(site.code)) {
    const paint = property(property(obj, 'mat'), 'color')
    if (paint) return replace(paint, action.value)
  }
  if (action.kind !== 'field' && action.kind !== 'round') return
  const key = action.kind === 'field' ? action.key : 'round'
  const v = action.value, prev = p.fields[key]
  const q = property(obj, key)
  if (!q) return
  if (Array.isArray(prev) && Array.isArray(v) && q.type === 'ArrayExpression') {
    const changed = v.flatMap((x,i) => x !== prev[i] ? [i] : [])
    const i = changed[0]
    if (i !== undefined && changed.length === 1 && q.elements.length === v.length && q.elements.every(x => x && x.type !== 'SpreadElement')) return replace(q.elements[i]!,v[i])
  }
  return replace(q, v)
}

function reshape(file: string, src: string, site: Site, p: Trace, shape: string): Patch {
  const [name, opts] = site.call.arguments
  if (!['box','ball','cyl','cone','rod'].includes(p.shape) || name?.type !== 'Literal' || typeof name.value !== 'string' || opts?.type !== 'ObjectExpression' || site.call.arguments.length !== 2 || /\.(set|grow|mirror|lay)\s*\(/.test(site.code)) throw new Error('Convert a standalone named box, ball, rod, cone or cylinder with inline options before scaling.')
  if (p.shape === shape) throw new Error('Already this shape.')
  const [w,h,d] = p.extent
  const diameter = Math.min(w,d)
  const props = [shape === 'box' ? 'size: ' + format(p.extent) : shape === 'ball' ? 'radius: ' + clean(Math.min(h,diameter)/2) : 'radius: ' + clean(diameter/2) + ', height: ' + clean(h)]
  for (const item of opts.properties) {
    if (item.type !== 'Property' || item.computed || item.key.type !== 'Identifier') throw new Error('Use plain shape fields without spreads for conversion.')
    if (['size','radius','height','top','round','segs','crease'].includes(item.key.name)) continue
    props.push(src.slice(item.start,item.end))
  }
  let alias = 'editShape'
  while (src.includes(alias)) alias += '_'
  const extra = ';import { ' + shape + ' as ' + alias + ' } from "livwerk"'
  const after = alias + '(' + src.slice(name.start,name.end) + ', { ' + props.join(', ') + ' })' + src.slice(site.call.end,site.end)
  return { file, line:site.line, column:site.column, before:site.code, after:after + '\n' + extra,
    note:'Uses current local bounds. Replaces dimension expressions, top radius, rounding and tessellation. Adds the import at the end.',
    next:src.slice(0,site.start) + after + src.slice(site.end) + '\n' + extra + '\n' }
}

function override(text: string, path: string, chain: string) {
  let scene = 'editScene'
  while (text.includes(scene)) scene += '_'
  const id = JSON.stringify(path)
  return [
    ';import { scene as ' + scene + ' } from "livwerk"',
    '{',
    '  const matches = ' + scene + '.select("*").filter(p => ' + scene + '.describe(p, { source: true }).source?.path === ' + id + ')',
    '  if (matches.length !== 1 || !matches[0]) throw new Error("Edited piece missing or ambiguous")',
    '  matches[0]' + chain,
    '}',
  ].join('\n')
}

export function patch(project: Project, study: Study, p: Trace, action: Action): Patch {
  const site = direct(study, p, project)
  const file = project.entry
  const src = project.files[file]!
  const note = action.kind === 'rotate' ? 'Pins the current center and orientation in parent space; replaces placement constraints.'
    : action.kind === 'color' ? 'Replaces the local finish, not its shared material.'
    : action.kind === 'point' ? 'Coordinate edit; a .set override freezes this point list.' : ''
  if (site && action.kind === 'shape') return reshape(file, src, site, p, action.shape)
  if (site) {
    const before = site.code
    const changed = action.kind === 'point' ? replacePoint(site, p, action.point) : literal(site, p, action)
    const after = changed ?? before + method(p, action)
    return { file, line: site.line, column: site.column, before, after, note, next: src.slice(0, site.start) + after + src.slice(site.end) }
  }
  const after = override(src, p.path, method(p, action))
  const warning = 'Exact-path override. Numbered siblings depend on creation order.'
  return { file, line: src.split('\n').length + 1, column: 1, before: '', after, note: warning + ' ' + note, next: src + '\n' + after + '\n' }
}
