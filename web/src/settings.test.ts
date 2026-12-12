import { describe, expect, it } from 'vitest'
import {
  applyQuery,
  toQuery,
  DEFAULT_SETTINGS,
  loadSettings,
  parseSettings,
  saveSettings,
  STORAGE_KEY
} from './settings'

describe('parseSettings', () => {
  it('Default bei leerem oder kaputtem Inhalt', () => {
    expect(parseSettings(null)).toEqual(DEFAULT_SETTINGS)
    expect(parseSettings('quatsch')).toEqual(DEFAULT_SETTINGS)
    expect(
      parseSettings({ background: 'mond', card: 42, lights: 'ja' })
    ).toEqual(DEFAULT_SETTINGS)
  })
  it('übernimmt gültige Werte einzeln', () => {
    expect(
      parseSettings({
        background: 'bergsee',
        accent: 'wald',
        lights: false,
        extra: 1
      })
    ).toEqual({
      ...DEFAULT_SETTINGS,
      background: 'bergsee',
      accent: 'wald',
      lights: false
    })
  })
})

describe('Speicher', () => {
  it('Roundtrip', () => {
    const map = new Map<string, string>()
    const store = {
      getItem: (k: string) => map.get(k) ?? null,
      setItem: (k: string, v: string) => void map.set(k, v)
    }
    saveSettings(store, { ...DEFAULT_SETTINGS, card: 'ring' })
    expect(map.has(STORAGE_KEY)).toBe(true)
    expect(loadSettings(store).card).toBe('ring')
  })
  it('defektes JSON und fehlender Speicher', () => {
    expect(loadSettings({ getItem: () => '{kaputt' })).toEqual(DEFAULT_SETTINGS)
    expect(loadSettings(undefined)).toEqual(DEFAULT_SETTINGS)
    expect(() => {
      saveSettings(
        {
          setItem: () => {
            throw new Error('voll')
          }
        },
        DEFAULT_SETTINGS
      )
    }).not.toThrow()
  })
})

describe('Link-Parameter', () => {
  it('überschreibt nur gültige Werte', () => {
    const s = applyQuery(
      DEFAULT_SETTINGS,
      new URLSearchParams('bg=alpen&font=elegant&card=quatsch&lights=0')
    )
    expect(s).toEqual({
      ...DEFAULT_SETTINGS,
      background: 'alpen',
      font: 'elegant',
      lights: false
    })
  })
  it('Roundtrip über toQuery', () => {
    const s = {
      ...DEFAULT_SETTINGS,
      background: 'meer' as const,
      accent: 'ozean' as const,
      lights: false
    }
    expect(applyQuery(DEFAULT_SETTINGS, toQuery(s))).toEqual(s)
  })
  it('ohne Parameter bleibt alles', () => {
    expect(applyQuery(DEFAULT_SETTINGS, new URLSearchParams(''))).toEqual(
      DEFAULT_SETTINGS
    )
  })
})
