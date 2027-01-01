import type { Ask } from './protocol'
import { strip, typed } from './strip'

type File = { text: string; code: string; blob: Blob; bad?: Ask['invalid'][string] }

export class Sources {
  private last = new Map<string, File>()

  async update(input: Ask['files'], active: () => boolean) {
    const changed: Ask['files'] = Object.create(null)
    for (const [name, text] of Object.entries(input)) {
      if (this.last.get(name)?.text !== text) changed[name] = text
    }
    const fresh = typed(changed) ? await strip(changed) : { files: changed, invalid: Object.create(null) as Ask['invalid'] }
    if (!active()) return null
    const files: Ask['files'] = Object.create(null)
    const invalid: Ask['invalid'] = Object.create(null)
    const next = new Map<string, File>()
    const sources: [string, Blob][] = []
    for (const [name, text] of Object.entries(input)) {
      const code = fresh.files[name]
      const file = code === undefined ? this.last.get(name)! : { text, code, blob: new Blob([code]), bad: fresh.invalid[name] }
      next.set(name, file)
      files[name] = file.code
      if (file.bad) invalid[name] = file.bad
      sources.push([name, file.blob])
    }
    this.last = next
    return { files, invalid, sources, changed: Object.keys(changed).length }
  }
}
