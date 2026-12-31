interface Sheet {
  name?: string
  main?: string
  module?: string
  exports?: unknown
}

function first(x: unknown): string {
  if (typeof x === 'string') return x
  if (!x || typeof x !== 'object') return ''
  const o = x as Record<string, unknown>
  for (const k of ['.', 'livwerk', 'forge', 'import', 'module', 'default', 'browser']) {
    const hit = k in o ? first(o[k]) : ''
    if (hit) return hit
  }
  return ''
}

export function packagePaths(files: Record<string, string>) {
  const out: Record<string, string[]> = {}
  for (const [path, text] of Object.entries(files)) {
    if (!path.endsWith('/package.json')) continue
    let sheet: Sheet
    try {
      sheet = JSON.parse(text)
    } catch {
      continue
    }
    if (!sheet.name) continue
    const dir = path.slice(0, -'package.json'.length)
    const main = (first(sheet.exports) || sheet.module || sheet.main || 'index.js').replace(/^\.\//, '')
    out[sheet.name] = [dir + main]
    if (sheet.exports && typeof sheet.exports === 'object') {
      for (const [key, value] of Object.entries(sheet.exports)) {
        const to = first(value).replace(/^\.\//, '')
        if (key.startsWith('./') && to) out[`${sheet.name}/${key.slice(2)}`] = [dir + to]
      }
    } else out[`${sheet.name}/*`] = [`${dir}*`]
  }
  return out
}
