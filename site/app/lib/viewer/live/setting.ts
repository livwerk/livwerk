import type { Air } from './air/air'
import type { Sea } from './air/read'

export type Triple = [number, number, number]

export interface Gradient { kind: 'gradient'; low: number; high: number; ground: number }
export interface Studio { kind: 'studio'; top: string; low: string; dark: boolean }
export type Sky = Gradient | Studio | Air

export interface Sun {
  at: Triple
  target: Triple
  color: number
  power: number
  reach: number
  depth: number
  follow: boolean
  levels: number
  bias: number
  normalBias: number
}

export interface Lamp { at: Triple; color: number; power: number; reach: number }
export interface View { eye: Triple; look: Triple; lens: number; aperture?: number }

export interface Surface {
  opacity?: number
  roughness?: number
  metalness?: number
  envMapIntensity?: number
}

export interface Setting {
  name: string
  sky: Sky
  environment: number
  sun: Sun
  fill: { sky: number; ground: number; power: number }
  bounce: { from: Triple; color: number; power: number }
  lamps: Lamp[]
  haze: { color: number; density: number }
  floor: { color: number; rough: number; size: number; at: Triple } | null
  turf: { color: number; dry: number; height: number; density: number } | null
  sea?: Sea | null
  rain?: number
  thunder?: boolean
  hour?: number
  day?: number
  rooms: { low: Triple; high: Triple } | null
  occlusion: { radius: number; thickness: number; amount: number }
  glow: { power: number; radius: number; from: number }
  mist: { density: number; reach: number; power: number }
  mirror: { reach: number; thickness: number; power: number }
  optics: { aperture: number; shutter: number }
  tone: 'filmic' | 'neutral' | 'agx'
  exposure: number
  adapt: { low: number; high: number; key: number } | null
  surfaces: Record<string, Surface>
  views: Record<string, View>
  lens: number
  camera: { near: number; far: number; closest: number; farthest: number }
}

export type Patch<X> = X extends Triple | string | number | boolean | null ? X : X extends unknown[] ? X : { [K in keyof X]?: Patch<X[K]> }

const plain = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object' && !Array.isArray(v)

function pour(into: Record<string, unknown>, from: Record<string, unknown>) {
  for (const [k, v] of Object.entries(from)) {
    if (v === undefined) continue
    const old = into[k]
    into[k] = plain(v) ? pour(plain(old) && old.kind === (v.kind ?? old.kind) ? { ...old } : {}, v) : v
  }
  return into
}

export function merge(base: Setting, ...patches: (Patch<Setting> | undefined)[]): Setting {
  let out = { ...base } as Record<string, unknown>
  for (const p of patches) if (p) out = pour({ ...out }, p as Record<string, unknown>)
  return out as unknown as Setting
}
