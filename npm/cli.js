#!/usr/bin/env node
import { createRequire } from 'node:module'

const require = createRequire(import.meta.url)
const args = process.argv.slice(2)
const unavailable = new Set(['fit', 'serve', 'stop', 'import', 'extract', '--live', '--resident'])

async function launch() {
  if (args[0] === 'team' || (args[0] === 'help' && args[1] === 'team')) {
    const { team } = await import('./team.js')
    return team(args[0] === 'team' ? args.slice(1) : ['--help', ...args.slice(2)])
  }
  const { version } = await import('./dist/version.js')
  const platform = process.platform + '-' + process.arch
  const name = '@livwerk/' + platform
  if (unavailable.has(args.find(a => !a.startsWith('-'))) || args.includes('--live') || args.includes('--resident')) {
    throw Error('This command requires the standalone Livwerk CLI.')
  }
  if (!args.length || ['--help', '-h'].includes(args[0])) {
    console.log('Livwerk ' + version + ' · Node-API\nUsage: livwerk run <file-or-project> --out <dir>\n       livwerk setup [--dry-run]   connect Claude Code, Codex or Cursor\n       livwerk mcp | team --help\n       livwerk search | add | registry | help [topic] | version | types | inspect | pack | lock\nRun trusted local code only. The JavaScript host is not a sandbox. Review all dependencies before using --trust.')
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
  const { init } = await import('./dist/graph.js')
  const { main } = await import('./host.js')
  await init()
  if (args[0] === 'run' && !args.includes('--out')) args.push('--out', 'out')
  if (args[0] === 'setup' && process.versions.bun) args.push('--bun')
  return main(addon, args)
}

try { process.exitCode = await launch() }
catch (e) {
  process.stderr.write('Livwerk: ' + (e.message || e) + '\n')
  process.exitCode = 1
}
