<script setup lang="ts">
import { brand } from '~/brand'
import { packLink } from '~/lib/share'

const props = defineProps<{ html: string }>()
const { t } = useI18n()
const router = useRouter()
const localePath = useLocalePath()
const box = ref<HTMLElement>()

function dress() {
  for (const el of box.value?.querySelectorAll<HTMLElement>('[data-act]') ?? []) el.textContent = t(`docs.${el.dataset.act}`)
  for (const el of box.value?.querySelectorAll('pre') ?? []) el.tabIndex = 0
}

async function act(el: HTMLElement) {
  const fig = el.closest<HTMLElement>('figure.code')!
  const code = fig.querySelector('pre')!.textContent ?? ''
  if (el.dataset.act === 'copy') {
    await navigator.clipboard.writeText(code)
    el.textContent = t('docs.copied')
    setTimeout(() => (el.textContent = t('docs.copy')), 1500)
    return
  }
  const entry = fig.dataset.file ?? brand.entry
  router.push(localePath('/playground') + packLink({ name: 'from-docs', entry, files: { [entry]: code }, vars: {} }))
}

function follow(e: MouseEvent) {
  const button = (e.target as HTMLElement).closest<HTMLElement>('[data-act]')
  if (button) return act(button)
  const href = (e.target as HTMLElement).closest('a')?.getAttribute('href')
  if (!href?.startsWith('/') || e.ctrlKey || e.metaKey || e.shiftKey || e.button) return
  e.preventDefault()
  router.push(href)
}

onMounted(dress)
watch(() => props.html, () => nextTick(dress))
</script>

<template>
  <div ref="box" class="doc" @click="follow" v-html="html" />
</template>
