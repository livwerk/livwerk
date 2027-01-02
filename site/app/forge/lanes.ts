import { sharedMemory } from './fetch'
import { mostWarm } from './limits'
import type { Pool } from './pool'
import { Frame } from './transfer'

interface Shared { memory: WebAssembly.Memory; tls: number; pool: Pool }
export interface Lane { shared?: Shared; memory: ArrayBuffer | null; frame: Frame }

export const fresh = (): Lane => ({ memory: null, frame: new Frame() })
const size = (lane: Lane) => lane.shared?.memory.buffer.byteLength ?? lane.memory?.byteLength ?? 0

export class Lanes {
  private all = new Map<string, Lane>()
  private latest: Lane | undefined

  at(key: string): Lane {
    let lane = this.all.get(key)
    if (!lane) this.all.set(key, lane = fresh())
    return lane
  }

  set(key: string, lane: Lane) {
    this.all.set(key, lane)
  }

  donor(lane: Lane): Lane | undefined {
    const all = [...this.all.values()]
    if (size(lane) || !all.includes(lane)) return
    return this.latest && size(this.latest) ? this.latest : all.find(size)
  }

  fit(keep: Lane) {
    this.latest = keep
    let used = size(keep)
    for (const lane of this.all.values()) {
      if (lane === keep) continue
      if (size(lane) + used > mostWarm) this.cool(lane)
      else used += size(lane)
    }
  }

  clear() {
    for (const lane of this.all.values()) this.cool(lane)
    this.all.clear()
    this.latest = undefined
  }

  private cool(lane: Lane) {
    lane.shared?.pool.close()
    lane.shared = undefined
    lane.memory = null
  }
}

export const roomFor = (seed?: WebAssembly.Memory) => sharedMemory(seed && seed.buffer.byteLength / 65536)
