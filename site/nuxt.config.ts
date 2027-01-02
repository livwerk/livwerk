import { existsSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { brand } from './app/brand'
import { defaultLocale, messageParts, siteLocales } from './i18n/registry'
import { docRoutes } from './modules/docs/read'
import { hidden } from './tools/samples'

const root = fileURLToPath(new URL('.', import.meta.url))

export default defineNuxtConfig({
  compatibilityDate: '2026-12-01',
  modules: ['./modules/docs/index', './modules/uilocales', './modules/assets', './modules/samples', './modules/llms', '@nuxt/ui', '@pinia/nuxt', '@nuxtjs/i18n'],
  telemetry: false,
  routeRules: {
    '/**': { headers: { 'Cross-Origin-Opener-Policy': 'same-origin', 'Cross-Origin-Embedder-Policy': 'credentialless' } },
  },
  devtools: { enabled: false },
  css: ['~/assets/css/main.css'],
  ui: { fonts: false, theme: { colors: ['primary', 'neutral', 'error', 'warning'] } },
  icon: { provider: 'none', clientBundle: { scan: true, sizeLimitKb: 256 } },
  colorMode: { preference: 'system', fallback: 'light', classSuffix: '', storageKey: 'site-theme' },
  i18n: {
    baseUrl: brand.site,
    strategy: 'prefix_except_default',
    defaultLocale,
    detectBrowserLanguage: false,
    locales: siteLocales.map((l) => ({
      code: l.code,
      language: l.language,
      name: l.name,
      dir: l.dir ?? 'ltr',
      files: messageParts.map((p) => `${l.code}/${p}.json`).filter((f) => existsSync(`${root}/i18n/locales/${f}`)),
    })),
  },
  app: {
    head: {
      viewport: 'width=device-width, initial-scale=1, viewport-fit=cover',
      link: [{ rel: 'icon', type: 'image/svg+xml', href: '/mark.svg' }],
    },
  },
  router: { options: { scrollBehaviorType: 'auto' } },
  experimental: { payloadExtraction: false, appManifest: false },
  nitro: {
    preset: 'static',
    prerender: { crawlLinks: true, failOnError: !process.env.SITE_DRAFT, routes: docRoutes(root) },
  },
  vite: {
    plugins: [{ name: 'hidden-examples', enforce: 'pre', transform: (code, id) => id.endsWith('/app/lib/examples.ts') ? code.replaceAll('{hidden}', '{' + hidden().join() + '}') : undefined }],
    worker: { format: 'es', rolldownOptions: { output: { entryFileNames: '_nuxt/workers/[name]-[hash].js' } } },
    build: { chunkSizeWarningLimit: 6000, assetsInlineLimit: 0 },
  },
  typescript: { strict: true },
})
