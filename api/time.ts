/**
 * Zeit-API für die Pico-Variante (CircuitPython hat keine Zeitzonen-Daten).
 * Liefert dasselbe JSON wie der frühere Express-Server unter /time, jetzt als
 * abhängigkeitsfreie Vercel-Funktion.
 */

const TZ = 'Europe/Berlin'

function part(date: Date, options: Intl.DateTimeFormatOptions): string {
  return date.toLocaleString('de-DE', { timeZone: TZ, ...options })
}

export function GET(): Response {
  const now = new Date()
  const n = (options: Intl.DateTimeFormatOptions) =>
    parseInt(part(now, options), 10)

  const body = {
    dateTime: part(now, {}),
    date: part(now, { day: '2-digit', month: 'short', year: 'numeric' }),
    day: part(now, { weekday: 'short' }),
    time: part(now, { timeStyle: 'medium' }),
    timeTuple: {
      year: n({ year: 'numeric' }),
      month: n({ month: 'numeric' }),
      day: n({ day: '2-digit' }),
      hour: n({ hour: 'numeric', hourCycle: 'h23' }),
      minute: n({ minute: 'numeric' }),
      second: n({ second: 'numeric' }),
      // Wie bisher: Wochentag nach UTC (0 = Sonntag).
      weekday: now.getDay()
    }
  }

  return Response.json(body, {
    headers: {
      'Access-Control-Allow-Origin': '*',
      'Cache-Control': 'no-store'
    }
  })
}
