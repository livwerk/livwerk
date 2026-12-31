import type { ForgeParam, ForgeVar } from '~/forge/types'

export type Control = 'range' | 'switch' | 'choice' | 'color' | 'number' | 'text'

export function controlOf(p: ForgeParam): Control {
  if (p.of?.length) return 'choice'
  if (typeof p.value === 'boolean') return 'switch'
  if (p.type === 'color') return 'color'
  if (typeof p.value === 'number') return p.min !== undefined && p.max !== undefined ? 'range' : 'number'
  return /^#([\da-f]{3}|[\da-f]{6})$/i.test(String(p.value)) ? 'color' : 'text'
}

export function stepOf(p: ForgeParam) {
  if (p.step) return p.step
  const span = (p.max ?? 1) - (p.min ?? 0)
  if (!(span > 0)) return 0.001
  return 10 ** Math.floor(Math.log10(span / 80))
}

export const initial = (p: ForgeParam): ForgeVar => (p.default as ForgeVar | undefined) ?? p.value

export function longHex(v: unknown) {
  const s = String(v)
  return /^#[\da-f]{3}$/i.test(s) ? '#' + [...s.slice(1)].map((c) => c + c).join('') : s
}
