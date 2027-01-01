import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { tmpdir } from 'node:os'
import { basename, dirname, isAbsolute, join } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { Graph } from './dist/graph.js'

const requireModule = createRequire(import.meta.url)
const urlOf = path => pathToFileURL(path).href.replaceAll("'", '%27')

function meta(target, path, main) {
  const dir = dirname(path)
  for (const [key, value] of Object.entries({ path, dir, main, url: urlOf(path), filename: path, dirname: dir })) {
    Object.defineProperty(target, key, { value, enumerable: true, writable: true, configurable: true })
  }
}

function failure(error, graph) {
  const { key, vars, at } = error ?? {}
  if (key && vars) {
    const where = at ? [at.file, at.line, at.column].filter(v => v != null).join(':') + ': ' : ''
    const message = {
      raw: vars.text,
      syntax: vars.text || 'Module syntax error',
      dynamicImport: 'Dynamic import() is unsupported by the synchronous host',
      remoteImport: 'Unsupported remote module: ' + vars.spec,
      circularImport: 'Circular import not supported: ' + (vars.chain || at?.file),
    }[key]
    return new Error(where + (message || key), { cause: error })
  }
  let text = graph.named(String(error?.stack || error))
  for (const [key, url] of graph.urls) text = text.replaceAll(fileURLToPath(url), () => key)
  if (error?.code === 'ERR_REQUIRE_ASYNC_MODULE' || /top.level await/i.test(text)) {
    text = 'Top-level await is unsupported by the synchronous host: ' + text
  }
  return new Error(text, { cause: error })
}

export function load(bridge, entry, runtime, readResult) {
  if (!isAbsolute(entry)) throw new Error('Entry requires an absolute path: ' + entry)
  const kernel = {
    link(spec, from) {
      try {
        return { ok: JSON.parse(bridge('link', JSON.stringify([spec, from]))) }
      } catch (error) {
        return { err: String(error?.message ?? error) }
      }
    },
    linked() {
      try { return { ok: bridge('linked', '') } }
      catch (error) { return { err: String(error?.message ?? error) } }
    },
  }
  const source = bridge('source', entry)
  const dir = mkdtempSync(join(tmpdir(), 'livwerk-'))
  let next = 0
  const emit = (code, key) => {
    let path = join(dir, ++next + '.mjs')
    if (process.versions.bun && isAbsolute(key) && /\.m?[jt]s$/.test(key)) {
      path = join(dir, String(next), basename(dirname(key)), basename(key))
      mkdirSync(dirname(path), { recursive: true })
    }
    writeFileSync(path, code, { flag: 'wx', mode: 0o600 })
    return urlOf(path)
  }
  const graph = new Graph(kernel, entry, {}, emit)
  try {
    const root = graph.build(entry, source)
    const scope = requireModule(fileURLToPath(graph.scope))
    scope.connect(runtime.bindings, runtime.builtins, (target, path, main, own) => {
      meta(target, path, main)
      runtime.meta(target, own)
    })
    const namespace = requireModule(fileURLToPath(root))
    return readResult ? String(namespace.default) : ''
  } catch (error) {
    throw failure(error, graph)
  } finally {
    rmSync(dir, { recursive: true, force: true, maxRetries: 3 })
  }
}
