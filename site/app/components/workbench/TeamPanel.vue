<script setup lang="ts">
import { picker } from '~/lib/team/folder'
import { useLocalFolder } from '~/lib/team/watch'

const { choose, folder, disconnect, scan, apply, live, base, incomingState, last, pending, edited, error, scanning } = useLocalFolder()
const supported = !!picker()
</script>

<template>
  <div class="space-y-3 p-3 text-xs">
    <div class="flex flex-wrap items-center gap-2">
      <h3 class="font-semibold text-highlighted">Local agents</h3>
      <span v-if="folder" class="figure truncate">{{ folder.name }}</span>
      <UButton v-if="!folder" size="xs" :disabled="!supported" @click="choose">Choose model folder</UButton>
      <template v-else>
        <UButton size="xs" variant="outline" :disabled="scanning" @click="scan">Refresh</UButton>
        <UButton size="xs" variant="ghost" @click="disconnect">Disconnect</UButton>
      </template>
    </div>
    <p v-if="!supported">Folder watching requires a desktop browser with File System Access, on HTTPS or localhost.</p>
    <p v-if="!folder" class="text-muted">Open the project your agents are editing on this computer. No server or account. Only choose trusted model folders: opening a project runs its scripts.</p>
    <p v-if="error" class="break-words text-error" role="alert">{{ error }}</p>
    <template v-if="folder">
      <div v-if="incomingState" class="space-y-1">
        <p class="text-muted">Revision {{ incomingState.revision }} · {{ incomingState.claims.length }} active claims</p>
        <p v-for="(c, i) in incomingState.claims" :key="i" class="break-words"><strong>{{ c.agent }}</strong> · {{ c.file }} {{ c.part || '' }}</p>
      </div>
      <template v-if="base">
        <label class="flex items-center gap-2"><input v-model="live" type="checkbox"> Automatically run stable updates from this trusted folder</label>
        <p v-if="pending?.conflicts.length" class="text-error" role="alert">Paused. Edited both here and on disk: {{ pending.conflicts.join(', ') }}. Save a ZIP before resolving the differences.</p>
        <p v-if="pending?.paths.length" class="break-words">Incoming: {{ pending.paths.join(', ') }}</p>
        <p v-else-if="last.length" class="break-words text-muted">Last update: {{ last.join(', ') }}</p>
        <p v-if="edited.length" class="break-words text-warning">Browser-only changes: {{ edited.join(', ') }}</p>
        <UButton v-if="pending?.paths.length" size="xs" :disabled="!!pending.conflicts.length || !!error" @click="apply">Merge &amp; run</UButton>
      </template>
      <UButton v-else-if="incomingState" size="xs" @click="apply">Open &amp; run {{ incomingState.project.entry }}</UButton>
      <p class="text-muted">Read-only link. Changes here never overwrite files on disk. Disconnecting keeps your current browser copy.</p>
    </template>
  </div>
</template>
