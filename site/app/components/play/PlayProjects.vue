<script setup lang="ts">
import { blank } from '~/lib/project'
import type { ProjectInfo } from '~/lib/vault'
import { useProject } from '~/stores/project'

const open = defineModel<boolean>('open', { required: true })
const emit = defineEmits<{ import: []; created: [] }>()
const { t } = useI18n()
const files = useProject()
const door = useDoor()
const toast = useToast()
const zip = useProjectZip()
const f = useFormat()
const query = ref('')
const editing = ref('')
const deleting = ref('')
const name = ref('')
const busy = ref(false)
const list = computed(() => {
  const filter = query.value.trim().toLowerCase()
  return files.recent.filter(row => row.name.toLowerCase().includes(filter))
})

watch(open, async shown => {
  if (!shown) return
  query.value = editing.value = deleting.value = ''
  files.flush()
  await files.refresh()
})

function create() {
  const project = blank()
  project.name = files.freshName(project.name)
  files.open(project)
  emit('created')
  open.value = false
}

async function act(work: () => Promise<boolean>) {
  if (busy.value) return
  busy.value = true
  try {
    if (!await work()) toast.add({ title: t('projects.failed'), color: 'error' })
    else editing.value = deleting.value = ''
  } finally {
    busy.value = false
  }
}

function choose(id: string, copy = false) {
  void act(async () => {
    if (await door.reopen(id, copy)) open.value = false
    else await files.refresh()
    return true
  })
}

function remove(id: string) {
  void act(async () => {
    if (files.currentId === id) {
      const next = files.recent.find(row => row.id !== id)
      if (next) {
        if (!await door.reopen(next.id)) return false
      } else {
        files.open(blank())
      }
    }
    return files.deleteProject(id)
  })
}

function menu(row: ProjectInfo) {
  return [
    [
      { label: t('projects.rename'), icon: 'i-lucide-pencil', onSelect: () => {
        deleting.value = ''
        name.value = row.name
        editing.value = row.id
      } },
      { label: t('projects.duplicate'), icon: 'i-lucide-copy', onSelect: () => choose(row.id, true) },
      { label: t('projects.backup'), icon: 'i-lucide-download', onSelect: () => act(async () => {
        const item = await files.read(row.id)
        if (item) zip(item.project)
        return !!item
      }) },
    ],
    [{ label: t('projects.delete'), icon: 'i-lucide-trash-2', color: 'error' as const, onSelect: () => {
      editing.value = ''
      deleting.value = row.id
    } }],
  ]
}
</script>

<template>
  <USlideover v-model:open="open" :title="t('projects.title')" :description="t('projects.hint')" side="left" :ui="{ content: 'max-w-lg!', body: 'p-4 sm:p-5' }">
    <template #body>
      <div class="flex flex-wrap gap-2">
        <UButton icon="i-lucide-plus" variant="solid" :disabled="busy" @click="create">{{ t('projects.new') }}</UButton>
        <UButton icon="i-lucide-folder-input" variant="outline" :disabled="busy" @click="open = false; emit('import')">{{ t('menu.import') }}</UButton>
      </div>
      <p v-if="files.saveFailed" role="alert" class="mt-4 text-sm text-warning">{{ t('play.saveFailed') }}</p>
      <input v-model="query" type="search" :aria-label="t('projects.search')" :placeholder="t('projects.search')" class="mt-5 h-10 w-full rounded-lg border border-default bg-muted px-3 text-sm">
      <h3 class="mt-6 mb-2 text-xs font-semibold tracking-wide text-muted uppercase">{{ t('projects.recent') }}</h3>
      <ul class="divide-y divide-default">
        <li v-for="row in list" :key="row.id" class="py-1.5">
          <form v-if="editing === row.id" class="flex items-center gap-2 py-2" @submit.prevent="name.trim() && act(() => files.renameProject(row.id, name.trim()))">
            <input v-model="name" maxlength="80" :aria-label="t('play.name')" class="h-9 min-w-0 flex-1 rounded-md border border-default px-2 text-sm" @keydown.esc.stop="editing = ''">
            <UButton type="submit" variant="solid" :disabled="!name.trim() || busy">{{ t('projects.save') }}</UButton>
            <UButton @click="editing = ''">{{ t('projects.cancel') }}</UButton>
          </form>
          <div v-else-if="deleting === row.id" class="flex flex-wrap items-center gap-2 p-2">
            <p class="min-w-32 flex-1 text-sm wrap-anywhere">{{ t('projects.confirm', { name: row.name }) }}</p>
            <UButton @click="deleting = ''">{{ t('projects.cancel') }}</UButton>
            <UButton color="error" variant="solid" :disabled="busy" @click="remove(row.id)">{{ t('projects.delete') }}</UButton>
          </div>
          <div v-else class="flex items-center gap-1 rounded-lg hover:bg-muted" :class="row.id === files.currentId && 'bg-muted'">
            <button type="button" class="flex min-w-0 flex-1 cursor-pointer items-center gap-3 px-2 py-3 text-start" :disabled="busy" @click="choose(row.id)">
              <UIcon name="i-lucide-box" class="size-5 shrink-0 text-muted" />
              <span class="min-w-0 flex-1">
                <span class="block truncate text-sm font-medium text-highlighted">{{ row.name || 'untitled' }}</span>
                <span class="mt-1 block text-xs text-muted">{{ t('examples.files', { n: row.count }, row.count) }} · {{ f.when(row.at) }}</span>
              </span>
              <span v-if="row.id === files.currentId" class="rounded-md bg-inverted px-2 py-1 text-xs text-inverted">{{ t('projects.current') }}</span>
            </button>
            <UDropdownMenu :items="menu(row)">
              <UButton class="size-10 justify-center" icon="i-lucide-ellipsis" :aria-label="t('projects.actions', { name: row.name })" :disabled="busy" />
            </UDropdownMenu>
          </div>
        </li>
      </ul>
      <p v-if="!list.length" class="py-8 text-center text-sm text-muted">{{ t('projects.empty') }}</p>
    </template>
  </USlideover>
</template>
