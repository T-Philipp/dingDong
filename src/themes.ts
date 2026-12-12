import type { Accent, Background, CardStyle } from './settings'
import flussUrl from './assets/fluss.jpg'
import bergseeUrl from './assets/bergsee.jpg'

export interface AccentDef {
  label: string
  a1: string
  a2: string
}

export const ACCENT_DEFS: Record<Accent, AccentDef> = {
  aurora: { label: 'Aurora', a1: '#818cf8', a2: '#f472b6' },
  ozean: { label: 'Ozean', a1: '#38bdf8', a2: '#2dd4bf' },
  abend: { label: 'Abendrot', a1: '#fbcfe8', a2: '#fdba74' },
  wald: { label: 'Wald', a1: '#86efac', a2: '#facc15' }
}

export const BACKGROUND_DEFS: Record<
  Background,
  { label: string; url: string | null }
> = {
  fluss: { label: 'Lucas Fluss', url: flussUrl },
  bergsee: { label: 'Bergsee', url: bergseeUrl },
  solid: { label: 'Einfarbig', url: null }
}

export const CARD_DEFS: Record<CardStyle, { label: string }> = {
  glass: { label: 'Glaskarte' },
  free: { label: 'Frei' },
  ring: { label: 'Ring' }
}
