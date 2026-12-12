/**
 * Einstellungen aus dem Zahnrad-Menü. Sie werden im localStorage gespeichert
 * und beim Laden streng validiert: Ein kaputter oder veralteter Eintrag darf
 * die Seite nie lahmlegen, sondern fällt auf den Default zurück.
 */

export const BACKGROUNDS = [
  'fluss',
  'alpen',
  'meer',
  'wald',
  'bergsee',
  'solid'
] as const
export const CARD_STYLES = ['glass', 'free', 'ring'] as const
export const ACCENTS = ['aurora', 'ozean', 'abend', 'wald'] as const
export const FONTS = ['modern', 'klar', 'elegant', 'digital'] as const

export type Background = (typeof BACKGROUNDS)[number]
export type CardStyle = (typeof CARD_STYLES)[number]
export type Accent = (typeof ACCENTS)[number]
export type Font = (typeof FONTS)[number]

export interface Settings {
  background: Background
  card: CardStyle
  accent: Accent
  font: Font
  lights: boolean
}

/** Default = Entwurf F: Aurora-Glaskarte auf Lucas Foto. */
export const DEFAULT_SETTINGS: Readonly<Settings> = {
  background: 'fluss',
  card: 'glass',
  accent: 'aurora',
  font: 'modern',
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
    font: pick(FONTS, obj.font, DEFAULT_SETTINGS.font),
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

/**
 * Einstellungen aus einem geteilten Link (?bg=alpen&card=glass&accent=wald&font=klar&lights=0).
 * Nur vorhandene, gültige Parameter überschreiben die Basis.
 */
export function applyQuery(base: Settings, params: URLSearchParams): Settings {
  const lights = params.get('lights')
  return parseSettings({
    ...base,
    ...(params.has('bg') && { background: params.get('bg') }),
    ...(params.has('card') && { card: params.get('card') }),
    ...(params.has('accent') && { accent: params.get('accent') }),
    ...(params.has('font') && { font: params.get('font') }),
    ...(lights === '0' || lights === '1' ? { lights: lights === '1' } : {})
  })
}

export function toQuery(settings: Settings): URLSearchParams {
  return new URLSearchParams({
    bg: settings.background,
    card: settings.card,
    accent: settings.accent,
    font: settings.font,
    lights: settings.lights ? '1' : '0'
  })
}
