import { existsSync, readdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import matter from 'gray-matter'
import { defaultLocale, siteLocales } from '../../i18n/registry'

export interface DocMeta {
  slug: string
  title: string
  description: string
  section: string
  order: number
  fallback?: boolean
}

export interface DocSource extends DocMeta {
  body: string
  file: string
}

const sectionOrder = ['start', 'core', 'advanced', 'packages', 'reference']

function rank(section: string) {
  const i = sectionOrder.indexOf(section)
  return i < 0 ? sectionOrder.length : i
}

function folder(root: string, locale: string) {
  return join(root, 'content', locale, 'docs')
}

function readFolder(dir: string): DocSource[] {
  if (!existsSync(dir)) return []
  return readdirSync(dir)
    .filter((f) => f.endsWith('.md'))
    .map((f) => {
      const file = join(dir, f)
      const { data, content } = matter(readFileSync(file, 'utf8'))
      return {
        slug: f.slice(0, -3),
        title: String(data.title ?? f),
        description: String(data.description ?? ''),
        section: String(data.section ?? 'reference'),
        order: Number(data.order ?? 99),
        body: content,
        file,
      }
    })
}

export function readDocs(root: string, locale: string): DocSource[] {
  const own = readFolder(folder(root, locale))
  const have = new Set(own.map((d) => d.slug))
  const rest = locale === defaultLocale ? [] : readFolder(folder(root, defaultLocale)).filter((d) => !have.has(d.slug)).map((d) => ({ ...d, fallback: true }))
  return [...own, ...rest].sort((a, b) => rank(a.section) - rank(b.section) || a.order - b.order || a.slug.localeCompare(b.slug))
}

export function docRoutes(root: string) {
  return siteLocales.flatMap((l) => {
    const head = l.code === defaultLocale ? '' : `/${l.code}`
    const pages = ['', '/docs', '/parts', '/showcase', '/playground', '/404'].map((p) => `${head}${p}` || '/')
    return [...pages, ...readDocs(root, l.code).map((d) => `${head}/docs/${d.slug}`)]
  })
}
