import type { ForgeParam } from '~/forge/types'
import { type Bit, paintLines } from '~/lib/source/paint'

export interface Row {
  bits: Bit[]
  id?: string
  state?: 'broken' | 'still' | 'lit' | 'added'
  note?: string
  dial?: { at: number; value: number; param: ForgeParam }
}

export const rowsOf = (text: string): Row[] => paintLines(text).map(bits => ({ bits }))

export function pick(source: string, ...wanted: RegExp[]) {
  const lines = source.split('\n')
  return wanted.map(re => lines.find(l => re.test(l)) ?? '').filter(Boolean).join('\n')
}

export function dialed(row: Row, before: RegExp, value: number, param: ForgeParam): Row {
  let text = ''
  const at = row.bits.findIndex((b) => { const hit = b.look === 'constant' && before.test(text); text += b.text; return hit })
  return at < 0 ? row : { ...row, dial: { at, value, param } }
}
