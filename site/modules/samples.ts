import { spawnSync } from 'node:child_process'
import { join } from 'node:path'
import { defineNuxtModule, useLogger } from '@nuxt/kit'
import { outdated } from '../tools/samples'

export default defineNuxtModule({
  meta: { name: 'site-samples' },
  setup(_, nuxt) {
    if (nuxt.options.dev || nuxt.options._prepare) return
    nuxt.hook('build:before', () => {
      const say = useLogger('samples')
      if (process.env.LIVWERK_CLI) {
        const run = spawnSync('bun', [join(nuxt.options.rootDir, 'tools/samples.ts')], { stdio: 'inherit' })
        if (run.status) throw new Error('Could not generate the example models')
      }
      const old = outdated()
      if (old.length) say.warn(`No current model for ${old.join(', ')}. These examples are built in the browser. Set LIVWERK_CLI to generate them.`)
    })
  },
})
