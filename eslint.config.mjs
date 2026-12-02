import withNuxt from './.nuxt/eslint.config.mjs'

export default withNuxt({
  ignores: ['src-tauri/**', '.output/**', 'app/bindings.ts'],
})
