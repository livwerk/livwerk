import { randomUUID } from 'node:crypto'
import { fail, hash, limit, relative } from './team-store.js'

const digest = v => typeof v === 'string' && /^[a-f0-9]{64}$/.test(v)
const label = v => typeof v === 'string' && !!v && v.trim() === v && v.isWellFormed() && !/[\x00-\x1f\x7f]/.test(v) && Buffer.byteLength(v) <= 128
const integer = v => Number.isSafeInteger(v) && v >= 0
const range = c => integer(c.first) && integer(c.last) && c.first > 0 && c.first <= c.last && c.last <= limit
const fields = ({ agent, file, part, first, last }) => ({ agent, file, part, first, last })
const visible = c => ({ ...fields(c), base: c.base, head: c.head, expires: c.expires })
const overlaps = (a, b) => a.file === b.file && (!a.part || !b.part || a.part === b.part ||
  (a.first <= b.last && b.first <= a.last))

function valid(b) {
  if (!b || b.format !== 'livwerk-team-1' || !integer(b.revision) || !Array.isArray(b.claims) ||
    b.claims.length > 128 || !Array.isArray(b.events) || b.events.length > 64 ||
    !b.events.every((e, i) => e && e.revision === b.revision - b.events.length + i + 1 && label(e.type))) return false
  const seen = []
  for (const c of b.claims) {
    if (!c || !label(c.agent) || relative(c.file) !== c.file || !integer(c.expires) ||
      ![c.key, c.base, c.head, c.selection].every(digest) ||
      (c.part !== undefined ? !label(c.part) || !range(c) : c.first !== undefined || c.last !== undefined) ||
      seen.some(p => p.key === c.key || overlaps(c, p) || (p.file === c.file && p.head !== c.head))) return false
    seen.push(c)
  }
  const p = b.pending
  return p === undefined || (p && digest(p.after) && Number.isSafeInteger(p.delta) &&
    Math.abs(p.delta) <= limit && seen.some(c => c.key === p.key))
}

function record(disk, b, type, data) {
  b.revision++
  b.events.push({ revision: b.revision, at: Date.now(), type, ...data })
  b.events = b.events.slice(-64)
  if (!valid(b)) fail('STATE', 'Invalid team update')
  disk.save(b)
}

function finish(disk, b, c, current) {
  const { after, delta } = b.pending
  delete b.pending
  if (after !== current) {
    record(disk, b, current === c.head ? 'abort' : 'conflict', { ...fields(c), current })
    return
  }
  b.claims = b.claims.filter(p => p !== c)
  for (const peer of b.claims) {
    if (peer.file !== c.file) continue
    peer.head = after
    if (peer.first > c.last) {
      peer.first += delta
      peer.last += delta
    }
  }
  record(disk, b, 'commit', { ...fields(c), before: c.head, after, delta })
}

function load(disk) {
  const b = disk.load()
  if (b === undefined) {
    const initial = { format: 'livwerk-team-1', revision: 0, claims: [], events: [] }
    disk.save(initial)
    return initial
  }
  if (!valid(b)) fail('STATE', 'Unrecognized or corrupt .livwerk-team/status.json; refusing to overwrite')
  if (b.pending) {
    const c = b.claims.find(p => p.key === b.pending.key)
    let current
    try { current = hash(disk.read(c.file)) } catch (e) {
      if (!['PATH', 'SIZE', 'TEXT', 'ENOENT'].includes(e.code)) throw e
    }
    finish(disk, b, c, current)
  }
  const now = Date.now()
  const expired = b.claims.filter(c => c.expires <= now)
  if (expired.length) {
    b.claims = b.claims.filter(c => c.expires > now)
    record(disk, b, 'expire', { count: expired.length })
  }
  return b
}

function lines(spec) {
  if (spec === undefined) return {}
  const m = /^(\d+):(\d+)$/.exec(spec)
  const span = m && { first: Number(m[1]), last: Number(m[2]) }
  if (!span || !range(span)) fail('USAGE', 'Expected --lines FIRST:LAST (1-based, inclusive)')
  return span
}

function select(text, c) {
  if (!c.first) return { start: 0, end: text.length, text }
  let start = text.charCodeAt(0) === 0xfeff ? 1 : 0
  let end = start
  for (let i = 1; i <= c.last; i++) {
    if (end >= text.length) fail('RANGE', 'Line outside file', { lines: i - 1 })
    if (i === c.first) start = end
    const lf = text.indexOf('\n', end)
    end = lf < 0 ? text.length : lf + 1
  }
  return { start, end, text: text.slice(start, end) }
}

function baseline(expected, actual) {
  if (expected !== actual) fail('CONFLICT', 'Stale baseline; read current file, reconcile, release and claim again', { expected, current: actual })
}

function checkAgent(o) {
  if (!label(o.agent)) fail('USAGE', 'Expected --agent NAME (1-128 UTF-8 bytes)')
}

