import { mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, join, posix } from 'node:path'
import matter from 'gray-matter'
import { defineNuxtModule } from '@nuxt/kit'
import { brand } from '../app/brand'
import { defaultLocale } from '../i18n/registry'
import { readDocs } from './docs/read'

const link = /\]\((?!https?:|#|\/)([^)\s]+)\)/g

export function llms(root: string) {
  const from = join(root, '../skill/livwerk')
  const names = readdirSync(from, { recursive: true, encoding: 'utf8' }).map((f) => f.replaceAll('\\', '/')).filter((f) => f.endsWith('.md')).sort()
  const { data, content } = matter(readFileSync(join(from, 'SKILL.md'), 'utf8'))
  const url = (path: string) => new URL(path, brand.site).href
  const whole = (text: string, file: string) => text.replace(link, (_, to: string) => `](${url('/' + posix.join('skill', posix.dirname(file), to))})`).replaceAll('`references/', '`' + url('/skill/references/'))
  const files = names.map((name) => ({ name, text: whole(readFileSync(join(from, name), 'utf8'), name) }))
  const title = (text: string, name: string) => /^# (.+)$/m.exec(text)?.[1] ?? posix.basename(name, '.md')
  const more = files.filter((f) => f.name !== 'SKILL.md').map((f) => `- [${title(f.text, f.name)}](${url('/skill/' + f.name)})`)
  const docs = readDocs(root, defaultLocale).map((d) => `- [${d.title}](${url('/docs/' + d.slug)}): ${d.description}`)
  const body = whole(content, 'SKILL.md').trim().replace(/^# .+\n+/, '')
  const text = [`# ${brand.name}`, `> ${String(data.description ?? '').trim()}`, body, ...(more.length ? [`## Skill references\n\n${more.join('\n')}`] : []), `## Documentation\n\n${docs.join('\n')}`].join('\n\n') + '\n'
  return { text, files }
}

export default defineNuxtModule({
  meta: { name: 'site-llms' },
  setup(_, nuxt) {
    const out = join(nuxt.options.rootDir, 'public')
    const { text, files } = llms(nuxt.options.rootDir)
    writeFileSync(join(out, 'llms.txt'), text)
    rmSync(join(out, 'skill'), { recursive: true, force: true })
    for (const f of files) {
      const to = join(out, 'skill', f.name)
      mkdirSync(dirname(to), { recursive: true })
      writeFileSync(to, f.text)
    }
  },
})
