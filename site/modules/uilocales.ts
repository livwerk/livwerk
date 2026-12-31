import { addTemplate, addTypeTemplate, defineNuxtModule } from '@nuxt/kit'
import { siteLocales } from '../i18n/registry'

export default defineNuxtModule({
  meta: { name: 'ui-locales' },
  setup() {
    addTemplate({
      filename: 'ui-locales.mjs',
      write: true,
      getContents: () => {
        const names = [...new Set(siteLocales.map((l) => l.ui))]
        const map = siteLocales.map((l) => `${JSON.stringify(l.code)}: ${l.ui}`).join(', ')
        return `import { ${names.join(', ')} } from '@nuxt/ui/locale'\nexport const uiLocales = { ${map} }\n`
      },
    })
    addTypeTemplate({
      filename: 'types/ui-locales.d.ts',
      getContents: () => `declare module '#build/ui-locales.mjs' {\n  export const uiLocales: Record<string, any>\n}\n`,
    })
  },
})
