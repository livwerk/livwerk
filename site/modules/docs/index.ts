import { addTypeTemplate, addVitePlugin, defineNuxtModule } from '@nuxt/kit'
import { siteLocales } from '../../i18n/registry'
import { readDocs } from './read'
import { renderDoc } from './render'

const base = 'virtual:docs/'
const mark = '\0' + base

export default defineNuxtModule({
  meta: { name: 'site-docs' },
  setup(_, nuxt) {
    const root = nuxt.options.rootDir
    addVitePlugin({
      name: 'site-docs',
      enforce: 'pre',
      resolveId(id: string) {
        return id.startsWith(base) ? mark + id.slice(base.length) + '.js' : undefined
      },
      async load(id: string) {
        if (!id.startsWith(mark)) return
        const [kind, locale, slug] = id.slice(mark.length, -3).split('/')
        if (kind === 'index') return index(root)
        const docs = readDocs(root, locale!)
        if (kind === 'search') {
          const all = await Promise.all(docs.map((d) => renderDoc(d, locale!)))
          return `export default ${JSON.stringify(all.flatMap((p) => p.search))}`
        }
        const doc = docs.find((d) => d.slug === slug)
        if (!doc) return 'export default null'
        this.addWatchFile(doc.file)
        const { html, toc } = await renderDoc(doc, locale!)
        return `export default ${JSON.stringify({ html, toc })}`
      },
    })
    addTypeTemplate({ filename: 'types/site-docs.d.ts', getContents: () => types })
  },
})

function index(root: string) {
  const lists = Object.fromEntries(siteLocales.map((l) => [l.code, readDocs(root, l.code).map(({ body, file, ...meta }) => meta)]))
  const pages = Object.entries(lists).flatMap(([locale, docs]) => docs.map((d) => `${JSON.stringify(`${locale}/${d.slug}`)}: () => import(${JSON.stringify(`${base}page/${locale}/${d.slug}`)})`))
  const search = siteLocales.map((l) => `${JSON.stringify(l.code)}: () => import(${JSON.stringify(`${base}search/${l.code}`)})`)
  return `export const lists = ${JSON.stringify(lists)}\nexport const pages = {\n${pages.join(',\n')}\n}\nexport const search = {\n${search.join(',\n')}\n}\n`
}

const types = `declare module 'virtual:docs/index' {
  export interface DocMeta { slug: string; title: string; description: string; section: string; order: number; fallback?: boolean }
  export interface DocHeading { id: string; text: string; depth: number }
  export interface DocHit { id: string; slug: string; anchor: string; page: string; heading: string; text: string }
  export const lists: Record<string, DocMeta[]>
  export const pages: Record<string, () => Promise<{ default: { html: string; toc: DocHeading[] } | null }>>
  export const search: Record<string, () => Promise<{ default: DocHit[] }>>
}
`
