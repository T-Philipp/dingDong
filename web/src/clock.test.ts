import { describe, expect, it } from 'vitest'
import { estimateOffset } from './clock'

describe('estimateOffset', () => {
  it('rechnet die halbe Laufzeit heraus', () => {
    // Gerät geht 5 s nach: Server 105_050, Mitte der Messung 100_050
    expect(
      estimateOffset([{ t0: 100_000, server: 105_050, t1: 100_100 }])
    ).toEqual({
      offsetMs: 5000,
      rttMs: 100
    })
  })
  it('nimmt die Messung mit der kürzesten Laufzeit', () => {
    const est = estimateOffset([
      { t0: 0, server: 3_000, t1: 800 },
      { t0: 1_000, server: 3_520, t1: 1_040 },
      { t0: 2_000, server: 4_700, t1: 2_400 }
    ])
    expect(est).toEqual({ offsetMs: 2_500, rttMs: 40 })
  })
  it('ignoriert unbrauchbare Messungen', () => {
    expect(estimateOffset([])).toBeNull()
    expect(estimateOffset([{ t0: 10, server: Number.NaN, t1: 20 }])).toBeNull()
    expect(estimateOffset([{ t0: 20, server: 5, t1: 10 }])).toBeNull()
  })
})
