export { version } from './dist/version.js'

export function request(input) {
  const opts = typeof input === 'string' ? { source: input } : input
  if (!opts || typeof opts !== 'object') throw new TypeError('Expected JavaScript source or a project')
  const { entry = 'main.livwerk.js', vars = {}, draft = false, check = true, timeout = 120000 } = opts
  const files = opts.files ?? { [entry]: opts.source }
  if (opts.files && opts.source !== undefined) throw Error('Pass source or files, not both')
  if (typeof entry !== 'string' || !Object.hasOwn(files, entry)) throw Error('Missing entry: ' + entry)
  for (const [name, src] of Object.entries(files)) {
    if (/[\\:\x00-\x1f]/.test(name) || name.split('/').some(p => !p || p === '.' || p === '..')) throw Error('Invalid project path: ' + name)
    if (typeof src !== 'string') throw Error('Expected source text for ' + name)
    if (/\.[mc]?ts$/.test(name)) throw Error('This runner accepts JavaScript only. Use the native CLI for TypeScript.')
  }
  if (!files[entry].trim()) throw Error('Empty entry: ' + entry)
  if (!Number.isInteger(timeout) || timeout < 1 || timeout > 2147483647) throw Error('Invalid timeout in milliseconds')
  return { files, entry, vars, draft, check, timeout }
}

export function listen(payload, start) {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(Error('Livwerk timed out')), payload.timeout)
    const fail = e => { clearTimeout(timer); reject(e instanceof Error ? e : Error(String(e))) }
    const receive = m => {
      clearTimeout(timer)
      if (m.error) reject(Error(m.error))
      else if (m.glb instanceof Uint8Array && m.report) resolve(m)
      else reject(Error('Invalid Livwerk worker response'))
    }
    try { start(receive, fail) } catch (e) { fail(e) }
  })
}
