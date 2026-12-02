import tailwindcss from '@tailwindcss/vite'

// Configurazione Nuxt in modalità SPA statica, richiesta da Tauri.
export default defineNuxtConfig({
  compatibilityDate: '2025-05-15',
  modules: ['@nuxt/eslint'],
  ssr: false,
  devtools: { enabled: false },
  css: ['~/assets/css/main.css'],
  devServer: {
    host: '127.0.0.1',
    port: 3000,
  },
  vite: {
    plugins: [tailwindcss()],
    clearScreen: false,
    envPrefix: ['VITE_', 'TAURI_'],
    server: {
      strictPort: true,
    },
  },
  // Evita errori "too many open files" osservando la cartella Rust.
  ignore: ['**/src-tauri/**'],
})
