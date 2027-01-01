import { Vector3 } from 'three'
import { brand } from '../../brand'
import { check, digits, label, pack, tuple, type Result, type SceneData } from './mesh'
import { islands } from './components'
import { fit, type Fit } from './fit'
import { families, pattern, type Control } from './pattern'

const json = (value: unknown) => JSON.stringify(value)
const pretty = (n: number) => Number(n.toPrecision(5))
const cap = (s: string) => s[0]!.toUpperCase() + s.slice(1)

function payload(p: Fit) {
  const { pos, tris, nrm, rgb } = p.mesh
  const raw = {
    pos: pos.map(v => tuple(v.clone().sub(p.center))), tris,
    nrm: nrm?.map(tuple), color: rgb?.map(row => row.map(digits)),
  }
  const chunks = json(raw).match(/.{1,2048}/g)!
  return '  JSON.parse([\n    ' + chunks.map(s => json(s)).join(',\n    ') + '\n  ].join(""))'
}

function build(p: Fit, ids: Record<string, string>, data: string[]) {
  const { kind, sides } = p
  const box = '[' + [ids.width, ids.height, ids.depth].join(', ') + ']'
  switch (kind) {
    case 'box': return 'box(name, { size: ' + box + ', round: 0 })'
    case 'ball': return 'ball(name, { radius: ' + ids.radius + ' })'
    case 'ellipsoid': return 'ball(name, { radius: [' + [ids.radiusX, ids.radiusY, ids.radiusZ].join(', ') + '] })'
    case 'cone': case 'cylinder': case 'frustum': {
      const top = kind === 'frustum' ? ', top: ' + ids.top : ''
      return (kind === 'cone' ? 'cone' : 'cyl') + '(name, { radius: ' + ids.radius + ', height: ' + ids.height + top + ', segs: ' + sides + ', round: 0 })'
    }
    case 'torus': return 'torus(name, { radius: ' + ids.radius + ', tube: ' + ids.tube + ', segs: 48 })'
    case 'lathe': {
      const profile = p.levels!.map((y, i) => '{ radius: ' + ids['radius' + (i + 1)] + ', height: ' + digits(y) + ' * ' + ids.height + ' }')
      return 'lathe(name, { profile: [\n      ' + profile.join(',\n      ') + '\n    ], segs: ' + sides + ' })'
    }
    case 'mesh': {
      const id = data.push(payload(p)) - 1
      const scale = ['width', 'height', 'depth'].map(k => ids[k] ? ids[k] + ' / ' + digits(p.dims[k]!) : '1')
      return 'solid(name, resize(surfaces[' + id + '], [' + scale.join(', ') + ']))'
    }
  }
}

const resize = [
  'function resize(mesh, factors) {',
  '  const pos = mesh.pos.map(p => p.map((x, i) => x * factors[i]))',
  '  const nrm = mesh.nrm?.map(n => {',
  '    const v = n.map((x, i) => x / factors[i])',
  '    return v.map(x => x / Math.hypot(...v))',
  '  })',
  '  return { ...mesh, pos, nrm }',
  '}',
].join('\n')

