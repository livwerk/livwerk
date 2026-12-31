const KEEP = new Set(
  `Object Function Array Number parseFloat parseInt Infinity NaN undefined Boolean String Symbol Date Promise RegExp Error AggregateError EvalError RangeError
ReferenceError SyntaxError TypeError URIError SuppressedError DisposableStack AsyncDisposableStack globalThis JSON Math Intl ArrayBuffer Uint8Array Int8Array
Uint16Array Int16Array Uint32Array Int32Array Float16Array Float32Array Float64Array Uint8ClampedArray BigUint64Array BigInt64Array DataView Map BigInt Set
Iterator WeakMap WeakSet WeakRef Proxy Reflect FinalizationRegistry decodeURI decodeURIComponent encodeURI encodeURIComponent escape unescape isFinite isNaN`.split(/\s+/),
)

const refuse = () => {
  throw new EvalError('Building code from strings (eval, new Function) is not available here')
}

const blocked = (real: object) => new Proxy(real, { apply: refuse, construct: refuse })

const strip = () => {
  const own = globalThis as object
  for (let at: object | null = own; at && at !== Object.prototype; at = Object.getPrototypeOf(at) as object | null) {
    for (const key of Reflect.ownKeys(at)) {
      if (at === own && typeof key === 'string' && KEEP.has(key)) continue
      if (Reflect.deleteProperty(at, key)) continue
      try {
        Object.defineProperty(at, key, { value: undefined })
      } catch {
        continue
      }
    }
  }
}

const noCode = () => {
  const makers = [function () {}, async function () {}, function* () {}, async function* () {}]
  for (const f of makers) {
    const proto = Object.getPrototypeOf(f) as { constructor: object }
    Object.defineProperty(proto, 'constructor', { value: blocked(proto.constructor), writable: false, configurable: false })
  }
  Object.defineProperty(globalThis, 'Function', { value: Function.prototype.constructor, writable: true, configurable: true })
}

const v8Stack = (error: Error, stack: string) => {
  const rows = stack.split('\n').flatMap((line) => {
    const m = /^(.*?)@(.*):(\d+):(\d+)$/.exec(line)
    return m ? [`    at ${m[1] ? `${m[1]} (${m[2]}:${m[3]}:${m[4]})` : `${m[2]}:${m[3]}:${m[4]}`}`] : []
  })
  return [`${error.name}: ${error.message}`, ...rows].join('\n')
}

const sameStacks = (named: (text: string) => string) => {
  if (/\n\s+at /.test(new Error('x').stack ?? '')) return
  const old = Object.getOwnPropertyDescriptor(Error.prototype, 'stack')
  if (!old?.get) return
  const read = old.get
  Object.defineProperty(Error.prototype, 'stack', {
    configurable: true,
    get(this: Error) {
      const text = read.call(this) as unknown
      return typeof text === 'string' ? v8Stack(this, named(text)) : text
    },
    set(this: Error, value: unknown) {
      Object.defineProperty(this, 'stack', { value, writable: true, configurable: true })
    },
  })
}

export function seal(named: (text: string) => string): void {
  strip()
  noCode()
  sameStacks(named)
}
