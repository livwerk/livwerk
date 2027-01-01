export class Turns {
  private line: (() => void)[] = []
  private last: Promise<unknown> = Promise.resolve()
  private many = 0
  limit = 4

  get waiting() { return this.line.length + this.many }

  run<X>(work: () => X | Promise<X>): Promise<X> {
    return new Promise((done, fail) => this.line.push(() => {
      try { Promise.resolve(work()).then(done, fail) } catch (e) { fail(e) }
    }))
  }

  alone<X>(work: () => X | Promise<X>): Promise<X> {
    this.many++
    const own = this.last.then(() => this.run(work))
    this.last = own.catch(() => undefined).finally(() => { this.many-- })
    return own
  }

  step() {
    const end = performance.now() + this.limit
    while (this.line.length && performance.now() < end) this.line.shift()!()
  }

  clear() {
    for (const go of this.line.splice(0)) go()
  }
}
