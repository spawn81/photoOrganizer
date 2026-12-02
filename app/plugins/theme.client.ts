// Applica il tema (`data-theme`) appena parte l'app, prima del primo disegno.
export default defineNuxtPlugin(() => {
  useTheme().start()
})
