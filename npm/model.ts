import { init } from 'es-module-lexer'
import { Graph, Fault } from '../site/app/forge/graph'
import { Kernel } from '../site/app/forge/kernel'
import { Realm } from '../site/app/forge/realm'
import { translator } from '../site/app/forge/translate'
import messages from '../site/app/forge/messages/en.json'
import * as kit from './kit.js'

export type Project = { entry?: string; vars?: Record<string, string | number | boolean>; draft?: boolean; check?: boolean; timeout?: number } & (
  { source: string; files?: never } | { files: Record<string, string>; source?: never }
)
export interface Result {
  glb: Uint8Array
  report: Record<string, unknown> & { tris?: number; size?: number[] }
  logs: { level: string; text: string }[]
}

const translate = translator()
const encode = new TextEncoder()
const decode = new TextDecoder()
const ROOT = '/model/'
const OUT = '/out'

function describe(error: unknown) {
  if (error instanceof Fault) {
    const template = messages[error.key as keyof typeof messages] ?? error.key
    return (error.at ? error.at.file + ':' + (error.at.line ?? 1) + ': ' : '') +
      (template.replace(/\{(\w+)\}/g, (_, k) => error.vars[k] ?? '') || 'Invalid JavaScript syntax')
  }
  return error instanceof Error ? error.message : String(error)
}

export async function generate(input: Project, bytes: Uint8Array, emit?: (s: string) => string): Promise<Result> {
  const { files, entry, vars, check, draft } = input
  if (!files || !entry) throw Error('Missing project')
  const [module] = await Promise.all([WebAssembly.compile(bytes), init()])
  const logs: Result['logs'] = []
  const realm = new Realm(kit, (level, text) => logs.push({ level, text }))
  const kernel = new Kernel(module, {
    scripts: realm.run,
    fault: describe,
    print: (fd, text) => logs.push({ level: fd === 1 ? 'log' : 'warn', text }),
  }, null)
  realm.kernel = kernel
  realm.install()
  Object.assign(realm.vars, vars)
  const main = ROOT + entry
  const ready = kernel.boot({ entry: main, out: OUT, draft, vars: {} })
  if (ready.err !== undefined) throw Error(ready.err)
  realm.settle()
  for (const [name, src] of Object.entries(files)) kernel.disk.write(ROOT + name, encode.encode(src))
  const first = kernel.start({ entry: main, vars, check, sketch: false })
  if (first.err !== undefined) throw Error(first.err)
  const graph = new Graph(kernel, main, {}, emit)
  Object.defineProperty(globalThis, '__forge_meta', { value(meta: object, path: string, main: boolean, own: unknown) {
    Object.assign(meta, { main, path, dir: path.slice(0, path.lastIndexOf('/')) })
    Reflect.get(globalThis, '__meta')(meta, own)
  } })
  try {
    const root = graph.build(first.ok.key, first.ok.text)
    await import(root)
    const status = kernel.finish(null)
    const raw = kernel.disk.read(OUT + '/report.json')
    if (!raw) throw Error(kernel.panic || 'No model report was produced')
    const report = JSON.parse(decode.decode(raw))
    if (status || report.ok === false || report.error?.msg) throw Error(report.error?.msg || 'Model generation failed')
    const glb = kernel.disk.read(OUT + '/model.glb')
    if (!glb?.length) throw Error('No geometry was produced')
    return { glb: glb.slice(), report, logs }
  } catch (e) {
    const text = graph.named(kernel.panic || describe(e)).replaceAll(ROOT, '')
    throw Error(translate(text))
  }
}
