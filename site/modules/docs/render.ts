import { join } from 'node:path'
import MarkdownIt from 'markdown-it'
import { createCssVariablesTheme, createHighlighter } from 'shiki'
import { defaultLocale } from '../../i18n/registry'
import type { DocSource } from './read'
import { webpSize } from './size'

export interface Rendered {
  html: string
  toc: { id: string; text: string; depth: number }[]
  search: { id: string; slug: string; anchor: string; page: string; heading: string; text: string }[]
}

const langs = ['js', 'ts', 'json', 'sh', 'html', 'text', 'powershell', 'toml', 'diff']
const theme = createCssVariablesTheme({ name: 'site', variablePrefix: '--code-', fontStyle: true })
const highlighter = createHighlighter({ themes: [theme], langs: langs.filter((l) => l !== 'text') })
const cache = new Map<string, Promise<Rendered>>()

const escape = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')

function slugify(text: string, seen: Map<string, number>) {
  const raw = text.trim().toLowerCase().replace(/[^\p{L}\p{N}]+/gu, '-').replace(/^-|-$/g, '') || 'section'
  const n = seen.get(raw) ?? 0
  seen.set(raw, n + 1)
  return n ? `${raw}-${n}` : raw
}

function localize(href: string, locale: string) {
  return locale !== defaultLocale && /^\/(docs|playground|showcase)/.test(href) ? `/${locale}${href}` : href
}

export function renderDoc(doc: DocSource, locale: string) {
  const key = `${locale}:${doc.file}:${doc.body.length}:${digest(doc.body)}`
  if (!cache.has(key)) cache.set(key, render(doc, locale))
  return cache.get(key)!
}

function digest(s: string) {
  let h = 0
  for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) | 0
  return h
}

async function render(doc: DocSource, locale: string): Promise<Rendered> {
  const shiki = await highlighter
  const md = new MarkdownIt({ html: false, linkify: true })
  const seen = new Map<string, number>()
  const toc: Rendered['toc'] = []
  const search: Rendered['search'] = [{ id: `${doc.slug}#`, slug: doc.slug, anchor: '', page: doc.title, heading: '', text: doc.description }]

  md.renderer.rules.fence = (tokens, i) => {
    const token = tokens[i]!
    const [lang = 'text', ...meta] = token.info.trim().split(/\s+/)
    const file = meta.find((m) => m.startsWith('file='))?.slice(5)
    const run = meta.includes('livwerk') || meta.includes('forge')
    const code = token.content.replace(/\n$/, '')
    const known = langs.includes(lang) && lang !== 'text'
    const body = known ? shiki.codeToHtml(code, { lang, theme: 'site' }) : `<pre class="shiki"><code>${escape(code)}</code></pre>`
    const attrs = [`data-lang="${escape(lang)}"`, run && 'data-run', file && `data-file="${escape(file)}"`].filter(Boolean).join(' ')
    const name = file ?? (lang === 'text' ? '' : lang)
    const bar = `<figcaption class="code-bar"><span class="name">${escape(name)}</span><button type="button" data-act="copy"></button>${run ? '<button type="button" data-act="run" class="run"></button>' : ''}</figcaption>`
    return `<figure class="code" ${attrs}>${bar}${body}</figure>\n`
  }
  md.renderer.rules.table_open = () => '<div class="table"><table>\n'
  md.renderer.rules.table_close = () => '</table></div>\n'

  const tokens = md.parse(doc.body, {})
  if (tokens[0]?.type === 'heading_open' && tokens[0].tag === 'h1') tokens.splice(0, 3)
  for (let i = 0; i < tokens.length; i++) {
    const t = tokens[i]!
    if (t.type === 'heading_open') {
      const text = (tokens[i + 1]!.children ?? []).map((c) => c.content).join('')
      const id = slugify(text, seen)
      t.attrSet('id', id)
      const depth = Number(t.tag.slice(1))
      if (depth <= 3) toc.push({ id, text, depth })
      search.push({ id: `${doc.slug}#${id}`, slug: doc.slug, anchor: id, page: doc.title, heading: text, text: '' })
      i += 2
      continue
    }
    if (t.type === 'inline') search[search.length - 1]!.text += ' ' + (t.children ?? []).map((c) => c.content).join('')
    if (t.type === 'fence') search[search.length - 1]!.text += ' ' + t.content
    for (const c of t.children ?? []) {
      if (c.type === 'link_open') {
        const href = String(c.attrGet('href') ?? '')
        c.attrSet('href', localize(href, locale))
        if (/^https?:/.test(href)) c.attrSet('rel', 'noopener')
      }
      if (c.type === 'image') {
        const size = webpSize(join(process.cwd(), 'public', String(c.attrGet('src'))))
        if (size) {
          c.attrSet('width', String(size[0]))
          c.attrSet('height', String(size[1]))
        }
        c.attrSet('loading', 'lazy')
        c.attrSet('decoding', 'async')
      }
    }
  }
  return { html: md.renderer.render(tokens, md.options, {}), toc, search }
}
