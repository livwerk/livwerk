import process from 'node:process'
import { load } from './modules.js'

const tick = performance.now.bind(performance)
const { parse, stringify } = JSON

function native(bridge) {
  const start = tick()
  return {
    call: (name, args) => bridge('call', stringify([String(name), args === undefined ? '' : String(args)])),
    now: () => tick() - start,
    log: text => void bridge('log', String(text)),
    heap() {
      const { heapUsed, heapTotal, external } = process.memoryUsage()
      return stringify({ used: heapUsed, total: heapTotal, external, malloced: 0 })
    },
  }
}

export function main(addon, argv, files) {
  let runtime
  let bridge
  let generation = 0
  const cwd = process.cwd()
  const exitCode = process.exitCode
  function dispatch(kind, payload) {
    try {
      if (kind === 'model') {
        const current = ++generation
        bridge = (op, arg) => {
          if (generation !== current) throw new Error('Livwerk script environment has ended')
          return addon.bridge(op, arg)
        }
        const create = Function('return ' + payload + '\n//# sourceURL=engine:kit.js')()
        runtime = create(native(bridge))
        return ''
      }
      if (!runtime) throw new Error('Model runtime not initialized')
      if (kind === 'action') {
        const at = payload.indexOf('\n')
        return runtime.dispatch(payload.slice(0, at), payload.slice(at + 1))
      }
      if (kind === 'import' || kind === 'importResult') return load(bridge, payload, runtime, kind === 'importResult')
      throw new Error('Unknown Livwerk host operation: ' + kind)
    } catch (error) {
      throw error instanceof Error ? error : new Error(String(error))
    }
  }
  try {
    return addon.main(stringify([argv, files]), dispatch)
  } finally {
    generation++
    process.exitCode = exitCode
    if (process.cwd() !== cwd) process.chdir(cwd)
  }
}
