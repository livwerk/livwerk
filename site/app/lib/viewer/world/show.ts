import * as T from 'three/webgpu'
import { connect } from '../live/device'
import { Live } from '../live/live'
import { auto } from '../settings/auto'
import { Draft } from './draft'
import type { Sketch } from './format'
import { Pilot } from '../live/pilot'
import { Rooms } from './rooms'
import { type Place, outdoor } from './scenery'
import type { Source } from './source'
import { type Options, World } from './stream'

export interface Early { live: Live; pilot: Pilot }

export class WorldShow {
  private off: () => void

  private constructor(readonly live: Live, readonly world: World, readonly pilot: Pilot, private rooms: Rooms) {
    let from = { x: 0, y: 0 }
    const down = (e: PointerEvent) => { from = { x: e.clientX, y: e.clientY } }
    const click = (e: MouseEvent) => {
      if (Math.hypot(e.clientX - from.x, e.clientY - from.y) < 5) this.touch(e.clientX, e.clientY)
    }
    live.canvas.addEventListener('pointerdown', down)
    live.canvas.addEventListener('click', click)
    this.off = () => {
      live.canvas.removeEventListener('pointerdown', down)
      live.canvas.removeEventListener('click', click)
    }
  }

  remember(key: string) {
    const { state } = this.world, name = 'livwerk-world:' + key, wake = state.changed
    try {
      const old = localStorage.getItem(name)
      if (old) state.load(JSON.parse(old))
    } catch { localStorage.removeItem(name) }
    let due: ReturnType<typeof setTimeout> | undefined
    state.changed = () => {
      wake?.()
      clearTimeout(due)
      due = setTimeout(() => { try { localStorage.setItem(name, JSON.stringify(state.save())) } catch { return } }, 400)
    }
  }

  static async open(host: HTMLElement, source: Source, failed: (cause: unknown) => void, { sketch: given, begun, ...options }: Options & { sketch?: Promise<Sketch | undefined>; begun?: (view: Early) => void } = {}) {
    const device = await connect(false)
    const live = new Live(host, device, auto(undefined, 'day', { top: '#ffffff', low: '#ffffff', dark: false }), failed)
    try {
      await live.init()
      Object.assign(live.canvas, { live })
      const pilot = new Pilot(live), settle = (place: Place) => {
        const setting = outdoor(place), view = setting.views.start!
        live.set(setting)
        live.look(setting.lens)
        pilot.face(view.eye, view.look)
      }
      settle({ size: 4096, high: 100 })
      begun?.({ live, pilot })
      const index = source.index().then(f => f.world.sketch), sketch = await Promise.race([index, given?.then(s => s ?? index) ?? index]), draft = sketch && new Draft(sketch)
      if (draft) {
        pilot.land = draft
        settle({ ...sketch, high: sketch.high.reduce((a, b) => Math.max(a, b), 10) / 10 })
        await live.blocks.add('world/draft', draft.mesh, { compile: true, batch: false })
      }
      const world = await World.open(live, source, options)
      if (live.disposed) {
        world.dispose()
        throw new DOMException('Closed', 'AbortError')
      }
      pilot.land = world
      if (!draft) {
        const { world: info } = world.index.file
        settle({ ...info, high: Math.max(...world.index.roots.map(r => r.info.box[4]), 1) })
      }
      const rooms = new Rooms(live, world)
      await world.covered()
      if (draft) {
        live.blocks.remove('world/draft')
        draft.dispose()
      }
      const show = new WorldShow(live, world, pilot, rooms)
      Object.assign(live.canvas, { live, world: show })
      return show
    } catch (e) {
      source.dispose?.()
      live.dispose()
      throw e
    }
  }

  touch(x: number, y: number) {
    const { canvas, camera } = this.live, box = canvas.getBoundingClientRect(), ray = new T.Raycaster()
    ray.setFromCamera(new T.Vector2(2 * (x - box.left) / box.width - 1, 1 - 2 * (y - box.top) / box.height), camera)
    const hit = this.world.copies.pick(ray.ray)
    return hit && { ...hit, did: this.world.copies.press(hit) }
  }

  dispose() {
    this.off()
    this.pilot.dispose()
    this.rooms.dispose()
    this.world.dispose()
    this.live.dispose()
  }
}
