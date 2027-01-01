import builtin from '../../../../../apps/forge/src/kit/styles.json'

export type Tint = string | [number, number, number]
export type Values = Record<string, unknown>

export interface ShaderSpec {
  stage: 'surface' | 'post' | 'compute'
  code: string
  fallback: 'skip' | Values
  inputs?: string[]
  params?: Record<string, { value: number | Tint }>
  set?: Values
  size?: [number, number]
  steps?: number
}

export interface StyleSpec {
  name: string
  light?: { lamps?: { from?: Record<string, number>; color?: Tint }[] } & Values
  shade?: Values
  shadow?: Values
  line?: Values
  back?: Values
  post?: Values[]
  shaders?: Record<string, ShaderSpec>
}

type Pack = Omit<StyleSpec, 'name'> & { title?: string; params?: Record<string, { to: string | string[] }>; presets?: Record<string, Values> }

const packs = builtin as unknown as Record<string, Pack>
export const styleNames = Object.keys(packs)

function put(spec: Values, path: string, value: unknown) {
  const keys = path.split('.')
  let at: Values | undefined = spec
  if (keys[0] === 'post') at = (spec.post as Values[] | undefined)?.find(p => (p.id ?? p.pass ?? p.shader) === keys[1])
  else for (const k of keys.slice(0, -1)) at = (at![k] ??= {}) as Values
  if (at) at[keys.at(-1)!] = value
}

export function builtinStyle(name: string, preset?: string): StyleSpec | null {
  const pack = packs[name]
  if (!pack) return null
  const { params, presets, ...rest } = structuredClone(pack)
  const spec = { ...rest, name } as StyleSpec
  for (const [k, v] of Object.entries(presets?.[preset ?? ''] ?? {})) {
    for (const path of params?.[k] ? [params[k].to].flat() : [k]) put(spec as unknown as Values, path, v)
  }
  return spec
}

export function styleIn(data: ArrayBuffer): StyleSpec | null {
  const view = new DataView(data)
  if (data.byteLength < 20 || view.getUint32(0, true) !== 0x46546c67) return null
  const json = new TextDecoder().decode(new Uint8Array(data, 20, view.getUint32(12, true)))
  const at = json.indexOf('"extras"')
  if (at < 0 || !json.includes('"style"')) return null
  const spec = JSON.parse(json).asset?.extras?.livwerk?.view?.style
  return spec && typeof spec.name === 'string' ? spec : null
}

export const num = (v: unknown, or: number) => typeof v === 'number' && Number.isFinite(v) ? v : or

export function tint(v: unknown, or: string): [number, number, number] {
  if (Array.isArray(v) && v.length === 3) return v as [number, number, number]
  const s = typeof v === 'string' && /^#[0-9a-f]{6}$/i.test(v) ? v : or
  return [1, 3, 5].map(i => { const x = parseInt(s.slice(i, i + 2), 16) / 255; return x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4 }) as [number, number, number]
}

export function direction(from: Record<string, number> = { left: 45, up: 45 }): [number, number, number] {
  const turn = ((from.left ?? 0) - (from.right ?? 0)) * Math.PI / 180, up = ((from.up ?? 0) - (from.down ?? 0)) * Math.PI / 180
  return [Math.sin(turn) * Math.cos(up), Math.sin(up), Math.cos(turn) * Math.cos(up)]
}
