import { describe, expect, it } from 'vitest'
import {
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
