import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { outdated } from './samples'
import { brotliCompressSync, constants, gzipSync } from 'node:zlib'

const root = process.argv[2] ?? join(import.meta.dir, '../.output/public')
const wanted = /\.(html|js|mjs|css|json|svg|wasm|txt|xml|ts|map|glb)$/

let before = 0
let after = 0

function walk(dir: string) {
  for (const name of readdirSync(dir)) {
    const path = join(dir, name)
    if (statSync(path).isDirectory()) walk(path)
    else if (wanted.test(name)) squeeze(path)
  }
}

function squeeze(path: string) {
  const data = readFileSync(path)
  if (data.length < 1024 || existsSync(path + '.br')) return
  const quality = data.length > 8_000_000 ? 10 : 11
  const br = brotliCompressSync(data, { params: { [constants.BROTLI_PARAM_QUALITY]: quality, [constants.BROTLI_PARAM_SIZE_HINT]: data.length, [constants.BROTLI_PARAM_LGWIN]: 24 } })
  if (br.length > data.length * 0.95) return
  writeFileSync(path + '.br', br)
  writeFileSync(path + '.gz', gzipSync(data, { level: 9 }))
  before += data.length
  after += br.length
}

const old = outdated()
if (old.length) throw new Error(`No current model for ${old.join(', ')}. Set LIVWERK_CLI and run bun run generate again.`)
walk(root)
console.log(`${(before / 1e6).toFixed(1)} MB -> ${(after / 1e6).toFixed(1)} MB`)
