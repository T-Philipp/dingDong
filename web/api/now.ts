/** Serverzeit in Millisekunden für den Zeitabgleich der Countdown-Seite. */
export function GET(): Response {
  return Response.json(
    { now: Date.now() },
    { headers: { 'Cache-Control': 'no-store' } }
  )
}
