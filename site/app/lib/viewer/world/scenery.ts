import { clear } from '../live/air/air'
import type { Setting, Triple } from '../live/setting'

export interface Place { size: number; high: number; sea?: number; start?: { eye?: Triple; look?: Triple } }

const WAVES = [[34, 20, 0.1], [21, 48, 0.07], [13, -8, 0.05], [8.5, 33, 0.032], [5.6, 75, 0.022], [3.7, 5, 0.014], [2.4, 55, 0.009]] as const

export function outdoor({ start, size, high, sea }: Place): Setting {
  const flip = (p: readonly number[] | undefined, other: Triple): Triple => (p ? [-p[0]!, p[1]!, p[2]!] : other)
  const eye = flip(start?.eye, [0, high * 1.5 + 40, size * 0.6]), look = flip(start?.look, [0, high * 0.3, 0])
  return {
    name: 'world',
    sky: { ...clear, sun: { azimuth: -42, up: 36, power: 5.2, tint: [1, 0.98, 0.95] }, haze: 1.5, clouds: { ...clear.clouds, cover: 0.3 }, fog: { density: 0, base: 0, height: 30, patch: 0.5 } },
    environment: 1,
    sun: { at: [-500, 620, 600], target: [0, 0, 0], color: 0xffedd2, power: 4.3, reach: 28, depth: 700, follow: true, levels: 3, bias: 0.06, normalBias: 1.6 },
    fill: { sky: 0xffffff, ground: 0xffffff, power: 0 },
    bounce: { from: [1, 1, 1], color: 0xffffff, power: 0 },
    lamps: [],
    haze: { color: 0xffffff, density: 0 },
    floor: null,
    turf: null,
    sea: sea === undefined ? null : { level: sea, chop: 0.6, foam: 0.25, tint: [0.012, 0.05, 0.065], clarity: 6, waves: WAVES.map(([long, way, tall], i) => { const k = 2 * Math.PI / long, a = (way + 65) * Math.PI / 180; return [Math.sin(a) * k, Math.cos(a) * k, tall, Math.sqrt(9.81 * k), i * 2.4] }) },
    rooms: null,
    mist: { density: 0, reach: 200, power: 1 },
    mirror: { reach: 40, thickness: 0.4, power: 1 },
    optics: { aperture: 0, shutter: 0 },
    occlusion: { radius: 1.6, thickness: 1, amount: 0.8 },
    glow: { power: 0.14, radius: 0.35, from: 1.4 },
    tone: 'filmic',
    exposure: 1,
    adapt: null,
    surfaces: {},
    views: { start: { eye, look, lens: 24 } },
    lens: 24,
    camera: { near: 0.12, far: Math.max(60000, size * 8), closest: 0.5, farthest: size * 2 },
  }
}
