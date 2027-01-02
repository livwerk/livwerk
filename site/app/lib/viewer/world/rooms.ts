import * as T from 'three/webgpu'
import type { Live } from '../live/live'
import type { World } from './stream'

export class Rooms {
  private now = ''
  private wait = 0
  private tier = ''
  private off: () => void

  constructor(private live: Live, private world: World) {
    if (Object.values(world.index.file.kinds).some(k => k.inside)) this.warm()
    this.off = live.every(dt => this.step(dt), 50)
  }

  private warm() {
    const { position } = this.live.camera
    this.live.enclose(new T.Box3().setFromCenterAndSize(position, new T.Vector3(10, 6, 10)))
    this.live.enclose(null)
  }

  private step(dt: number) {
    this.wait -= dt
    if (this.wait > 0) return false
    this.wait = 0.2
    if (this.tier !== this.live.tier) this.now = ''
    this.tier = this.live.tier
    const at = this.world.copies.room(this.live.camera.position, this.now)
    if ((at?.id ?? '') === this.now) return false
    this.now = at?.id ?? ''
    this.live.enclose(at?.box ?? null)
    return true
  }

  dispose() {
    this.off()
  }
}
