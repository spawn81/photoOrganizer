<script setup lang="ts">
withDefaults(
  defineProps<{
    variant?: 'primary' | 'secondary' | 'ghost' | 'danger'
    type?: 'button' | 'submit'
    disabled?: boolean
  }>(),
  { variant: 'secondary', type: 'button', disabled: false },
)

const base =
  'inline-flex h-7 items-center justify-center gap-2 rounded-1 border px-3 text-body font-medium whitespace-nowrap transition-colors disabled:cursor-not-allowed disabled:opacity-50'

const variants = {
  primary:
    'border-accent bg-accent text-accent-text enabled:hover:border-accent-hover enabled:hover:bg-accent-hover',
  secondary: 'border-control bg-surface text-text enabled:hover:bg-surface-2',
  ghost: 'border-transparent bg-transparent text-text enabled:hover:bg-surface-2',
  danger: 'border-err bg-surface text-err enabled:hover:bg-surface-2',
}
</script>

<template>
  <button :type="type" :disabled="disabled" :class="[base, variants[variant]]">
    <slot />
  </button>
</template>
