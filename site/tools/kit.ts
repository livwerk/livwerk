import { readFileSync, writeFileSync } from 'node:fs'
import { Kernel } from '../app/forge/kernel'

const [, , from, kit, declarations] = process.argv as string[]
const write = writeFileSync
const module = new WebAssembly.Module(readFileSync(from as string))
const codes: string[] = []
const realm = globalThis as unknown as { __native: unknown }
const evaluate = eval
let kernel: Kernel | null = null

const expression = (code: string): boolean => {
  try {
    evaluate(`(() => (${code}\n))`)
    return true
  } catch {
    return false
  }
}

const none = () => undefined
realm.__native = { call: (name: string, args: string) => (kernel as Kernel).call(name, args ?? ''), now: () => 0, log: none, mathNames: () => '' }

kernel = new Kernel(
  module,
  {
    scripts: (code) => {
      codes.push(code)
      return evaluate(code)
    },
    fault: (error) => (error instanceof Error ? String(error.stack) : String(error)),
    print: (_, line) => process.stderr.write(`${line}\n`),
  },
  null,
)
const text = kernel.types()
const got = kernel.boot({ entry: '/model/main.livwerk.js', out: '/out', draft: true, vars: {} })
if (got.err !== undefined) throw new Error(got.err)

const wrap = (code: string) => (expression(code) ? `() => { return (${code}\n); }` : `() => {\n${code}\n}`)
const extra = ['__kit.end()', '__kit.lined()'].map((code) => `${JSON.stringify(code)}: () => ${code}`)
write(kit as string, `export const scripts = [\n${codes.map((code) => `[${code.length}, ${wrap(code)}]`).join(',\n')}\n];\nexport const extra = { ${extra.join(', ')} };\n//# sourceURL=engine:kit.js\n`)
if (declarations) write(declarations, text)
process.stderr.write(`${codes.length} scripts, ${JSON.stringify(got.ok)}\n`)
