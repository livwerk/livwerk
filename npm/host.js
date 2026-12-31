import process from 'node:process'
import { load } from './modules.js'

const realm = globalThis
const evaluate = eval
const tick = performance.now.bind(performance)
const { parse, stringify } = JSON

function native(bridge) {
  const start = tick()
  const api = {
    call: (name, args) => bridge('call', stringify([String(name), args === undefined ? '' : String(args)])),
    now: () => tick() - start,
    log: text => void bridge('log', String(text)),
    heap() {
      const { heapUsed, heapTotal, external } = process.memoryUsage()
      return stringify({ used: heapUsed, total: heapTotal, external, malloced: 0 })
    },
    info: () => bridge('info', ''),
    mathNames: () => bridge('mathNames', ''),
    readFile: path => Uint8Array.from(parse(bridge('read', String(path)))),
    blobPut: () => undefined,
    blobTake: () => undefined,
  }
  for (const name of ['systemAdd', 'systemGate', 'commandAdd', 'stateAdd', 'viewAdd', 'systemsClear',
    'stepRev', 'stepLocal', 'stepBulk', 'stepCall', 'stepMath']) {
    api[name] = () => { throw new Error('Livwerk 同步脚本宿主不支持 ' + name) }
  }
  return api
}

function install(name, value) {
  Object.defineProperty(realm, name, { value, configurable: true, writable: true })
}

function snapshot() {
  const saved = Object.getOwnPropertyDescriptors(realm)
  const exitCode = process.exitCode
  const cwd = process.cwd()
  const env = { ...process.env }
  const limit = Error.stackTraceLimit
  return () => {
    for (const key of Reflect.ownKeys(realm)) {
      if (!Object.hasOwn(saved, key)) Reflect.deleteProperty(realm, key)
    }
    for (const key of Reflect.ownKeys(saved)) Reflect.defineProperty(realm, key, saved[key])
    Error.stackTraceLimit = limit
    process.exitCode = exitCode
    for (const key of Object.keys(process.env)) if (!Object.hasOwn(env, key)) delete process.env[key]
    for (const [key, value] of Object.entries(env)) if (process.env[key] !== value) process.env[key] = value
    if (process.cwd() !== cwd) process.chdir(cwd)
  }
}

export function main(addon, argv) {
  const restore = snapshot()
  let bridge
  let generation = 0
  function reset() {
    if (generation) restore()
    const current = ++generation
    bridge = (kind, payload) => {
      if (generation !== current) throw new Error('Livwerk 脚本环境已结束')
      return addon.bridge(kind, payload)
    }
    install('Math', Object.create(Object.getPrototypeOf(Math), Object.getOwnPropertyDescriptors(Math)))
    for (const name of ['__kit', '__meta']) install(name, undefined)
    for (const name of ['performance', 'console']) install(name, realm[name])
    install('__native', native(bridge))
  }
  function dispatch(kind, payload) {
    try {
      if (kind === 'reset') {
        reset()
        return ''
      }
      if (!bridge) reset()
      if (kind === 'eval') return String(evaluate(payload))
      if (kind === 'import') return load(bridge, payload)
      throw new Error('未知 Livwerk 宿主操作: ' + kind)
    } catch (error) {
      throw error instanceof Error ? error : new Error(String(error))
    }
  }
  try {
    return addon.main(stringify(argv), dispatch)
  } finally {
    generation++
    restore()
  }
}
