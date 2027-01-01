#!/usr/bin/env node
import { createRequire } from 'node:module'
import { init } from './dist/graph.js'
import { main } from './host.js'
import { version } from './dist/version.js'

const require = createRequire(import.meta.url)
const args = process.argv.slice(2)
const unavailable = new Set(['fit', 'serve', 'mcp', 'stop', 'import', 'extract', '--live', '--resident'])

async function launch() {
  const platform = process.platform + '-' + process.arch
  const name = '@livwerk/' + platform
  if (unavailable.has(args.find(a => !a.startsWith('-'))) || args.includes('--live') || args.includes('--resident')) {
    throw Error('This command requires the standalone Livwerk CLI.')
  }
  if (!args.length || ['--help', '-h'].includes(args[0])) {
    console.log('Livwerk ' + version + ' · Node-API\nUsage: livwerk run <file-or-project> --out <dir>\n       livwerk search | add | registry | help [topic] | version | types | inspect | pack | lock\nRun trusted local code only. The JavaScript host is not a sandbox. Review all dependencies before using --trust.')
    return 0
  }
  if (['-v', '-V'].includes(args[0])) args[0] = 'version'
  if (!process.versions.bun && !process.features?.require_module) throw Error('Use Node.js 22.13+ with synchronous ESM support, or Bun.')
  let addon
  try {
    const manifest = require(name + '/package.json')
    if (manifest.version !== version) throw Error('Expected ' + version + ', got ' + manifest.version)
    addon = require(name)
  } catch (e) {
    throw Error('Cannot load ' + name + '@' + version + '. Install matching optional dependencies or use the standalone CLI. ' + e.message)
  }
  await init()
  if (args[0] === 'run' && !args.includes('--out')) args.push('--out', 'out')
  return main(addon, args)
}

try { process.exitCode = await launch() }
catch (e) {
  process.stderr.write('Livwerk: ' + (e.message || e) + '\n')
  process.exitCode = 1
}
