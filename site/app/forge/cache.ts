const { add, compareExchange, load, store } = Atomics
const HEAD = 16
const PART = 16 * 1024 * 1024
const room = (n: number) => (n + 7) & ~7

export class Cache {
  private readonly places = new Map<string, { at: number; size: number }>()
  private read = HEAD

  constructor(readonly buffer: ArrayBufferLike) {}

  static of(most: number) {
    const Room = globalThis.SharedArrayBuffer ?? ArrayBuffer
    const cache = new Cache(new Room(Math.min(PART, most), { maxByteLength: most }))
    store(cache.words, 1, HEAD)
    return cache
  }

  private get words() {
    return new Int32Array(this.buffer)
  }

  private find(name: string) {
    const words = this.words, end = load(words, 1)
    while (this.read < end) {
      const at = this.read, letters = words[at >> 2]!, size = words[(at >> 2) + 1]!, text = at + HEAD
      this.places.set(String.fromCharCode(...new Uint8Array(this.buffer, text, letters)), { at, size })
      this.read = text + room(letters) + room(size)
    }
    return this.places.get(name)
  }

  get(name: string) {
    const found = this.find(name)
    if (!found) return
    const words = this.words
    store(words, (found.at >> 2) + 2, load(words, 2))
    return new Uint8Array(this.buffer, found.at + HEAD + room(words[found.at >> 2]!), found.size)
  }

  put(name: string, data: Uint8Array) {
    const size = HEAD + room(name.length) + room(data.length)
    while (compareExchange(this.words, 0, 0, 1)) continue
    try {
      const at = load(this.words, 1)
      if (at + size > this.buffer.maxByteLength) return false
      if (at + size > this.buffer.byteLength) this.widen(Math.min(this.buffer.maxByteLength, Math.max(at + size, this.buffer.byteLength + PART)))
      const words = this.words
      words.set([name.length, data.length, load(words, 2)], at >> 2)
      new Uint8Array(this.buffer, at + HEAD, name.length).set(Array.from(name, (c) => c.charCodeAt(0)))
      new Uint8Array(this.buffer, at + HEAD + room(name.length), data.length).set(data)
      store(words, 1, at + size)
      return true
    } catch {
      return false
    } finally {
      store(this.words, 0, 0)
    }
  }

  private widen(size: number) {
    if (this.buffer instanceof ArrayBuffer) this.buffer.resize(size)
    else this.buffer.grow(size)
  }

  turn(): Cache {
    store(this.words, 0, 0)
    add(this.words, 2, 1)
    const end = load(this.words, 1), most = this.buffer.maxByteLength
    if (end < most * 0.75) return this
    this.find('')
    const next = Cache.of(most), last = (x: { at: number }) => this.words[(x.at >> 2) + 2]!
    for (const [name, place] of [...this.places].sort((a, b) => last(b[1]) - last(a[1]))) {
      const data = new Uint8Array(this.buffer, place.at + HEAD + room(this.words[place.at >> 2]!), place.size)
      if (load(next.words, 1) + data.length > most / 2) break
      next.put(name, data)
    }
    return next
  }
}
