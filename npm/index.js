import { execFile } from 'node:child_process'
import { mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
export { version } from './dist/version.js'

const cli = fileURLToPath(new URL('./cli.js', import.meta.url))
function execute(args, cwd, timeout) {
  return new Promise((resolve, reject) => {
    execFile(process.execPath, [cli, ...args], { cwd, timeout, killSignal: 'SIGKILL', maxBuffer: 16 * 1024 * 1024, windowsHide: true }, (error, stdout, stderr) => {
      if (error) return reject(Error(error.killed ? 'Livwerk stopped before completion' : stderr.trim() || stdout.trim() || error.message, { cause: error }))
      const lines = (text, level) => text.split(/\r?\n/).filter(Boolean).map(text => ({ level, text }))
      resolve([...lines(stdout, 'log'), ...lines(stderr, 'warn')])
    })
  })
}

async function materialize(dir, opts) {
  const entry = opts.entry ?? 'main.livwerk.js'
  const files = opts.files ?? { [entry]: opts.source }
  if (typeof entry !== 'string' || !Object.hasOwn(files, entry) || !files[entry]?.trim()) throw Error('Invalid or missing entry')
  for (const [name, source] of Object.entries(files)) {
    if (/[\\:\x00-\x1f]/.test(name) || name.split('/').some(p => !p || p === '.' || p === '..' || p === 'node_modules')) {
      throw Error('Invalid project path: ' + name)
    }
    if (typeof source !== 'string') throw Error('Expected source text for ' + name)
    const target = join(dir, name)
    await mkdir(dirname(target), { recursive: true })
    await writeFile(target, source, { flag: 'wx', mode: 0o600 })
  }
  return join(dir, entry)
}

export async function run(input) {
  const opts = typeof input === 'string' ? { source: input } : input
  if (!opts || ['source', 'files', 'file'].filter(k => opts[k] !== undefined).length !== 1) {
    throw Error('Pass exactly one of source, files or file')
  }
  const { timeout = 120000, vars = {} } = opts
  if (!Number.isInteger(timeout) || timeout < 1 || timeout > 2147483647) throw Error('Invalid timeout in milliseconds')
  const cwd = resolve(opts.cwd ?? process.cwd())
  const dir = await mkdtemp(join(opts.cwd !== undefined && !opts.file ? cwd : tmpdir(), 'livwerk-run-'))
  try {
    const model = join(dir, 'model')
    const out = join(dir, 'out')
    const entry = opts.file === undefined ? await materialize(model, opts) : resolve(cwd, opts.file)
    const args = ['run', entry, '--no-sheet', '--out', out, '--render', 'none']
    if (opts.trust === true) args.push('--trust')
    if (opts.draft) args.push('--draft')
    if (opts.check === false) args.push('--no-check')
    for (const [key, value] of Object.entries(vars)) {
      if (!key || key.includes('=')) throw Error('Invalid variable: ' + key)
      args.push('--var', key + '=' + String(value))
    }
    const logs = await execute(args, opts.file === undefined ? model : cwd, timeout)
    const report = JSON.parse(await readFile(join(out, 'report.json'), 'utf8'))
    if (report.ok === false) throw Error(report.error?.msg || 'Model failed')
    const glb = await readFile(join(out, 'model.glb'))
    return { glb, report, logs }
  } finally {
    await rm(dir, { force: true, recursive: true, maxRetries: 3 })
  }
}
