<script setup lang="ts">
import { isScript } from '~/lib/project'
import { usePrefs } from '~/stores/prefs'
import { brand } from '~/brand'
import { useProject } from '~/stores/project'
import { useRun } from '~/stores/run'

interface Row {
  path: string
  name: string
  depth: number
  dir: boolean
}

const { t } = useI18n()
const toast = useToast()
const files = useProject()
const run = useRun()
const prefs = usePrefs()
const shut = ref(new Set<string>())
const naming = ref<{ from: string; text: string; bad: string } | null>(null)
const field = ref<HTMLInputElement[] | HTMLInputElement>()

const rows = computed<Row[]>(() => {
  const out: Row[] = []
  const seen = new Set<string>()
  for (const path of files.paths) {
    const bits = path.split('/')
    let hidden = false
    for (let i = 1; i < bits.length; i++) {
      const dir = bits.slice(0, i).join('/')
      if (!seen.has(dir) && !hidden) out.push({ path: dir, name: bits[i - 1]!, depth: i - 1, dir: true })
      seen.add(dir)
      hidden ||= shut.value.has(dir)
    }
    if (!hidden) out.push({ path, name: bits.at(-1)!, depth: bits.length - 1, dir: false })
  }
  return out
})

function toggle(dir: string) {
  const next = new Set(shut.value)
  if (!next.delete(dir)) next.add(dir)
  shut.value = next
}

async function ask(from: string, text: string) {
  naming.value = { from, text, bad: '' }
  await nextTick()
  const el = [field.value].flat()[0]
  el?.focus()
  const dot = text.lastIndexOf('/') + 1
  const stem = text.slice(dot).indexOf('.')
  el?.setSelectionRange(dot, stem < 0 ? text.length : dot + stem)
}

function add(dir = '') {
  const head = dir ? dir + '/' : ''
  let n = 1
  while (`${head}part${n}${brand.ext}` in files.project.files) n++
  ask('', `${head}part${n}${brand.ext}`)
}

function changed() {
  if (prefs.saved.auto) run.soon()
  else run.stale = true
}

function settle() {
  const n = naming.value
  if (!n) return
  const bad = n.from ? files.rename(n.from, n.text) : files.create(n.text, '')
  if (bad) n.bad = t(`files.bad.${bad}`)
  else {
    naming.value = null
    changed()
  }
}

function drop(path: string) {
  const undo = files.remove(path)
  if (!undo) return toast.add({ title: t('files.last'), color: 'warning' })
  changed()
  toast.add({ title: t('files.removed', { name: path }), actions: [{ label: t('play.undo'), color: 'neutral', variant: 'outline', onClick: () => { undo(); changed() } }] })
}

const menu = (r: Row) => [[
  ...(r.dir ? [{ label: t('files.addHere'), icon: 'i-lucide-file-plus', onSelect: () => add(r.path) }] : []),
  { label: t('files.rename'), icon: 'i-lucide-pencil', onSelect: () => ask(r.path, r.path) },
  ...(!r.dir && r.path !== files.project.entry && isScript(r.path) ? [{ label: t('files.setEntry'), icon: 'i-lucide-play', onSelect: () => { files.project.entry = r.path; changed() } }] : []),
  { label: t('files.remove'), icon: 'i-lucide-trash-2', color: 'error' as const, onSelect: () => drop(r.path) },
]]
</script>

<template>
  <aside class="flex h-full min-h-0 flex-col bg-default" :aria-label="t('files.title')">
    <div class="flex h-9 shrink-0 items-center border-b border-default ps-3 pe-1 text-[0.8125rem] font-semibold text-highlighted">
      <span class="flex-1 truncate">{{ t('files.title') }}</span>
      <UTooltip :text="t('files.add')"><UButton icon="i-lucide-file-plus" :aria-label="t('files.add')" @click="add()" /></UTooltip>
    </div>
    <ul class="scroll-thin min-h-0 flex-1 overflow-auto py-1 text-[0.8125rem]">
      <li v-if="naming && !naming.from" class="px-2 py-1">
        <input ref="field" v-model="naming.text" class="figure h-7 w-full rounded-xs border border-accented bg-(--sheet) px-1.5 outline-none focus:border-inverted" :aria-label="t('files.name')" @keydown.enter="settle" @keydown.esc="naming = null" @blur="naming = null">
        <p v-if="naming.bad" class="mt-1 text-xs text-error">{{ naming.bad }}</p>
      </li>
      <li v-for="r in rows" :key="r.path">
        <div v-if="naming?.from === r.path" class="px-2 py-1">
          <input ref="field" v-model="naming.text" class="figure h-7 w-full rounded-xs border border-accented bg-(--sheet) px-1.5 outline-none focus:border-inverted" :aria-label="t('files.name')" @keydown.enter="settle" @keydown.esc="naming = null" @blur="naming = null">
          <p v-if="naming.bad" class="mt-1 text-xs text-error">{{ naming.bad }}</p>
        </div>
        <UContextMenu v-else :items="menu(r)">
          <div class="group flex h-7 items-center pe-1 hover:bg-elevated" :class="r.path === files.active && 'bg-elevated text-highlighted'">
            <button type="button" class="figure flex h-full min-w-0 flex-1 cursor-pointer items-center gap-1.5 text-start" :style="{ paddingInlineStart: `${r.depth * 0.85 + 0.75}rem` }" :title="r.path" @click="r.dir ? toggle(r.path) : files.show(r.path)" @dblclick="!r.dir && ask(r.path, r.path)" @keydown.f2="ask(r.path, r.path)" @keydown.delete="drop(r.path)">
              <UIcon v-if="r.dir" :name="shut.has(r.path) ? 'i-lucide-chevron-right' : 'i-lucide-chevron-down'" class="size-3.5 shrink-0 text-dimmed" />
              <span class="truncate" :class="r.path === files.project.entry && 'font-semibold'">{{ r.name }}</span>
            </button>
            <UDropdownMenu :items="menu(r)">
              <button type="button" class="grid size-6 shrink-0 cursor-pointer place-items-center rounded-xs text-dimmed opacity-0 group-hover:opacity-100 hover:text-highlighted focus-visible:opacity-100 data-[state=open]:opacity-100 pointer-coarse:opacity-100" :aria-label="t('files.menu', { name: r.path })">
                <UIcon name="i-lucide-ellipsis" class="size-4" />
              </button>
            </UDropdownMenu>
          </div>
        </UContextMenu>
      </li>
    </ul>
  </aside>
</template>
