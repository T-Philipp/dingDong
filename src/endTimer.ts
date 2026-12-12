/** Dauer der Vorwarnung, bevor der Host die Zusammenkunft beendet. */
export const END_TIMER_MS = 20_000

export interface EndTimerState {
  running: boolean
  remainingMs: number
  /** 1 = gerade gestartet, 0 = abgelaufen */
  progress: number
}

export function endTimerState(
  nowMs: number,
  startedAtMs: number,
  durationMs: number = END_TIMER_MS
): EndTimerState {
  const remainingMs = Math.max(0, startedAtMs + durationMs - nowMs)
  return {
    running: remainingMs > 0,
    remainingMs,
    progress: remainingMs / durationMs
  }
}