function claim(disk, b, o, ttl) {
  checkAgent(o)
  if ((o.part !== undefined) !== (o.lines !== undefined) || (o.part !== undefined && !label(o.part))) {
    fail('USAGE', 'Use --part NAME together with --lines FIRST:LAST, or neither for a whole file')
  }
  const scope = { agent: o.agent, file: relative(o.file), part: o.part, ...lines(o.lines) }
  const peers = b.claims.filter(c => c.file === scope.file)
  const busy = peers.find(c => overlaps(scope, c))
  if (busy) fail('BUSY', 'Scope already claimed', visible(busy))
  if (b.claims.length >= 128) fail('BUSY', 'Too many active claims')
  const source = disk.read(scope.file)
  const base = hash(source)
  if (o.base !== undefined) baseline(o.base, base)
  if (peers.length) baseline(peers[0].head, base)
  const { text } = select(source, scope)
  const lease = randomUUID()
  const c = { ...scope, base, head: base, key: hash(lease), selection: hash(text), expires: Date.now() + ttl }
  b.claims.push(c)
  record(disk, b, 'claim', { ...scope, base, expires: c.expires })
  return { ...visible(c), lease, text }
}

function breaks(text) {
  let count = 0
  for (let i = 0; i < text.length; i++) if (text.charCodeAt(i) === 10) count++
  return count
}

function commit(disk, b, c, o) {
  if (!c.part && !o.text) fail('USAGE', 'Cannot delete a whole file')
  if (!digest(o.base)) fail('USAGE', 'Pass the SHA-256 --base returned by claim')
  if (c.base !== o.base) fail('CONFLICT', 'Wrong lease baseline', { expected: c.base })
  const source = disk.read(c.file)
  baseline(c.head, hash(source))
  const area = select(source, c)
  if (hash(area.text) !== c.selection) fail('CONFLICT', 'Claimed text changed; release and claim again')
  let insert = o.text
  if (c.part && insert) {
    const eol = area.text.includes('\r\n') ? '\r\n' : '\n'
    insert = insert.replace(/\r?\n/g, eol)
    if (area.text.endsWith('\n') && !insert.endsWith('\n')) insert += eol
  }
  const next = source.slice(0, area.start) + insert + source.slice(area.end)
  if (Buffer.byteLength(next) > limit) fail('SIZE', 'Result exceeds 8 MB')
  const after = hash(next)
  const merged = c.base !== c.head
  if (Date.now() >= c.expires) fail('EXPIRED', 'Lease expired during commit')
  if (after === c.head) {
    b.claims = b.claims.filter(p => p !== c)
    record(disk, b, 'unchanged', fields(c))
  } else {
    const delta = c.part ? breaks(insert) - breaks(area.text) : 0
    b.pending = { key: c.key, after, delta }
    record(disk, b, 'prepare', { ...fields(c), after })
    disk.replace(c.file, next, c.head, c.expires)
    finish(disk, b, c, after)
  }
  return { ...fields(c), before: c.head, after, merged, changed: after !== c.head }
}

function run(disk, b, command, o) {
  if (command === 'status' || command === 'watch') {
    const events = b.events.filter(e => e.revision > o.since)
    return { claims: b.claims.map(visible), events, gap: o.since > b.revision || o.since + events.length < b.revision }
  }
  if (command === 'read') {
    const file = relative(o.file)
    const source = disk.read(file)
    const base = hash(source)
    const claims = b.claims.filter(c => c.file === file).map(c => ({ ...visible(c), stale: c.head !== base }))
    return { file, base, claims, text: select(source, lines(o.lines)).text }
  }
  const ttl = o.ttl * 1000
  if (command === 'claim') return claim(disk, b, o, ttl)
  checkAgent(o)
  if (!o.lease) fail('USAGE', 'Pass --lease from claim')
  const key = hash(o.lease)
  const c = b.claims.find(p => p.key === key && p.agent === o.agent)
  if (!c || Date.now() >= c.expires) fail('EXPIRED', 'Unknown, expired or foreign lease; read and claim again')
  if (command === 'commit') return commit(disk, b, c, o)
  if (command === 'renew') {
    baseline(c.head, hash(disk.read(c.file)))
    if (Date.now() >= c.expires) fail('EXPIRED', 'Lease expired during renewal')
    c.expires = Date.now() + ttl
    record(disk, b, 'renew', { ...fields(c), expires: c.expires })
    return visible(c)
  }
  if (command !== 'release') fail('USAGE', 'Unknown command')
  b.claims = b.claims.filter(p => p !== c)
  record(disk, b, 'release', fields(c))
  return fields(c)
}

export function request(disk, command, options) {
  if (command === 'watch' && options.poll) {
    try {
      const b = disk.load()
      if (b?.revision === options.since && !b.pending && valid(b) && b.claims.every(c => c.expires > Date.now())) return
    } catch (e) {
      if (!['RACE', 'ENOENT'].includes(e.code)) throw e
    }
  }
  return disk.locked(() => {
    const board = load(disk)
    const result = run(disk, board, command, options)
    return { ok: true, revision: board.revision, ...result }
  })
}
