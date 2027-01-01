import * as fs from 'node:fs'
import { dirname, join, parse, resolve, sep } from 'node:path'
import { createHash, randomUUID } from 'node:crypto'
import { isUtf8 } from 'node:buffer'
import { setTimeout as sleep } from 'node:timers/promises'

export const limit = 8_000_000
export const hash = text => createHash('sha256').update(text).digest('hex')
export function fail(code, message, details) {
  throw Object.assign(Error(message), { code, details })
}

export function decode(bytes) {
  if (bytes.length > limit) fail('SIZE', 'Text exceeds 8 MB')
  if (!isUtf8(bytes) || bytes.includes(0)) fail('TEXT', 'Expected UTF-8 text without NUL')
  return bytes.toString()
}

const reserved = /^(?:con|aux|nul|prn|conin\$|conout\$|(?:com|lpt)[0-9¹²³]) *(?:\.|$)/i
const skip = /^(?:node_modules|target|out|dist|__MACOSX|build|coverage|__proto__|constructor|prototype|package(?:-lock)?\.json|tsconfig\.json)$/i
export function relative(file) {
  if (typeof file !== 'string') fail('PATH', 'Expected a relative model file')
  const name = file.replaceAll('\\', '/')
  const parts = name.split('/')
  if (Buffer.byteLength(name) > 512 || !name.isWellFormed() || parts.length > 16 ||
    !/\.(?:m?js|ts|json|toml|csv|txt|svg|obj)$/i.test(name) ||
    parts.some(p => !p || p !== p.trim() || p.startsWith('.') || p.endsWith('.') ||
      /[<>:"|?*\x00-\x1f\x7f]/.test(p) || reserved.test(p) || skip.test(p))) {
    fail('PATH', 'Unsafe or unsupported model path', { file })
  }
  return name
}

const info = path => fs.lstatSync(path, { throwIfNoEntry: false })
function directory(path) {
  if (!info(path)?.isDirectory()) fail('PATH', 'Expected a real directory, not a link: ' + path)
}

function regular(path, optional = false) {
  const stat = info(path)
  if (!stat && optional) return
  if (!stat?.isFile() || stat.nlink !== 1) fail('PATH', 'Expected an existing regular file without links: ' + path)
  return stat
}

function exact(parent, name) {
  if (!fs.readdirSync(parent).includes(name)) fail('PATH', 'Use the existing, exact path spelling: ' + name)
  return join(parent, name)
}

function read(path, max) {
  const stat = regular(path)
  const fd = fs.openSync(path, fs.constants.O_RDONLY | (fs.constants.O_NOFOLLOW || 0) | (fs.constants.O_NONBLOCK || 0))
  try {
    const opened = fs.fstatSync(fd)
    if (!opened.isFile() || opened.nlink !== 1 || opened.ino !== stat.ino || opened.dev !== stat.dev) fail('RACE', 'File changed while opening')
    if (opened.size > max) fail('SIZE', 'File too large: ' + path)
    const buf = Buffer.alloc(opened.size + 1)
    let n = 0
    while (n < buf.length) {
      const count = fs.readSync(fd, buf, n, buf.length - n, null)
      if (!count) break
      n += count
    }
    if (n !== opened.size) fail('RACE', 'File changed while reading')
    return decode(buf.subarray(0, n))
  } finally { fs.closeSync(fd) }
}

function atomic(path, text, before) {
  const parent = dirname(path)
  const tmp = join(parent, '.livwerk-' + randomUUID() + '.tmp')
  const fd = fs.openSync(tmp, 'wx', 0o600)
  let moved = false
  try {
    try {
      fs.writeFileSync(fd, text)
      if (before && process.platform !== 'win32') fs.fchmodSync(fd, regular(path).mode & 0o777)
      fs.fsyncSync(fd)
    } finally { fs.closeSync(fd) }
    if (before) before()
    else regular(path, true)
    fs.renameSync(tmp, path)
    moved = true
    if (process.platform !== 'win32') {
      const dir = fs.openSync(parent, 'r')
      try { fs.fsyncSync(dir) } finally { fs.closeSync(dir) }
    }
  } finally {
    if (!moved) fs.unlinkSync(tmp)
  }
}

function clear(lock, owner) {
  try {
    if (owner) fs.unlinkSync(join(lock, owner))
    fs.rmdirSync(lock)
  } catch (e) {
    if (!['ENOENT', 'ENOTEMPTY', 'EEXIST'].includes(e.code)) throw e
  }
}

function recoverLock(lock) {
  try {
    const stat = info(lock)
    if (!stat) return
    if (!stat.isDirectory()) fail('PATH', 'Unsafe mutex')
    const names = fs.readdirSync(lock)
    if (!names.length) return clear(lock)
    const match = /^([1-9]\d{0,9})-([a-f0-9]{32})$/.exec(names[0])
    if (names.length !== 1 || !match || Number(match[1]) > 2147483647) fail('LOCK', 'Unrecognized team mutex')
    try { process.kill(Number(match[1]), 0) } catch (e) {
      if (e.code === 'ESRCH') {
        const marker = info(join(lock, names[0]))
        if (!marker) return
        if (!marker.isFile() || marker.size !== 0 || marker.nlink !== 1) fail('LOCK', 'Unsafe mutex marker')
        clear(lock, names[0])
      } else if (e.code !== 'EPERM') throw e
    }
  } catch (e) {
    if (e.code !== 'ENOENT') throw e
  }
}

async function exclusive(dir, run) {
  const lock = join(dir, 'mutex')
  const owner = process.pid + '-' + randomUUID().replaceAll('-', '')
  const stage = join(dir, owner + '.tmp')
  fs.mkdirSync(stage, { mode: 0o700 })
  let acquired = false
  try {
    fs.writeFileSync(join(stage, owner), '', { flag: 'wx', mode: 0o600 })
    const end = performance.now() + 10000
    for (;;) {
      if (!info(lock)) {
        try {
          fs.renameSync(stage, lock)
          acquired = true
          break
        } catch (e) {
          if (!['EEXIST', 'ENOTEMPTY', 'EPERM', 'EACCES', 'EBUSY', 'EISDIR'].includes(e.code)) throw e
        }
      }
      if (performance.now() >= end) fail('BUSY', 'Team mutex busy; retry later')
      recoverLock(lock)
      await sleep(20 + Math.random() * 40)
    }
    return run()
  } finally { clear(acquired ? lock : stage, owner) }
}

export function store(input = process.cwd()) {
  if (!input || /^[\\/]{2}/.test(input) || /[\x00-\x1f]/.test(input)) fail('PATH', 'Choose a local model directory')
  const root = resolve(input)
  const drive = parse(root).root
  if (root === drive || drive.startsWith('\\\\') || (process.platform === 'win32' && root.slice(drive.length).includes(':'))) {
    fail('PATH', 'Choose a local model directory, not a drive or network share')
  }
  function checkRoot() {
    let cursor = drive
    for (const name of root.slice(drive.length).split(sep)) {
      cursor = join(cursor, name)
      directory(cursor)
    }
  }
  checkRoot()
  const dir = join(root, '.livwerk-team')
  const status = join(dir, 'status.json')
  function check() {
    checkRoot()
    directory(dir)
  }
  function source(file) {
    checkRoot()
    const parts = relative(file).split('/')
    const name = parts.pop()
    let parent = root
    for (const part of parts) {
      parent = exact(parent, part)
      directory(parent)
    }
    return exact(parent, name)
  }
  return {
    locked(run) {
      checkRoot()
      try { fs.mkdirSync(dir, { mode: 0o700 }) } catch (e) { if (e.code !== 'EEXIST') throw e }
      exact(root, '.livwerk-team')
      check()
      return exclusive(dir, run)
    },
    load() {
      check()
      if (!regular(status, true)) return
      exact(dir, 'status.json')
      return JSON.parse(read(status, 1_000_000))
    },
    save(board) {
      check()
      const data = JSON.stringify(board) + '\n'
      if (Buffer.byteLength(data) > 1_000_000) fail('SIZE', 'Activity log too large')
      atomic(status, data)
    },
    read(file) { return read(source(file), limit) },
    replace(file, text, expected, expires) {
      const path = source(file)
      regular(path)
      fs.accessSync(path, fs.constants.W_OK)
      atomic(path, text, () => {
        const current = hash(read(source(file), limit))
        if (current !== expected) fail('CONFLICT', 'File changed during commit', { current })
        if (Date.now() >= expires) fail('EXPIRED', 'Lease expired during commit')
      })
    },
  }
}
