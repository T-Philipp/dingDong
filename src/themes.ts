import type { Accent, Background, CardStyle, Font } from './settings'
import flussUrl from './assets/fluss.webp'
import alpenUrl from './assets/alpen.webp'
import meerUrl from './assets/meer.webp'
import waldUrl from './assets/wald.webp'
import bergseeUrl from './assets/bergsee.webp'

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
  fluss: { label: 'Fluss', url: flussUrl },
  alpen: { label: 'Alpen', url: alpenUrl },
  meer: { label: 'Meer', url: meerUrl },
  wald: { label: 'Wald', url: waldUrl },
  bergsee: { label: 'Bergsee', url: bergseeUrl },
  solid: { label: 'Einfarbig', url: null }
}

export const CARD_DEFS: Record<CardStyle, { label: string }> = {
  glass: { label: 'Glaskarte' },
  free: { label: 'Frei' },
  ring: { label: 'Ring' }
}

export interface FontDef {
  label: string
  /** Schrift der großen Ziffern */
  display: string
  displayWeight: number
  tracking: string
  /** Schrift der Überschrift */
  text: string
}

export const FONT_DEFS: Record<Font, FontDef> = {
  modern: {
    label: 'Modern',
    display: "'Space Grotesk'",
    displayWeight: 300,
    tracking: '-0.04em',
    text: "'Inter Variable'"
  },
  klar: {
    label: 'Klar',
    display: "'Inter Variable'",
    displayWeight: 200,
    tracking: '-0.03em',
    text: "'Inter Variable'"
  },
  elegant: {
    label: 'Elegant',
    display: "'Fraunces Variable'",
    displayWeight: 300,
    tracking: '-0.01em',
    text: "'Fraunces Variable'"
  },
  digital: {
    label: 'Digital',
    display: "'JetBrains Mono Variable'",
    displayWeight: 300,
    tracking: '-0.02em',
    text: "'Inter Variable'"
  }
}
