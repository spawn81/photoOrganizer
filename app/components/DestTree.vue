<script setup lang="ts">
import { computed } from 'vue'
import type { DestFolder } from '../bindings'
import { buildTree } from '../utils/tree'

const props = defineProps<{
  folders: readonly DestFolder[]
  title: string
  emptyText: string
}>()

const rows = computed(() => buildTree(props.folders))
</script>

<template>
  <section :aria-label="title" class="flex min-h-0 flex-col">
    <h3 class="caps m-0 px-3 py-2">{{ title }}</h3>
    <p v-if="rows.length === 0" class="m-0 px-3 text-table text-text-2">{{ emptyText }}</p>
    <ul v-else class="m-0 min-h-0 flex-1 list-none overflow-y-auto p-0 pb-2" data-selectable>
      <li
        v-for="row in rows"
        :key="row.path"
        class="flex items-baseline justify-between gap-2 py-0.5 pr-3 text-table"
        :style="{ paddingLeft: `${12 + row.depth * 16}px` }"
      >
        <span class="truncate" :class="row.depth === 0 ? 'font-medium' : ''" :title="row.path">
          {{ row.name }}
        </span>
        <span class="tabular text-text-2">{{ row.count }}</span>
      </li>
    </ul>
  </section>
</template>
