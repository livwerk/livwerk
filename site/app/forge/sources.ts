import type { Ask, Scan, Scans } from './protocol'
import { strip, typed } from './strip'

type File = { scan?: Scan; text: string; code: string; blob: Blob; bad?: Ask['invalid'][string] }

export class Sources {
  private last = new Map<string, File>()

  remember(scans: Scans) {
    for (const [name, scan] of scans) {
      const file = this.last.get(name)
      if (file) file.scan = scan
    }
  }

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
    const scans: Scans = new Map()
    const sources: [string, Blob][] = []
    for (const [name, text] of Object.entries(input)) {
      const code = fresh.files[name]
      const file: File = code === undefined ? this.last.get(name)! : { text, code, blob: new Blob([code]), bad: fresh.invalid[name] }
      next.set(name, file)
      if (file.scan) scans.set(name, file.scan)
      files[name] = file.code
      if (file.bad) invalid[name] = file.bad
      sources.push([name, file.blob])
    }
    this.last = next
    return { files, invalid, scans, sources, changed: Object.keys(changed).length }
  }
}
