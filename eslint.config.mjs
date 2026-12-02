import withNuxt from './.nuxt/eslint.config.mjs'

export default withNuxt(
  {
    ignores: ['src-tauri/**', '.output/**', 'app/bindings.ts'],
  },
  {
    // Prettier scrive `<input />`: la regola non deve contraddirlo per gli elementi void.
    rules: {
      'vue/html-self-closing': [
        'warn',
        { html: { void: 'any', normal: 'always', component: 'always' } },
      ],
    },
  },
)
