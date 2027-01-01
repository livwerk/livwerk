import { pathToFileURL } from 'node:url'
import { setTimeout as sleep } from 'node:timers/promises'
import { once } from 'node:events'
import { decode, fail, limit, store } from './team-store.js'
import { request } from './team-board.js'

const help = `Livwerk team · local agents in one model directory (no execution or network)
Usage: livwerk team [--root DIR] COMMAND [options] [--json]
       node npm/team.js COMMAND [options]

  status  [--since REV]
  watch   [--since REV] [--once] [--interval MS] [--timeout MS]
  read    --file PATH [--lines FIRST:LAST]
  claim   --agent NAME --file PATH [--part NAME --lines FIRST:LAST] [--base SHA256] [--ttl SEC]
  renew   --agent NAME --lease ID [--ttl SEC]
  release --agent NAME --lease ID
  commit  --agent NAME --lease ID --base SHA256 (--stdin | --text TEXT | --delete-lines)

Root defaults to cwd. Use existing relative UTF-8 files up to 8 MB, exact spelling,
no hidden, generated or linked paths. Extensions: js mjs ts json toml csv txt svg obj.
Read returns the file hash (base). Supply it to claim to pin the lines you saw.
Whole-file leases exclude all peers. Parts are file-local names and inclusive
1-based line ranges; both name and lines must be disjoint. Each claim returns
text, base and a private lease ID. Renew before expiry (default 600 s, 1..86400).

Edit the returned text privately. Commit only the replacement for that scope,
not a patch or the entire file for a part. Use --stdin for multiline UTF-8.
Parts keep the line boundary; --delete-lines removes a part. Successful commit
releases the lease. Parallel team edits shift ranges automatically; keep the
original claim base. On CONFLICT, read, release stale leases, reconcile and
claim again with the new base. No forced writes. Use status after interruption.

JSON by default. Errors: {ok:false,error:{code,message,details?}}, exit 1.
Watch emits JSON lines for team revisions, initially a snapshot unless --since
is current. Last 64 events retained; gap means refresh from snapshot. Polling
250 ms by default. --once stops after one emission. Timeout exits with TIMEOUT.`

const options = {
  status: ['since'],
  watch: ['since', 'once', 'interval', 'timeout'],
  read: ['file', 'lines'],
  claim: ['file', 'agent', 'part', 'lines', 'base', 'ttl'],
  renew: ['agent', 'lease', 'ttl'],
  release: ['agent', 'lease'],
  commit: ['agent', 'lease', 'base', 'stdin', 'text', 'delete-lines'],
}

function number(o, key, fallback, min, max) {
  if (o[key] === undefined) return fallback
  const n = Number(o[key])
  if (!/^\d+$/.test(o[key]) || !Number.isSafeInteger(n) || n < min || n > max) {
    fail('USAGE', 'Expected --' + key + ' integer in ' + min + '..' + max)
  }
  return n
}

function parse(args) {
  const o = Object.create(null)
  let command
  for (let i = 0; i < args.length; i++) {
    const arg = args[i]
    if (!arg.startsWith('--')) {
      if (command || !Object.hasOwn(options, arg)) fail('USAGE', 'Expected one team command; see --help')
      command = arg
      continue
    }
    const key = arg.slice(2)
    if (key in o) fail('USAGE', 'Duplicate ' + arg)
    if (['stdin', 'json', 'once', 'delete-lines'].includes(key)) o[key] = true
    else {
      const value = args[++i]
      if (!value || value.startsWith('--')) fail('USAGE', 'Missing value for ' + arg)
      o[key] = value
    }
  }
  if (!command) fail('USAGE', 'Expected a team command; see --help')
  for (const key of Object.keys(o)) {
    if (!['root', 'json', ...options[command]].includes(key)) fail('USAGE', 'Unsupported --' + key + ' for ' + command)
  }
  for (const key of ['agent', 'file', 'lease']) {
    if (options[command].includes(key) && !o[key]) fail('USAGE', 'Missing --' + key)
  }
  if (command === 'commit' && !o.base) fail('USAGE', 'Missing --base from claim')
  o.ttl = number(o, 'ttl', 600, 1, 86400)
  o.since = number(o, 'since', undefined, 0, Number.MAX_SAFE_INTEGER)
  o.interval = number(o, 'interval', 250, 50, 60000)
  o.timeout = number(o, 'timeout', Infinity, 1, 2147483647)
  return { command, o }
}

async function replacement(o) {
  if ([o.stdin, o.text, o['delete-lines']].filter(Boolean).length !== 1) {
    fail('USAGE', 'Choose exactly one of --stdin, --text TEXT, --delete-lines')
  }
  if (o['delete-lines']) return ''
  if (o.text) {
    if (!o.text.isWellFormed()) fail('TEXT', 'Invalid Unicode')
    return decode(Buffer.from(o.text))
  }
  const chunks = []
  let size = 0
  for await (const chunk of process.stdin) {
    size += chunk.length
    if (size > limit) fail('SIZE', 'Input exceeds 8 MB')
    chunks.push(chunk)
  }
  if (!size) fail('TEXT', 'Empty input; use --delete-lines to remove a part')
  return decode(Buffer.concat(chunks))
}

async function emit(data) {
  if (!process.stdout.write(JSON.stringify(data) + '\n')) await once(process.stdout, 'drain')
}

async function watch(disk, o) {
  const end = performance.now() + o.timeout
  let cursor = o.since
  let poll = false
  for (;;) {
    const result = await request(disk, 'watch', { since: cursor ?? 0, poll })
    poll = true
    if (result && cursor !== result.revision) {
      await emit(result)
      if (o.once) return
      cursor = result.revision
    }
    const remaining = end - performance.now()
    if (remaining <= 0) fail('TIMEOUT', 'Watch timed out', { revision: cursor })
    await sleep(Math.min(o.interval, remaining))
  }
}

export async function team(args) {
  try {
    if (!args.length || args[0] === 'help' || args.some((arg, i) => ['-h', '--help'].includes(arg) && args[i - 1] !== '--text')) {
      if (args.includes('--json')) await emit({ ok: true, help })
      else console.log(help)
      return 0
    }
    const { command, o } = parse(args)
    const disk = store(o.root)
    if (command === 'commit') o.text = await replacement(o)
    if (command === 'watch') await watch(disk, o)
    else await emit(await request(disk, command, { ...o, since: o.since ?? 0 }))
    return 0
  } catch (e) {
    await emit({ ok: false, error: { code: e.code || 'ERROR', message: e.message, details: e.details } })
    return 1
  }
}

if (process.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
  process.exitCode = await team(process.argv.slice(2))
}
