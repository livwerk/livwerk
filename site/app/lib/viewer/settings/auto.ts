import * as T from 'three'
import type { Setting, Triple } from '../live/setting'

export type Mood = 'studio' | 'day' | 'night'

const UNIT = new T.Box3(new T.Vector3(-0.5, 0, -0.5), new T.Vector3(0.5, 1, 0.5))

export function auto(given: T.Box3 | undefined, mood: Mood, paper: { top: string; low: string; dark: boolean }): Setting {
  const box = given && !given.isEmpty() ? given : UNIT
  const size = box.getSize(new T.Vector3()), span = Math.max(size.length(), 1e-3)
  const mid = box.getCenter(new T.Vector3())
  const from = (x: number, y: number, z: number): Triple => [mid.x + x * span, mid.y + y * span, mid.z + z * span]
  const base: Triple = [mid.x, box.min.y - span * 0.0004, mid.z]
  const reach = span * 0.75, texel = reach * 2 / 4096
  const sun = { target: mid.toArray() as Triple, reach, depth: span * 5, soft: 3, bias: -0.0002, normalBias: texel * 2.5 }
  const common = {
    lamps: [],
    bounce: { from: [1, 1, 1] as Triple, color: 0xffffff, power: 0 },
    occlusion: { radius: span * 0.09, thickness: span * 0.07, amount: 0.9 },
    surfaces: {},
    views: {},
    lens: 48,
    camera: { near: span / 2000, far: span * 80, closest: span * 0.02, farthest: span * 12 },
  }
  if (mood === 'studio') return {
    ...common,
    name: mood,
    sky: { kind: 'studio', ...paper },
    environment: paper.dark ? 0.6 : 0.58,
    sun: { ...sun, at: from(-1.1, 1.9, 1.05), color: 0xfff8ee, power: 2.9 },
    fill: { sky: 0xffffff, ground: 0xffffff, power: 0 },
    haze: { color: 0xffffff, density: 0 },
    floor: { color: paper.dark ? 0x3c3f42 : 0xbcbab5, rough: 0.5, size: span * 3.2, at: base },
    glow: { power: 0.1, radius: 0.4, from: 1.2 },
    tone: 'neutral',
    exposure: 1,
  }
  if (mood === 'night') return {
    ...common,
    name: mood,
    sky: { kind: 'gradient', low: 0x1b2946, high: 0x050a18, ground: 0x0d1322 },
    environment: 0.9,
    sun: { ...sun, at: from(1.2, 1.9, 1), color: 0xa9c1ff, power: 1.3 },
    fill: { sky: 0x42598c, ground: 0x1a2236, power: 1 },
    haze: { color: 0x131d35, density: 0.02 / span },
    floor: { color: 0xc9d3e6, rough: 0.8, size: span * 6, at: base },
    glow: { power: 0.5, radius: 0.6, from: 1 },
    tone: 'filmic',
    exposure: 1.3,
  }
  return {
    ...common,
    name: mood,
    sky: { kind: 'gradient', low: 0xe5eeff, high: 0x4286de, ground: 0x8e8a78 },
    environment: 0.55,
    sun: { ...sun, at: from(-1.1, 1.3, 1.25), color: 0xffe9c8, power: 4.2 },
    fill: { sky: 0xdfeaff, ground: 0xcdbda2, power: 0.75 },
    haze: { color: 0xc6dcf5, density: 0.006 / span },
    floor: { color: 0xa9a796, rough: 0.95, size: span * 9, at: base },
    glow: { power: 0.14, radius: 0.35, from: 1.4 },
    tone: 'filmic',
    exposure: 1,
  }
}
