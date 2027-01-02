import { GREAT, MIDDLE, layout } from '../../../examples/orrery/gears.js'

export interface Plan { at: Record<string, [number, number]>; turned: Record<string, number> }

export const HOME = MIDDLE.teeth
export const GREAT_TEETH = GREAT.teeth

export function plan(teeth: number) {
  MIDDLE.teeth = teeth
  return layout(9) as unknown as Plan
}

export const apart = (teeth: number) => (GREAT.teeth * GREAT.module + teeth * MIDDLE.module) / 2
