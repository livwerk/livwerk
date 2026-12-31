import { brand } from '../app/brand'
import { defaultLocale, siteLocales } from './registry'

const shared = {
  brand: {
    name: brand.name,
    cli: brand.cli,
    ext: brand.ext,
    entry: brand.entry,
    lock: brand.lock,
  },
}

export default defineI18nConfig(() => ({
  legacy: false,
  fallbackLocale: defaultLocale,
  messages: Object.fromEntries(siteLocales.map((l) => [l.code, shared])) as never,
}))
