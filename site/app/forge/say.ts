import { translator } from './translate'
import english from './messages/en.json'

export type Key = keyof typeof english
type Book = Record<string, string>

const books = import.meta.glob<Book>(['./messages/*.json', '!./messages/en.json'], { import: 'default' })

const engines = import.meta.glob<Book>(['./engine/*.json', '!./engine/en.json'], { import: 'default' })

export class Voice {
  translate = translator()
  private book: Book = english

  async use(locale: string): Promise<void> {
    const load = books[`./messages/${locale}.json`] ?? books[`./messages/${locale.split('-')[0]}.json`]
    const engine = engines[`./engine/${locale}.json`] ?? engines[`./engine/${locale.split('-')[0]}.json`]
    this.book = load ? { ...english, ...(await load()) } : english
    this.translate = translator(await engine?.().catch(() => undefined))
  }

  say(key: Key, vars: Record<string, string> = {}): string {
    return (this.book[key] ?? english[key] ?? key).replace(/\{(\w+)\}/g, (_, name: string) => vars[name] ?? '')
  }
}
