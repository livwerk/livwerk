import type { Box3 } from 'three'
import { type Setting, merge } from '../live/setting'
import { type Mood, auto } from './auto'
import { villa } from './villa'

export type Choice = 'auto' | Mood

export interface Card {
  title: string
  poster?: string
  note?: string
}

export const choices: Choice[] = ['auto', 'studio', 'day', 'night']

export const cards: Record<string, Card> = {
  villa: { title: 'Xianchi Villa', poster: '/showcase/villa/living-small.webp', note: 'Full detail · 144 MB download on first visit' },
}

const own: Record<string, Setting> = { villa }

export function describe(id: string, choice: Choice, box: Box3 | undefined, host: HTMLElement, dark: boolean, cinema = false): Setting {
  const shot = (s: Setting) => cinema ? merge(s, { optics: { aperture: 0.55, shutter: 0.5 } }) : s
  if (choice === 'auto' && own[id]) return shot(own[id])
  const css = getComputedStyle(host), ink = (name: string) => css.getPropertyValue(name).trim() || '#888888'
  const large = !!box && !box.isEmpty() && Math.max(box.max.x - box.min.x, box.max.z - box.min.z) > 6
  const mood = choice !== 'auto' ? choice : id === 'snownight' ? 'night' : large ? 'day' : 'studio'
  const setting = auto(box, mood, { top: ink('--stage-top'), low: ink('--stage-low'), dark })
  return shot(own[id] ? { ...setting, views: own[id].views, camera: own[id].camera, surfaces: own[id].surfaces, floor: null, turf: null } : setting)
}
