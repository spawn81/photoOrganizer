import { readFileSync, readdirSync, statSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { nextTick } from 'vue'
import { beforeEach, describe, expect, it } from 'vitest'
import {
  LANGS,
  PLURAL_CATEGORIES,
  catalogs,
  flatten,
  formatCivilDate,
  langFromLocale,
  resetLangForTests,
  translate,
  useT,
} from './useT'

const ROOT = resolve(__dirname, '../..')
const read = (rel: string) => readFileSync(join(ROOT, rel), 'utf8')

const PLURAL_SUFFIX = /\.(zero|one|two|few|many|other)$/

/** Chiavi senza il suffisso di plurale. */
function baseKeys(catalog: Record<string, string>) {
  return new Set(Object.keys(catalog).map((k) => k.replace(PLURAL_SUFFIX, '')))
}

const placeholders = (s: string): string[] => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]!).sort()

describe('flatten', () => {
  it('appiattisce gli oggetti annidati con il punto', () => {
    expect(flatten({ a: { b: 'x', c: { d: 'y' } }, e: 'z' })).toEqual({
      'a.b': 'x',
      'a.c.d': 'y',
      e: 'z',
    })
  })
})

describe('translate', () => {
  it('restituisce il testo e sostituisce i segnaposto', () => {
    expect(translate('it', 'session.scanning', { count: 3 })).toBe('Scansione… 3 file trovati')
    expect(translate('cs', 'session.planning', { done: 1, total: 2 })).toBe('Čtení dat… 1 z 2')
  })

  it('formatta i numeri secondo la lingua', () => {
    expect(translate('it', 'session.scanning', { count: 12480 })).toContain('12.480')
    const cs = translate('cs', 'session.scanning', { count: 12480 }).replace(/\s/g, ' ')
    expect(cs).toContain('12 480')
  })

  it('un segnaposto senza valore diventa vuoto, non "undefined"', () => {
    const text = translate('it', 'session.planning', { done: 1 })
    expect(text).not.toContain('undefined')
    expect(text).not.toContain('{')
  })

  it('italiano: plurali one e other', () => {
    expect(translate('it', 'table.rowCount', { count: 1 })).toBe('1 riga')
    expect(translate('it', 'table.rowCount', { count: 0 })).toBe('0 righe')
    expect(translate('it', 'table.rowCount', { count: 5 })).toBe('5 righe')
  })

  it('ceco: 1, 2-4, 5 o più, zero e decimali hanno forme diverse', () => {
    const f = (count: number) => translate('cs', 'table.rowCount', { count }).replace(/\s/g, ' ')
    expect(f(1)).toBe('1 řádek')
    expect(f(2)).toBe('2 řádky')
    expect(f(3)).toBe('3 řádky')
    expect(f(4)).toBe('4 řádky')
    expect(f(5)).toBe('5 řádků')
    expect(f(0)).toBe('0 řádků')
    expect(f(11)).toBe('11 řádků')
    expect(f(100)).toBe('100 řádků')
    expect(f(1.5)).toBe('1,5 řádku')
  })

  it('se manca in ceco ripiega sull’italiano e avvisa', () => {
    const missing: string[] = []
    const custom = {
      it: { 'x.y': 'Ciao {name}' },
      cs: {},
    }
    const text = translate(
      'cs',
      'x.y',
      { name: 'Eva' },
      {
        catalogs: custom,
        onMissing: (k, l) => missing.push(`${l}:${k}`),
      },
    )
    expect(text).toBe('Ciao Eva')
    expect(missing).toEqual(['cs:x.y'])
  })

  it('se manca ovunque non mostra mai la chiave grezza', () => {
    expect(translate('it', 'non.esiste')).toBe('')
    expect(translate('cs', 'non.esiste', { count: 2 })).toBe('')
  })

  it('con showKeys (solo sviluppo) mostra la chiave', () => {
    expect(translate('it', 'non.esiste', undefined, { showKeys: true })).toBe('non.esiste')
  })

  it('una lingua senza la forma richiesta ripiega su "other"', () => {
    const custom = { it: { k: 'x' }, cs: { 'k.other': 'altro' } }
    expect(translate('cs', 'k', { count: 1 }, { catalogs: custom })).toBe('altro')
  })
})

