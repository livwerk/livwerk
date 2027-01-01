import * as T from 'three/webgpu'
import { connect } from '../live/device'
import { Live } from '../live/live'
import { auto } from '../settings/auto'
import { Pilot } from './pilot'
import { Scenery, outdoor } from './scenery'
import type { Source } from './source'
import { type Options, World } from './stream'

export class WorldShow {
  private off: () => void

  private constructor(readonly live: Live, readonly world: World, readonly pilot: Pilot, private scenery: Scenery) {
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

  static async open(host: HTMLElement, source: Source, failed: (cause: unknown) => void, options?: Options) {
    const device = await connect(false)
    const live = new Live(host, device, auto(undefined, 'day', { top: '#ffffff', low: '#ffffff', dark: false }), failed)
    try {
      await live.init()
      const world = await World.open(live, source, options), setting = outdoor(world)
      live.set(setting)
      live.look(setting.lens)
      const scenery = new Scenery(live, world), pilot = new Pilot(live, world), view = setting.views.start!
      pilot.face(view.eye, view.look)
      await world.covered()
      const show = new WorldShow(live, world, pilot, scenery)
      Object.assign(live.canvas, { live, world: show })
      return show
    } catch (e) {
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
    this.scenery.dispose()
    this.world.dispose()
    this.live.dispose()
  }
}
