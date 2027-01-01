#!/usr/bin/env node
import { createRequire } from 'node:module'
import { fileURLToPath } from 'node:url'

const require = createRequire(import.meta.url)
const args = process.argv.slice(2)
const unavailable = new Set(['fit', 'serve', 'import', 'extract'])

async function launch() {
  if (args[0] === 'team' || (args[0] === 'help' && args[1] === 'team')) {
    const { team } = await import('./team.js')
    return team(args[0] === 'team' ? args.slice(1) : ['--help', ...args.slice(2)])
  }
  const { version } = await import('./dist/version.js')
  const platform = process.platform + '-' + process.arch
  const name = '@livwerk/' + platform
  const asking = args.some(a => a === '--help' || a === '-h')
  if (!asking && unavailable.has(args.find(a => !a.startsWith('-')))) {
    throw Error('This command requires the standalone Livwerk CLI.')
  }
  if (args.every(a => ['help', '--help', '-h'].includes(a))) {
    const { home } = await import('./dist/home.js')
    console.log(home + '\nlivwerk team --help          shared task board\n\nnpm ' + version + ': run trusted local code only. The JavaScript host is not a sandbox. Review all dependencies before using --trust.')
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
  if (args[0] === 'run' && !asking && !args.includes('--out')) args.push('--out', 'out')
  return main(addon, args, [process.execPath, fileURLToPath(import.meta.url), require.resolve(name)])
}

try { process.exitCode = await launch() }
catch (e) {
  process.stderr.write('Livwerk: ' + (e.message || e) + '\n')
  process.exitCode = 1
}
