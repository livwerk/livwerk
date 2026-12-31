export interface SiteLocale {
  code: string
  language: string
  name: string
  ui: string
  dir?: 'ltr' | 'rtl'
}

export const defaultLocale = 'en'

export const siteLocales: SiteLocale[] = [
  { code: 'en', language: 'en', name: 'English', ui: 'en' },
]

export const messageParts = ['common', 'home', 'pages', 'play', 'panels']
