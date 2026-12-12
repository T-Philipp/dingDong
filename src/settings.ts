/**
 * Einstellungen aus dem Zahnrad-Menü. Sie werden im localStorage gespeichert
 * und beim Laden streng validiert: Ein kaputter oder veralteter Eintrag darf
 * die Seite nie lahmlegen, sondern fällt auf den Default zurück.
 */

export const BACKGROUNDS = ['fluss', 'bergsee', 'solid'] as const
export const CARD_STYLES = ['glass', 'free', 'ring'] as const
export const ACCENTS = ['aurora', 'ozean', 'abend', 'wald'] as const

export type Background = (typeof BACKGROUNDS)[number]
export type CardStyle = (typeof CARD_STYLES)[number]
export type Accent = (typeof ACCENTS)[number]

export interface Settings {
  background: Background
  card: CardStyle
  accent: Accent
  lights: boolean
}

/** Default = Entwurf F: Aurora-Glaskarte auf Lucas Foto. */
export const DEFAULT_SETTINGS: Readonly<Settings> = {
  background: 'fluss',
  card: 'glass',
  accent: 'aurora',
  lights: true
}

export const STORAGE_KEY = 'dingdong.settings.v1'

function pick<T extends string>(
  options: readonly T[],
  value: unknown,
  fallback: T
): T {
  return options.find((o) => o === value) ?? fallback
}

export function parseSettings(raw: unknown): Settings {
  const obj: Record<string, unknown> =
    typeof raw === 'object' && raw !== null ? { ...raw } : {}
  return {
    background: pick(BACKGROUNDS, obj.background, DEFAULT_SETTINGS.background),
    card: pick(CARD_STYLES, obj.card, DEFAULT_SETTINGS.card),
    accent: pick(ACCENTS, obj.accent, DEFAULT_SETTINGS.accent),
    lights:
      typeof obj.lights === 'boolean' ? obj.lights : DEFAULT_SETTINGS.lights
  }
}

type ReadStore = Pick<Storage, 'getItem'>
type WriteStore = Pick<Storage, 'setItem'>

export function loadSettings(store: ReadStore | undefined): Settings {
  try {
    const json = store?.getItem(STORAGE_KEY)
    return parseSettings(json ? (JSON.parse(json) as unknown) : null)
  } catch {
    return { ...DEFAULT_SETTINGS }
  }
}

export function saveSettings(
  store: WriteStore | undefined,
  settings: Settings
): void {
  try {
    store?.setItem(STORAGE_KEY, JSON.stringify(settings))
  } catch {
    // Privater Modus oder Speicher voll: Einstellungen gelten dann nur bis zum Neuladen.
  }
}
