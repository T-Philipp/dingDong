/**
 * Serverzeit statt PC-Uhr: Die Vercel-Server stellen ihre Uhren per NTP,
 * die PC-Uhr des Hosts kann dagegen falsch gehen. Wir messen wie NTP den
 * Versatz und rechnen die halbe Laufzeit heraus; von mehreren Messungen
 * zählt die mit der kürzesten Laufzeit.
 */

export interface Sample {
  /** Gerätezeit beim Absenden */
  t0: number
  /** Serverzeit in der Antwort */
  server: number
  /** Gerätezeit beim Empfang */
  t1: number
}

export interface Estimate {
  offsetMs: number
  rttMs: number
}

export function estimateOffset(samples: readonly Sample[]): Estimate | null {
  let best: Estimate | null = null
  for (const { t0, server, t1 } of samples) {
    const rttMs = t1 - t0
    if (!Number.isFinite(server) || rttMs < 0) continue
    if (!best || rttMs < best.rttMs) {
      best = { offsetMs: server - (t0 + t1) / 2, rttMs }
    }
  }
  return best
}

export type ClockSource = 'server' | 'device'

export interface ClockStatus {
  source: ClockSource
  offsetMs: number
  rttMs: number | null
}

let status: ClockStatus = { source: 'device', offsetMs: 0, rttMs: null }

/** Aktuelle Zeit nach bester verfügbarer Quelle. */
export function now(): Date {
  return new Date(Date.now() + status.offsetMs)
}

export function clockStatus(): Readonly<ClockStatus> {
  return status
}

async function sample(url: string): Promise<Sample | null> {
  try {
    const t0 = Date.now()
    const res = await fetch(url, { cache: 'no-store' })
    const t1 = Date.now()
    if (!res.ok) return null
    const body = (await res.json()) as { now?: unknown }
    return typeof body.now === 'number' ? { t0, server: body.now, t1 } : null
  } catch {
    return null
  }
}

/** Misst mehrfach und übernimmt das Ergebnis; ohne Server bleibt die PC-Uhr. */
export async function syncClock(
  url = '/api/now',
  count = 4
): Promise<ClockStatus> {
  const samples: Sample[] = []
  for (let i = 0; i < count; i++) {
    const s = await sample(url)
    if (s) samples.push(s)
  }
  const est = estimateOffset(samples)
  status = est
    ? { source: 'server', offsetMs: est.offsetMs, rttMs: est.rttMs }
    : { source: 'device', offsetMs: 0, rttMs: null }
  return status
}
