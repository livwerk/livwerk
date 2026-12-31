import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { tmpdir } from 'node:os'
import { dirname, isAbsolute, join } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { Graph } from './dist/graph.js'

const requireModule = createRequire(import.meta.url)
const urlOf = path => pathToFileURL(path).href.replaceAll("'", '%27')

function meta(target, path, main, own) {
  const dir = dirname(path)
  for (const [key, value] of Object.entries({ path, dir, main, url: urlOf(path), filename: path, dirname: dir })) {
    Object.defineProperty(target, key, { value, enumerable: true, writable: true, configurable: true })
  }
  globalThis.__meta?.(target, own)
}

function failure(error, graph) {
  const { key, vars, at } = error ?? {}
  if (key && vars) {
    const where = at ? [at.file, at.line, at.column].filter(v => v != null).join(':') + ': ' : ''
    const message = {
      raw: vars.text,
      syntax: vars.text || '模块语法错误',
      dynamicImport: '同步宿主不支持动态 import()',
      remoteImport: '不支持远程模块: ' + vars.spec,
      circularImport: '不支持循环导入: ' + (vars.chain || at?.file),
    }[key]
    return new Error(where + (message || key), { cause: error })
  }
  let text = graph.named(String(error?.stack || error))
  for (const [key, url] of graph.urls) text = text.replaceAll(fileURLToPath(url), () => key)
  if (error?.code === 'ERR_REQUIRE_ASYNC_MODULE' || /top.level await/i.test(text)) {
    text = '同步宿主不支持顶层 await: ' + text
  }
  return new Error(text, { cause: error })
}

export function load(bridge, entry) {
  if (!isAbsolute(entry)) throw new Error('入口需要绝对路径: ' + entry)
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
  const emit = code => {
    const path = join(dir, ++next + '.mjs')
    writeFileSync(path, code, { flag: 'wx', mode: 0o600 })
    return urlOf(path)
  }
  const graph = new Graph(kernel, entry, {}, emit)
  try {
    const root = graph.build(entry, source)
    Object.defineProperty(globalThis, '__forge_meta', { value: meta, configurable: true })
    requireModule(fileURLToPath(root))
    return ''
  } catch (error) {
    throw failure(error, graph)
  } finally {
    rmSync(dir, { recursive: true, force: true, maxRetries: 3 })
  }
}
