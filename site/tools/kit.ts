import { readFileSync, writeFileSync } from 'node:fs'
import { Kernel } from '../app/forge/kernel'

const [, , from, kit, declarations] = process.argv as string[]
const write = writeFileSync
const module = new WebAssembly.Module(readFileSync(from as string))
let source = ''
let kernel: Kernel
const native = {
  call: (name: string, args: string) => kernel.call(name, args ?? ''), now: () => 0,
  log: () => undefined, heap: () => '{}',
}
let runtime: { dispatch: (op: string, data: string) => string } | undefined
kernel = new Kernel(module, {
  scripts(code) {
    if (!runtime) {
      source = code
      runtime = Function('return ' + code)()(native)
      return ''
    }
    const at = code.indexOf('\n')
    return runtime.dispatch(code.slice(0, at), code.slice(at + 1))
  },
  fault: error => error instanceof Error ? String(error.stack) : String(error),
  print: (_, line) => process.stderr.write(line + '\n'),
}, null)
const text = kernel.types()
const got = kernel.boot({ entry: '/model/main.livwerk.js', out: '/out', draft: true, vars: {} })
if (got.err !== undefined) throw new Error(got.err)
if (!source || !runtime) throw new Error('No kit factory generated')
write(kit as string, 'export const size = ' + source.length + ';\nexport const create = ' + source + ';\n')
if (declarations) write(declarations, text)
