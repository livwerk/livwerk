import { cpSync, existsSync, mkdirSync, writeFileSync } from 'node:fs'
import { brand } from '../app/brand'
import { docRoutes } from './docs/read'
import { join } from 'node:path'
import { defineNuxtModule } from '@nuxt/kit'

export default defineNuxtModule({
  meta: { name: 'site-assets' },
  setup(_, nuxt) {
    nuxt.hook('nitro:config', (config) => {
      config.ignore = config.ignore?.filter((p) => !p?.includes('.d.'))
    })
    const root = nuxt.options.rootDir
    const routes = docRoutes(root).filter(route => !route.endsWith('/404'))
    const urls = routes.map(route => '<url><loc>' + new URL(route, brand.site).href + '</loc></url>')
    writeFileSync(join(root, 'public/sitemap.xml'), [
      '<?xml version="1.0" encoding="UTF-8"?>',
      '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">',
      ...urls, '</urlset>', '',
    ].join('\n'))
    const from = join(root, 'node_modules/three/examples/jsm/libs/basis')
    const to = join(root, 'public/vendor/basis')
    if (!existsSync(from)) return
    mkdirSync(to, { recursive: true })
    for (const f of ['basis_transcoder.js', 'basis_transcoder.wasm']) cpSync(join(from, f), join(to, f))
  },
})
