export type Tick = (dt: number, time: number) => boolean | void

export class Ticks {
  private list: { run: Tick; order: number }[] = []

  constructor(private wake: () => void) {}

  add(run: Tick, order = 0) {
    const item = { run, order }
    this.list.push(item)
    this.list.sort((a, b) => a.order - b.order)
    this.wake()
    return () => { this.list = this.list.filter(x => x !== item) }
  }

  run(dt: number, time: number) {
    let moving = false
    for (const t of this.list) moving = t.run(dt, time) !== false || moving
    return moving
  }

  clear() {
    this.list = []
  }
}