describe('formati e lingua di sistema', () => {
  it('date di calendario senza spostamenti di fuso', () => {
    const d = { year: 2024, month: 3, day: 15 }
    expect(formatCivilDate(d, 'it')).toBe('15/03/2024')
    expect(formatCivilDate(d, 'cs').replace(/\s/g, '')).toBe('15.03.2024')
    // Mezzanotte e fine anno non cambiano giorno.
    expect(formatCivilDate({ year: 2023, month: 12, day: 31 }, 'it')).toBe('31/12/2023')
  })

  it('la lingua iniziale segue il sistema solo per il ceco', () => {
    expect(langFromLocale('cs-CZ')).toBe('cs')
    expect(langFromLocale('CS')).toBe('cs')
    expect(langFromLocale('it-IT')).toBe('it')
    expect(langFromLocale('en-US')).toBe('it')
    expect(langFromLocale(undefined)).toBe('it')
  })
})

describe('useT', () => {
  beforeEach(resetLangForTests)

  it('cambia lingua subito, senza riavvio', () => {
    const { t, setLang } = useT()
    expect(t('session.preview')).toBe('Anteprima')
    setLang('cs')
    expect(t('session.preview')).toBe('Náhled')
    setLang('it')
    expect(t('session.preview')).toBe('Anteprima')
  })

  it('tiene <html lang> allineato', async () => {
    const win = { document: { documentElement: { lang: '' } } } as unknown as Window
    const { setLang, start } = useT()
    start(win)
    await nextTick()
    expect(win.document.documentElement.lang).toBe('it')
    setLang('cs')
    await nextTick()
    expect(win.document.documentElement.lang).toBe('cs')
  })
})

describe('coerenza dei cataloghi it e cs', () => {
  it('hanno le stesse chiavi (senza contare i suffissi di plurale)', () => {
    const it = baseKeys(catalogs.it)
    const cs = baseKeys(catalogs.cs)
    expect([...it].filter((k) => !cs.has(k))).toEqual([])
    expect([...cs].filter((k) => !it.has(k))).toEqual([])
  })

  it('ogni testo ha gli stessi segnaposto in entrambe le lingue', () => {
    const problems: string[] = []
    const base = (k: string) => k.replace(PLURAL_SUFFIX, '')
    const itBy = new Map<string, string[]>()
    for (const [k, v] of Object.entries(catalogs.it)) itBy.set(base(k), placeholders(v))
    for (const [k, v] of Object.entries(catalogs.cs)) {
      const expected = itBy.get(base(k))
      // Le forme plurali possono omettere {count} ("jeden soubor"), mai aggiungerne altri.
      const got = placeholders(v)
      const unexpected = got.filter((p) => !expected?.includes(p))
      if (unexpected.length) problems.push(`${k}: segnaposto inattesi ${unexpected}`)
      if (!PLURAL_SUFFIX.test(k) && JSON.stringify(got) !== JSON.stringify(expected)) {
        problems.push(`${k}: ${JSON.stringify(got)} ≠ ${JSON.stringify(expected)}`)
      }
    }
    expect(problems).toEqual([])
  })

  it('ogni plurale ha tutte le forme richieste dalla lingua', () => {
    for (const lang of LANGS) {
      const bases = new Set(
        Object.keys(catalogs[lang])
          .filter((k) => PLURAL_SUFFIX.test(k))
          .map((k) => k.replace(PLURAL_SUFFIX, '')),
      )
      expect(bases.size).toBeGreaterThan(0)
      for (const base of bases) {
        for (const category of PLURAL_CATEGORIES[lang]) {
          expect(catalogs[lang][`${base}.${category}`], `${lang} ${base}.${category}`).toBeTruthy()
        }
      }
    }
  })

  it('i plurali sono gli stessi in entrambe le lingue', () => {
    const plural = (c: Record<string, string>) =>
      new Set(
        Object.keys(c)
          .filter((k) => PLURAL_SUFFIX.test(k))
          .map((k) => k.replace(PLURAL_SUFFIX, '')),
      )
    expect(plural(catalogs.cs)).toEqual(plural(catalogs.it))
  })

  it('nessun testo vuoto', () => {
    for (const lang of LANGS) {
      for (const [k, v] of Object.entries(catalogs[lang])) {
        expect(v.trim().length, `${lang} ${k}`).toBeGreaterThan(0)
      }
    }
  })

  it('l’italiano non contiene lettere ceche e il ceco non è una copia dell’italiano', () => {
    const cz = /[ěščřžýůďťňĚŠČŘŽ]/
    for (const [k, v] of Object.entries(catalogs.it)) {
      if (k.startsWith('language.')) continue
      expect(cz.test(v), `it ${k}`).toBe(false)
    }
    const identical = Object.keys(catalogs.it).filter(
      (k) =>
        catalogs.it[k] === catalogs.cs[k] &&
        ![
          'table.noDate',
          'source.exif',
          'language.cs',
          'language.it',
          'status.ok',
          'app.title',
        ].includes(k) &&
        catalogs.it[k]!.length > 4,
    )
    expect(identical).toEqual([])
  })
})

