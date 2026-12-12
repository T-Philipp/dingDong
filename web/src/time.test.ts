import { describe, expect, it } from 'vitest'
import {
  fixedState,
  fixedTarget,
  parseClock,
  formatRemaining,
  formatTarget,
  msToNextSecond,
  nextBoundary,
  previousBoundary,
  startState
} from './time'

// vite.config.ts setzt TZ=Europe/Berlin
const at = (iso: string) => new Date(iso)

describe('Raster', () => {
  it('nächste halbe Stunde', () => {
    expect(nextBoundary(at('2026-12-17T18:41:12'), 30)).toEqual(
      at('2026-12-17T19:00:00')
    )
    expect(nextBoundary(at('2026-12-17T18:05:00'), 30)).toEqual(
      at('2026-12-17T18:30:00')
    )
  })
  it('genau auf der Grenze zählt als vorherige', () => {
    expect(previousBoundary(at('2026-12-17T19:00:00'), 30)).toEqual(
      at('2026-12-17T19:00:00')
    )
    expect(nextBoundary(at('2026-12-17T19:00:00'), 30)).toEqual(
      at('2026-12-17T19:30:00')
    )
  })
  it('über Mitternacht', () => {
    expect(nextBoundary(at('2026-12-17T23:45:00'), 30)).toEqual(
      at('2026-12-18T00:00:00')
    )
  })
  it('Sommerzeit-Beginn (02:00 → 03:00)', () => {
    const next = nextBoundary(at('2027-03-28T01:40:00'), 30)
    expect(next.getHours()).toBe(3)
    expect(next.getMinutes()).toBe(0)
    expect(next.getTime() - at('2027-03-28T01:40:00').getTime()).toBe(
      20 * 60_000
    )
  })
  it('Winterzeit-Beginn (03:00 → 02:00) bleibt im 30-Min-Takt', () => {
    const t = new Date(Date.UTC(2027, 9, 31, 0, 40)) // 02:40 Sommerzeit
    expect(nextBoundary(t, 30).getTime() - t.getTime()).toBe(20 * 60_000)
  })
})

describe('startState', () => {
  it('Countdown mit Fortschritt', () => {
    const s = startState(at('2026-12-17T18:55:23'))
    expect(s.kind).toBe('countdown')
    if (s.kind !== 'countdown') return
    expect(s.target).toEqual(at('2026-12-17T19:00:00'))
    expect(s.remainingMs).toBe(277_000)
    expect(s.progress).toBeCloseTo(277 / 300)
  })
  it('nach Beginn 2 Minuten ausgeblendet', () => {
    expect(startState(at('2026-12-17T19:00:00')).kind).toBe('started')
    expect(startState(at('2026-12-17T19:01:59')).kind).toBe('started')
    expect(startState(at('2026-12-17T19:02:00')).kind).toBe('countdown')
  })
  it('wartet, wenn Vorlauf kürzer als Abstand', () => {
    const s = startState(at('2026-12-17T18:40:00'), {
      stepMin: 30,
      leadMin: 5,
      holdMin: 10,
      progressMin: 5
    })
    expect(s.kind).toBe('waiting')
  })
})

describe('Formatierung', () => {
  it('mm:ss mit aufgerundeten Sekunden', () => {
    expect(formatRemaining(277_000)).toBe('04:37')
    expect(formatRemaining(276_001)).toBe('04:37')
    expect(formatRemaining(0)).toBe('00:00')
    expect(formatRemaining(-5)).toBe('00:00')
    expect(formatRemaining(30 * 60_000)).toBe('30:00')
    expect(formatRemaining(3_600_000)).toBe('1:00:00')
  })
  it('Heute/Morgen', () => {
    expect(
      formatTarget(at('2026-12-17T19:00:00'), at('2026-12-17T18:55:00'))
    ).toBe('Heute · 19:00 Uhr')
    expect(
      formatTarget(at('2026-12-18T00:00:00'), at('2026-12-17T23:45:00'))
    ).toBe('Morgen · 00:00 Uhr')
  })
  it('Sekundenwechsel', () => {
    expect(msToNextSecond(new Date(1_000_250))).toBe(750)
  })
})

describe('feste Beginnzeit', () => {
  it('parseClock', () => {
    expect(parseClock('19:15')).toEqual([19, 15])
    expect(parseClock('7:05')).toEqual([7, 5])
    expect(parseClock('24:00')).toBeNull()
    expect(parseClock('19:5')).toBeNull()
    expect(parseClock(null)).toBeNull()
  })
  it('heute, nach Ablauf + 2 Min. morgen', () => {
    expect(fixedTarget(at('2026-12-17T18:00:00'), 19, 15)).toEqual(
      at('2026-12-17T19:15:00')
    )
    expect(fixedTarget(at('2026-12-17T19:16:00'), 19, 15)).toEqual(
      at('2026-12-17T19:15:00')
    )
    expect(fixedTarget(at('2026-12-17T19:17:00'), 19, 15)).toEqual(
      at('2026-12-18T19:15:00')
    )
  })
  it('Countdown auch über 30 Minuten, Fortschritt gedeckelt', () => {
    const s = fixedState(at('2026-12-17T18:00:00'), at('2026-12-17T19:15:00'))
    expect(s.kind).toBe('countdown')
    if (s.kind === 'countdown') expect(s.progress).toBe(1)
    expect(
      fixedState(at('2026-12-17T19:15:30'), at('2026-12-17T19:15:00')).kind
    ).toBe('started')
  })
})

describe('Fortschritt nur über die letzten 5 Minuten', () => {
  it('voll bis 5 Minuten vorher, dann leerlaufend', () => {
    const early = startState(at('2026-12-17T18:40:00'))
    expect(early.kind === 'countdown' && early.progress).toBe(1)
    const late = startState(at('2026-12-17T18:59:00'))
    expect(late.kind === 'countdown' && late.progress).toBeCloseTo(0.2)
  })
})
