import { describe, expect, it } from 'vitest'
import { endTimerState, END_TIMER_MS } from './endTimer'

describe('endTimerState', () => {
  it('läuft 20 Sekunden', () => {
    expect(END_TIMER_MS).toBe(20_000)
    expect(endTimerState(1000, 1000)).toEqual({
      running: true,
      remainingMs: 20_000,
      progress: 1
    })
    expect(endTimerState(11_000, 1000).progress).toBe(0.5)
    expect(endTimerState(21_000, 1000)).toEqual({
      running: false,
      remainingMs: 0,
      progress: 0
    })
    expect(endTimerState(99_000, 1000).running).toBe(false)
  })
})
