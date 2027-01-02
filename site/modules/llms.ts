import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { basename, join } from 'node:path'
import { defineNuxtModule } from '@nuxt/kit'
import { brand } from '../app/brand'
import { defaultLocale } from '../i18n/registry'
import { readDocs } from './docs/read'

export function llms(root: string) {
  const from = join(root, '../apps/forge/src/guide')
  const url = (path: string) => new URL(path, brand.site).href
  const files = readdirSync(from).filter((f) => f.endsWith('.md')).sort().map((name) => ({ name, text: readFileSync(join(from, name), 'utf8').replace(/^<!--.*-->\n/gm, '') }))
  const title = (text: string, name: string) => /^# (.+)$/m.exec(text)?.[1] ?? basename(name, '.md')
  const more = files.filter((f) => f.name !== 'guide.md').map((f) => `- [${title(f.text, f.name)}](${url('/guide/' + f.name)})`)
  const docs = readDocs(root, defaultLocale).map((d) => `- [${d.title}](${url('/docs/' + d.slug)}): ${d.description}`)
  const body = readFileSync(join(from, 'guide.md'), 'utf8').trim().replace(/^# .+\n+/, '')
  const text = [`# ${brand.name}`, '> Parametric 3D models written in JavaScript.', body, `## Guide pages\n\n${more.join('\n')}`, `## Documentation\n\n${docs.join('\n')}`].join('\n\n') + '\n'
  return { text, files }
}

export default defineNuxtModule({
  meta: { name: 'site-llms' },
  setup(_, nuxt) {
    const out = join(nuxt.options.rootDir, 'public')
    const { text, files } = llms(nuxt.options.rootDir)
    writeFileSync(join(out, 'llms.txt'), text)
    rmSync(join(out, 'guide'), { recursive: true, force: true })
    mkdirSync(join(out, 'guide'), { recursive: true })
    for (const f of files) writeFileSync(join(out, 'guide', f.name), f.text)
  },
})
