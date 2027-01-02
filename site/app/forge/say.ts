import english from './messages/en.json'

export type Key = keyof typeof english
type Book = Record<string, string>

const books = import.meta.glob<Book>(['./messages/*.json', '!./messages/en.json'], { import: 'default' })

export class Voice {
  private book: Book = english

  async use(locale: string): Promise<void> {
    const load = books[`./messages/${locale}.json`] ?? books[`./messages/${locale.split('-')[0]}.json`]
    this.book = load ? { ...english, ...(await load()) } : english
  }

  say(key: Key, vars: Record<string, string> = {}): string {
    return (this.book[key] ?? english[key] ?? key).replace(/\{(\w+)\}/g, (_, name: string) => vars[name] ?? '')
  }
}
