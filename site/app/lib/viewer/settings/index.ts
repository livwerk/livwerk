import { Box3, Vector3 } from 'three'
import { type Setting, merge } from '../live/setting'
import type { Weather } from '../live/air/read'
import { type Mood, auto, low } from './auto'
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

export function describe(id: string, choice: Choice, box: Box3 | undefined, host: HTMLElement, dark: boolean, cinema = false, weather: Weather | null = null): Setting {
  const shot = (s: Setting) => cinema ? merge(s, { optics: { aperture: 0.55, shutter: 0.5 } }) : s
  if (choice === 'auto' && own[id]) return shot(own[id])
  const css = getComputedStyle(host), ink = (name: string) => css.getPropertyValue(name).trim() || '#888888'
  const large = !!box && !box.isEmpty() && Math.max(box.max.x - box.min.x, box.max.z - box.min.z) > 6
  const mood = choice !== 'auto' ? choice : id === 'snownight' ? 'night' : large ? 'day' : 'studio'
  if (weather && choice === 'auto') {
    const base = auto(box, weather.sky.stars > 0.5 ? 'night' : 'day', { top: '', low: '', dark }), wide = !!box && Math.max(box.max.x - box.min.x, box.max.z - box.min.z) > 80
    const { inside } = weather
    if (inside) base.views.home = low(new Box3(new Vector3(...inside.low), new Vector3(...inside.high)))
    const near = base.views.home
    const sunk = weather.sea && box && box.max.y < weather.sea.level + 1
    if (weather.start) base.views.home = weather.start
    else if (sunk) {
      const mid = box.getCenter(box.min.clone()), y = box.min.y + (weather.sea!.level - box.min.y) * 0.27, back = Math.min(13, (box.max.z - box.min.z) / 3)
      base.views.home = { eye: [mid.x + 2, y, mid.z + back], look: [mid.x - 1, y, mid.z], lens: 24 }
    } else if (weather.sea && near) near.eye = near.eye.map((v, i) => i === 1 ? weather.sea!.level + Math.max(2.2, v) : near.look[i]! + (v - near.look[i]!) * 2.2) as typeof near.eye
    const camera = { ...base.camera, far: Math.max(base.camera.far, 60000), farthest: Math.max(base.camera.farthest, 400) }
    return shot({ ...base, camera, rooms: inside ?? base.rooms, sky: weather.sky, sea: weather.sea, rain: weather.rain, thunder: weather.thunder, hour: weather.hour, day: weather.day, ...(weather.sea || wide ? { floor: null, turf: null } : {}) })
  }
  const setting = auto(box, mood, { top: ink('--stage-top'), low: ink('--stage-low'), dark }, id === 'snownight')
  return shot(own[id] ? { ...setting, views: own[id].views, camera: own[id].camera, surfaces: own[id].surfaces, floor: null, turf: null } : setting)
}