describe('chiavi usate nel codice', () => {
  function sources(dir: string): string[] {
    return readdirSync(dir).flatMap((name) => {
      const p = join(dir, name)
      if (statSync(p).isDirectory()) return name === 'i18n' ? [] : sources(p)
      return /\.(vue|ts)$/.test(name) && !/\.test\.ts$/.test(name) && name !== 'bindings.ts'
        ? [p]
        : []
    })
  }

  it('ogni t("chiave") letterale esiste in italiano e in ceco', () => {
    const missing: string[] = []
    for (const file of sources(join(ROOT, 'app'))) {
      const text = readFileSync(file, 'utf8')
      for (const m of text.matchAll(/\bt\(\s*['"`]([a-zA-Z0-9_.]+)['"`]/g)) {
        const key = m[1]!
        for (const lang of LANGS) {
          const c = catalogs[lang]
          const found = c[key] !== undefined || c[`${key}.other`] !== undefined
          if (!found) missing.push(`${lang}: ${key} (${file.replace(ROOT, '')})`)
        }
      }
    }
    expect(missing).toEqual([])
  })
})

describe('copertura dei dati che arrivano dal dominio', () => {
  it('ogni codice di errore Rust ha un messaggio in entrambe le lingue', () => {
    const core = read('src-tauri/crates/photo_core/src/error.rs')
    const app = read('src-tauri/src/error.rs') + read('src-tauri/src/commands.rs')
    const codes = new Set<string>()
    for (const m of core.matchAll(/=>\s*"([a-z_]+)"/g)) codes.add(m[1]!)
    for (const m of app.matchAll(/(?:AppError::new|AppError::with_detail)\(\s*"([a-z_]+)"/g)) {
      codes.add(m[1]!)
    }
    expect(codes.size).toBeGreaterThan(15)
    for (const lang of LANGS) {
      const missing = [...codes].filter((c) => !catalogs[lang][`error.${c}`])
      expect(missing, `${lang}`).toEqual([])
    }
  })

  it('stati del piano e fonti della data hanno un testo', () => {
    const model = read('src-tauri/crates/photo_core/src/model.rs')
    const variants = (name: string) => {
      const body = new RegExp(`pub enum ${name} \\{([^}]*)\\}`).exec(model)![1]!
      return [...body.matchAll(/^\s*([A-Z][A-Za-z]+),?\s*$/gm)].map((m) => m[1]!)
    }
    const camel = (s: string) => s.charAt(0).toLowerCase() + s.slice(1)
    for (const lang of LANGS) {
      for (const v of variants('PlanStatus')) {
        expect(catalogs[lang][`status.${camel(v)}`], `${lang} status.${v}`).toBeTruthy()
      }
      for (const v of variants('DateSource')) {
        expect(catalogs[lang][`source.${camel(v)}`], `${lang} source.${v}`).toBeTruthy()
      }
    }
  })

  it('i nomi dei mesi dell’interfaccia coincidono con quelli delle cartelle (Rust)', () => {
    const layout = read('src-tauri/crates/photo_core/src/layout.rs')
    const months = (name: string) => {
      const body = new RegExp(`${name}: \\[&str; 12\\] = \\[([^\\]]*)\\]`).exec(layout)![1]!
      return [...body.matchAll(/"([^"]+)"/g)].map((m) => m[1]!)
    }
    for (const [lang, constant] of [
      ['it', 'MONTHS_IT'],
      ['cs', 'MONTHS_CS'],
    ] as const) {
      const rust = months(constant)
      const ui = Array.from({ length: 12 }, (_, i) => catalogs[lang][`month.${i + 1}`])
      expect(ui, lang).toEqual(rust)
    }
  })
})