export function generate(scene: SceneData): Result {
  const size = scene.bounds.getSize(new Vector3())
  check(scene.meshes.length && size.length() > 1e-7, 'No usable triangle surfaces. Check the file or unit.')
  const fits: Fit[] = []
  let triangles = 0, fitted = 0, estimate = 0
  for (const mesh of scene.meshes) for (const island of islands(mesh, scene)) {
    check(fits.length < 256, 'More than 256 parts. Import a smaller assembly.')
    const p = fit(island, scene.input.exact)
    const count = island.tris.length / 3
    const cost = p.kind === 'mesh' ? count : p.kind === 'ball' || p.kind === 'ellipsoid' ? 25600 : p.kind === 'torus' ? 2304 : (p.sides ?? 3) * ((p.levels?.length ?? 2) + 1) * 2
    if (p.kind !== 'mesh' && estimate + cost > 700000) {
      fits.push(fit(island, true))
      scene.warnings.add('Some parts kept as meshes to limit tessellation.')
      estimate += count
    } else {
      fits.push(p)
      estimate += cost
      if (p.kind !== 'mesh') fitted++
    }
    triangles += count
  }
  const parts: Result['parts'] = [], defs: string[] = [], code: string[] = [], data: string[] = []
  for (const group of families(fits, scene.input.link && !scene.input.exact)) {
    const p = group[0]!, { mesh, kind } = p
    const key = kind + (parts.length + 1)
    const title = key + (mesh.name ? ' · ' + mesh.name : '')
    const controls: string[] = []
    const control: Control = (suffix, value, unit = 'm', min = value * 0.25, max = value * 2) => {
      check([value, min, max].every(Number.isFinite) && max > min)
      const id = key + suffix
      const step = suffix === 'Count' ? ', step: 1' : ', step: ' + digits((max - min) / 350)
      const hint = unit ? ', unit: ' + json(unit) : ''
      defs.push('  ' + id + ': { value: ' + digits(value) + ', min: ' + digits(min) + ', max: ' + digits(max) + step + hint + ' }')
      controls.push(id)
      return 'settings.' + id
    }
    const ids: Record<string, string> = {}
    for (const [k, value] of Object.entries(p.dims)) {
      if (value < 1e-9) continue
      if (kind === 'torus') {
        const mid = (p.dims.radius! + p.dims.tube!) / 2
        ids[k] = control(cap(k), value, 'm', k === 'radius' ? mid : value * 0.25, k === 'tube' ? mid : value * 2)
      } else ids[k] = control(cap(k), value)
    }
    const { label: structure, center, expression } = pattern(group, control)
    const color = key + 'Color'
    controls.push(color)
    defs.push('  ' + color + ': { value: ' + json(mesh.mat.color) + ' }')
    const { rough, metal, alpha } = mesh.mat
    const material = '{ color: settings.' + color + ', rough: ' + digits(rough) + ', metal: ' + digits(metal) + (alpha < 1 ? ', alpha: ' + digits(alpha) : '') + (kind === 'mesh' ? ', two_sided: true' : '') + ' }'
    const spin = Math.abs(p.spin) < 0.000001 ? 0 : digits(p.spin)
    const lay = spin || p.up.y !== 1 ? '.lay(' + json(tuple(p.up)) + ', ' + spin + ')' : ''
    const body = build(p, ids, data) + '\n    .look(' + material + ')' + lay + '\n    .center(at, { by: [0, 0, 0] })'
    const lines = ['{', '  const origin = ' + json(tuple(center))]
    if (expression) {
      lines.push('  const offsets = ' + expression, '  offsets.forEach((delta, i) => {', '    const at = origin.map((v, j) => v + delta[j])', '    const name = "' + key + '-" + (i + 1)', '    ' + body.replaceAll('\n', '\n  '), '  })')
    } else lines.push('  const at = origin', '  const name = "' + key + '"', '  ' + body)
    lines.push('}')
    code.push(lines.join('\n'))
    const dimensions = Object.entries(p.dims).map(([k, v]) => k + ' ' + pretty(v)).join(' · ') + ' m'
    parts.push({ title, shape: kind, dimensions, pattern: structure, controls, count: group.length })
  }
  const entry = brand.entry, files: Record<string, string> = {}
  const head = ['import { params, ball, box, cyl, cone, lathe, torus, solid } from "livwerk"']
  if (data.length) {
    files['surfaces.js'] = 'export const surfaces = [\n' + data.join(',\n') + '\n]\n'
    head.push('import { surfaces } from "./surfaces.js"', '', resize)
  }
  files[entry] = head.join('\n') + '\n\nconst settings = params({\n' + defs.join(',\n') + '\n})\n\n' + code.join('\n\n') + '\n'
  check(Object.values(files).reduce((n, s) => n + s.length, 0) < 12 * 1024 * 1024, 'Residual data exceeds 12 MiB. Reduce mesh density first.')
  const name = (label(scene.input.name.replace(/\.[^.]+$/, '')) || 'Model') + ' rebuilt'
  return { project: { name, entry, files, vars: {} }, warnings: [...scene.warnings], source: scene.meshes.map(pack), parts, size: tuple(size), triangles, fitted }
}
