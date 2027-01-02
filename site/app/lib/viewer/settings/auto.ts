import * as T from 'three'
import { clear, moonlit } from '../live/air/air'
import type { Setting, Triple, View } from '../live/setting'

export type Mood = 'studio' | 'day' | 'night'

const UNIT = new T.Box3(new T.Vector3(-0.5, 0, -0.5), new T.Vector3(0.5, 1, 0.5))

function low(box: T.Box3) {
  const mid = box.getCenter(new T.Vector3()), size = box.getSize(new T.Vector3()), far = Math.max(size.length() * 1.15, 1)
  const eye: Triple = [mid.x + far * 0.62, box.min.y + Math.max(1.1, size.y * 0.42), mid.z + far * 0.86]
  return { eye, look: [mid.x, box.min.y + size.y * 0.5, mid.z] as Triple, lens: 34 }
}

export function auto(given: T.Box3 | undefined, mood: Mood, paper: { top: string; low: string; dark: boolean }): Setting {
  const box = given && !given.isEmpty() ? given : UNIT
  const size = box.getSize(new T.Vector3()), span = Math.max(size.length(), 1e-3)
  const mid = box.getCenter(new T.Vector3())
  const from = (x: number, y: number, z: number): Triple => [mid.x + x * span, mid.y + y * span, mid.z + z * span]
  const base: Triple = [mid.x, box.min.y - span * 0.0004, mid.z]
  const reach = span * 0.75
  const sun = { target: mid.toArray() as Triple, reach, depth: span * 5, follow: false, levels: 1, bias: span * 0.0006, normalBias: 1.6 }
  const common = {
    lamps: [],
    bounce: { from: [1, 1, 1] as Triple, color: 0xffffff, power: 0 },
    turf: null,
    rooms: null,
    mist: { density: 0, reach: span * 8, power: 1 },
    mirror: { reach: span * 0.6, thickness: span * 0.01, power: 1 },
    optics: { aperture: 0, shutter: 0 },
    occlusion: { radius: span * 0.09, thickness: span * 0.07, amount: 0.9 },
    surfaces: {},
    adapt: null,
    views: (mood === 'studio' ? {} : { home: low(box) }) as Record<string, View>,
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
    sky: moonlit,
    environment: 1.6,
    sun: { ...sun, at: from(1.2, 1.9, 1), color: 0xa9c1ff, power: 1.3, follow: true, levels: 2, reach: Math.max(reach, 3), depth: 60 },
    fill: { sky: 0x42598c, ground: 0x1a2236, power: 0.12 },
    haze: { color: 0xffffff, density: 0 },
    floor: { color: 0xd5dcea, rough: 0.85, size: 24000, at: base },
    glow: { power: 0.6, radius: 0.6, from: 0.9 },
    tone: 'filmic',
    exposure: 2.2,
  }
  return {
    ...common,
    name: mood,
    sky: clear,
    environment: 1,
    sun: { ...sun, at: from(-1.1, 1.3, 1.25), color: 0xffe9c8, power: 4.2, follow: true, levels: 3, reach: Math.max(reach, 8), depth: 200 },
    rooms: span < 60 ? { low: box.min.clone().subScalar(0.8).setY(box.min.y - 0.3).toArray() as Triple, high: box.max.clone().addScalar(0.8).toArray() as Triple } : null,
    adapt: { low: 0.8, high: 7, key: 0.17 },
    turf: { color: 0x6f8a3a, dry: 0xa39a55, height: 0.13, density: 0.95 },
    fill: { sky: 0xffffff, ground: 0xffffff, power: 0 },
    haze: { color: 0xffffff, density: 0 },
    floor: { color: 0x4d5a2c, rough: 0.95, size: 24000, at: base },
    glow: { power: 0.14, radius: 0.35, from: 1.4 },
    tone: 'filmic',
    exposure: 1,
  }
}
