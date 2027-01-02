interface Task { go: () => Promise<unknown>; rank: number }

export class Turns {
  private line: (() => void)[] = []
  private slow: Task[] = []
  private busy = 0
  limit = 4
  width = 3

  get waiting() { return this.line.length + this.slow.length + this.busy }

  run<X>(work: () => X | Promise<X>): Promise<X> {
    return new Promise((done, fail) => this.line.push(() => {
      try { Promise.resolve(work()).then(done, fail) } catch (e) { fail(e) }
    }))
  }

  compile(work: () => unknown, rank = 0): Promise<void> {
    return new Promise((done, fail) => this.slow.push({ rank, go: async () => { try { done(void await work()) } catch (e) { fail(e) } } }))
  }

  step(dt: number) {
    const end = performance.now() + this.limit
    while (this.line.length && performance.now() < end) this.line.shift()!()
    const most = dt > 0.03 ? 1 : this.width
    if (!this.slow.length || this.busy >= most) return
    this.slow.sort((a, b) => a.rank - b.rank)
    for (const task of this.slow.splice(0, most - this.busy)) {
      this.busy++
      void task.go().finally(() => { this.busy-- })
    }
  }

  clear() {
    for (const go of this.line.splice(0)) go()
    for (const t of this.slow.splice(0)) void t.go()
  }
}
