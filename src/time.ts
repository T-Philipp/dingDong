/**
 * Zeitlogik ohne DOM, damit sie isoliert testbar ist.
 *
 * Die Uhrzeit selbst kommt vom Server (siehe clock.ts), die Zeitzone vom
 * Gerät: Zusammenkünfte beginnen überall zur vollen oder halben Stunde
 * Ortszeit. Sommer-/Winterzeit erledigt `Date`.
 */

export const MINUTE = 60_000

export interface StartOptions {
  /** Raster der Beginnzeiten in Minuten (30 = volle und halbe Stunde). */
  stepMin: number
  /** Ab so vielen Minuten vor Beginn wird der Countdown angezeigt. */
  leadMin: number
  /** So lange bleibt die Anzeige nach Beginn ausgeblendet. */
  holdMin: number
  /** Balken und Ring zeigen nur die letzten Minuten an (vorher voll). */
  progressMin: number
}

export const START_DEFAULTS: StartOptions = {
  stepMin: 30,
  leadMin: 30,
  holdMin: 2,
  progressMin: 5
}

/** Ab hier gilt die letzte Minute (dezente Hervorhebung). */
export const FINAL_MS = 60_000

export type StartState =
  | { kind: 'countdown'; target: Date; remainingMs: number; progress: number }
  | { kind: 'waiting'; target: Date; remainingMs: number }
  | { kind: 'started'; startedAt: Date }

/** Letzte Rasterzeit, die nicht nach `now` liegt. */
export function previousBoundary(now: Date, stepMin: number): Date {
  const d = new Date(now.getTime())
  d.setSeconds(0, 0)
  d.setMinutes(Math.floor(d.getMinutes() / stepMin) * stepMin)
  return d
}

/** Erste Rasterzeit, die echt nach `now` liegt. */
export function nextBoundary(now: Date, stepMin: number): Date {
  // In absoluter Zeit addieren: lokale Setter würden bei der Rückstellung
  // auf Winterzeit (03:00 → 02:00) eine Stunde überspringen.
  return new Date(previousBoundary(now, stepMin).getTime() + stepMin * MINUTE)
}

export function startState(
  now: Date,
  opts: StartOptions = START_DEFAULTS
): StartState {
  const prev = previousBoundary(now, opts.stepMin)
  if (now.getTime() - prev.getTime() < opts.holdMin * MINUTE) {
    return { kind: 'started', startedAt: prev }
  }
  const target = nextBoundary(now, opts.stepMin)
  const remainingMs = target.getTime() - now.getTime()
  const leadMs = opts.leadMin * MINUTE
  if (remainingMs > leadMs) return { kind: 'waiting', target, remainingMs }
  return {
    kind: 'countdown',
    target,
    remainingMs,
    progress: Math.min(1, remainingMs / (opts.progressMin * MINUTE))
  }
}

/**
 * Countdown auf eine feste Uhrzeit (z. B. Sonderzusammenkunft um 19:15).
 * Liegt die Zeit schon länger als `holdMin` zurück, gilt sie für morgen.
 */
export function fixedTarget(
  now: Date,
  hours: number,
  minutes: number,
  holdMin: number = START_DEFAULTS.holdMin
): Date {
  const t = new Date(now.getTime())
  t.setHours(hours, minutes, 0, 0)
  if (now.getTime() - t.getTime() >= holdMin * MINUTE)
    t.setDate(t.getDate() + 1)
  return t
}

export function fixedState(
  now: Date,
  target: Date,
  opts: StartOptions = START_DEFAULTS
): StartState {
  const remainingMs = target.getTime() - now.getTime()
  if (remainingMs <= 0) return { kind: 'started', startedAt: target }
  const progress = Math.min(1, remainingMs / (opts.progressMin * MINUTE))
  return { kind: 'countdown', target, remainingMs, progress }
}

/** „19:15“ → [19, 15]; alles andere → null. */
export function parseClock(
  value: string | null | undefined
): [number, number] | null {
  const m = /^([01]?\d|2[0-3]):([0-5]\d)$/.exec(value?.trim() ?? '')
  return m ? [Number(m[1]), Number(m[2])] : null
}

/** Restzeit als `mm:ss` bzw. `h:mm:ss`; angebrochene Sekunden zählen voll. */
export function formatRemaining(ms: number): string {
  const total = Math.max(0, Math.ceil(ms / 1000))
  const h = Math.floor(total / 3600)
  const m = Math.floor((total % 3600) / 60)
  const s = total % 60
  const mm = String(m).padStart(2, '0')
  const ss = String(s).padStart(2, '0')
  return h > 0 ? `${String(h)}:${mm}:${ss}` : `${mm}:${ss}`
}

/** „Heute · 19:00 Uhr“ bzw. „Morgen · 0:30 Uhr“. */
export function formatTarget(target: Date, now: Date): string {
  const time = target.toLocaleTimeString('de-DE', {
    hour: '2-digit',
    minute: '2-digit'
  })
  const sameDay = target.toDateString() === now.toDateString()
  return `${sameDay ? 'Heute' : 'Morgen'} · ${time} Uhr`
}

/** Millisekunden bis zum nächsten Sekundenwechsel (für sparsames Rendern). */
export function msToNextSecond(now: Date): number {
  return 1000 - (now.getTime() % 1000)
}
