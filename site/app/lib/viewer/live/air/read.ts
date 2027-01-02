import type { Object3D } from 'three'
import type { Triple, View } from '../setting'
import type { Air } from './air'

export interface Sea {
  level: number
  chop: number
  foam: number
  tint: [number, number, number]
  clarity: number
  fish?: number
  mantas?: number
  waves: [number, number, number, number, number][]
}

export interface Weather { sky: Air; sea: Sea | null; inside?: { low: Triple; high: Triple }; rain?: number; thunder?: boolean; hour?: number; day?: number; start?: View }

export function weatherIn(root: Object3D | undefined): Weather | null {
  for (const o of root ? [root, ...root.children] : []) {
    const data = (o.userData.livwerk as { air?: Omit<Air, 'kind'> & Omit<Weather, 'sky'> & { version: number } } | undefined)?.air
    if (data?.version !== 1) continue
    const { sea, rain, thunder, hour, day, start, inside, ...sky } = data
    return { inside, rain, thunder, hour, day, start, sky: { ...sky, kind: 'air' } as Air, sea: sea?.waves ? sea : null }
  }
  return null
}
