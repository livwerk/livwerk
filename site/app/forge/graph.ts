import { type Import, parse } from 'es-module-lexer'
import { broken, scopeModule, standardImports } from './scope'
import type { Kernel } from './kernel'
import type { Ask, Scans, Spot } from './protocol'

export class Fault extends Error {
  constructor(
    readonly key: string,
    readonly vars: Record<string, string> = {},
    readonly at: Spot | null = null,
  ) {
    super(key)
  }
}

interface Unit { file?: string; globals?: string; key: string; text: string; imports: readonly Import[]; deps: string[]; code: string; url: string }

const url = URL
const Packet = Blob
const HERE = '/model/'
const decode = new TextDecoder()

const spot = (key: string, text: string, at: number): Spot => {
  const before = text.slice(0, at)
  return { file: key, line: before.split('\n').length, column: at - before.lastIndexOf('\n') }
}

export class Graph {
  readonly scope: string
  readonly fresh: Scans = new Map()
  reused = 0
  readonly urls = new Map<string, string>()
  readonly uses = new Map<string, Spot>()
  private readonly units = new Map<string, Unit>()
  private readonly order: Unit[] = []

  constructor(
    private readonly kernel: Kernel,
    private readonly main: string,
    private readonly invalid: Ask['invalid'],
    private readonly emit: (source: string, key: string) => string = (code) => url.createObjectURL(new Packet([code], { type: 'text/javascript' })),
    private readonly scans?: Scans,
  ) { this.scope = emit(scopeModule, '') }

  get keys(): string[] {
    return this.order.map((u) => u.key).filter((k) => k.startsWith(HERE))
  }

  readonly named = (text: string): string => {
    if (!text.includes('blob:') && !text.includes('file:')) return text
    for (const [key, at] of this.urls) text = text.replaceAll(at, () => key)
    return text
  }

  build(key: string, text: string): string {
    this.visit(key, text, [])
    const done = this.kernel.linked()
    if (done.err !== undefined) {
      const words = done.err.split(/[\s、,]+/)
      const first = [...this.uses].find(([spec]) => /^(part|asset):/.test(spec) && words.includes(spec.slice(spec.indexOf(':') + 1)))
      throw new Fault('raw', { text: done.err }, first?.[1] ?? null)
    }
    for (const unit of this.order) this.pack(unit)
    return (this.units.get(key) as Unit).url
  }

  gate(root: string): string {
    const make = (code: string) => url.createObjectURL(new Packet([code], { type: 'text/javascript' }))
    return make(`import "${make('import { begin } from ' + JSON.stringify(this.scope) + '; begin()')}"; import "${root}";`)
  }

  private visit(key: string, text: string, way: string[]): void {
    const file = key.slice(HERE.length)
    const bad = key.startsWith(HERE) && Object.hasOwn(this.invalid, file) && this.invalid[file]
    if (bad) throw new Fault('syntax', { text: bad.text }, { file: key, line: bad.line, column: bad.column })
    const raw = this.scans && key.startsWith(HERE) && this.kernel.disk.read(key)
    const cacheable = raw && decode.decode(raw) === text
    const scan = cacheable ? this.scans?.get(file) : undefined
    let imports: readonly Import[]
    try {
      imports = scan?.imports ?? parse(text, key)[0]
      if (scan) this.reused++
    } catch {
      const { text: why, ...at } = broken(text)
      throw new Fault('syntax', why ? { text: why } : {}, { file: key, ...at })
    }
    const unit: Unit = { key, text, imports, file: cacheable ? file : undefined, globals: scan?.globals, deps: [], code: '', url: '' }
    this.units.set(key, unit)
    const trail = [...way, key]
    for (const use of imports) {
      if (use.type === 'import-meta') continue
      const at = spot(key, text, use.importStart)
      if (use.type === 'dynamic') throw new Fault('dynamicImport', {}, at)
      const spec = use.specifier
      if (/^(https?:)?\/\//.test(spec)) throw new Fault('remoteImport', { spec }, at)
      const got = this.kernel.link(spec, key)
      if (got.err !== undefined) throw new Fault('raw', { text: got.err }, at)
      const next = got.ok
      unit.deps.push(next.key)
      this.uses.set(spec, this.uses.get(spec) ?? at)
      if (trail.includes(next.key)) throw new Fault('circularImport', { chain: [...trail.slice(trail.indexOf(next.key)), next.key].filter((k) => k.startsWith(HERE)).map((k) => k.slice(HERE.length)).join(' → ') }, at)
      if (!this.units.has(next.key)) this.visit(next.key, next.text, trail)
    }
    this.order.push(unit)
  }

  private pack(unit: Unit): void {
    let code = ''
    let from = 0
    let next = 0
    for (const use of unit.imports) {
      if (use.type !== 'static' && use.type !== 'reexport-star') continue
      const dep = this.units.get(unit.deps[next++] as string) as Unit
      code += unit.text.slice(from, use.start) + dep.url
      from = use.end
      if (use.attributesStart < 0) continue
      code += unit.text[from]
      from = use.importEnd
      code += unit.text.slice(use.end + 1, from).replace(/[^\n]/g, '')
    }
    code += unit.text.slice(from)
    if (unit.key === 'livwerk:bindings') code = 'export { bindings as default } from ' + JSON.stringify(this.scope)
    else {
      const globals = unit.globals ?? standardImports(code)
      if (unit.file && unit.globals === undefined) this.fresh.set(unit.file, { imports: unit.imports, globals })
      if (globals) code += globals + JSON.stringify(this.scope) + ';'
      if (unit.imports.some(i => i.type === 'import-meta')) code = this.meta(unit.key, code)
    }
    unit.code = `${code}\n//# sourceURL=${unit.key.replace(/\s/g, encodeURIComponent)}`
    unit.url = this.emit(unit.code, unit.key)
    this.urls.set(unit.key, unit.url)
  }

  private meta(key: string, code: string): string {
    const out = parse(code)[1].find((e) => e.type === 'direct' && e.name === 'default')
    let tail = ''
    let value = 'undefined'
    if (out?.type === 'direct') {
      if (out.localName) value = out.localName
      else {
        value = '__forge_default'
        code = `${code.slice(0, out.exportStart)}const __forge_default =${code.slice(out.end)}`
        tail = '\n;export { __forge_default as default };'
      }
    }
    const own = `{ get part() { return typeof part === "undefined" ? undefined : part; }, get default() { return ${value}; } }`
    let hook = 'livwerkMeta'
    while (code.includes(hook)) hook += '_'
    return `import { meta as ${hook} } from ${JSON.stringify(this.scope)}; ${hook}(import.meta, ${JSON.stringify(key)}, ${key === this.main}, ${own}); ${code}${tail}`
  }
}
