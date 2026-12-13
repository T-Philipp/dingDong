/**
 * Zeiten-Liste für den Windows-Client (Online-Liste, z. B. als GitHub-Gist).
 *
 * Format: wöchentliche Termine mit `day`, einmalige mit `date`. Gespeichert wird
 * der Beginn der Zusammenkunft; den Gong spielt dingDong ein paar Minuten vorher.
 * Eine Verschiebung sind zwei Einträge: der alte Termin mit `skip` und der neue.
 */

export const WEEKDAYS = ['Mo', 'Di', 'Mi', 'Do', 'Fr', 'Sa', 'So'] as const
export type Weekday = (typeof WEEKDAYS)[number]

export interface Weekly {
  day: Weekday
  /** „19:00“ */
  start: string
}

/** Ein Termin an einem Tag: Datum „2027-04-20“, Beginn „19:00“. */
export interface Dated {
  date: string
  start: string
}

/** Verschoben (skip + add), fällt aus (nur skip) oder zusätzlich (nur add). */
export interface Change {
  skip: Dated | null
  add: Dated | null
  note: string
}

export interface Timetable {
  weekly: Weekly[]
  changes: Change[]
}

const TIME = /^([01]\d|2[0-3]):[0-5]\d(:[0-5]\d)?$/
const DATE = /^\d{4}-\d{2}-\d{2}$/

export function isTime(text: string): boolean {
  return TIME.test(text)
}

export function isDate(text: string): boolean {
  if (!DATE.test(text)) return false
  const [y, m, d] = text.split('-').map(Number) as [number, number, number]
  const date = new Date(Date.UTC(y, m - 1, d))
  return date.getUTCMonth() === m - 1 && date.getUTCDate() === d
}

/** „19:00:00“ → „19:00“ (Sekunden braucht niemand im Formular). */
function shortTime(text: string): string {
  return text.slice(0, 5)
}

function text(value: unknown): string {
  return typeof value === 'string' ? value.trim() : ''
}

/**
 * Liest eine Liste. Unbekannte oder kaputte Einträge werden übersprungen,
 * genau wie im Windows-Client.
 */
export function parseTimetable(json: string): Timetable {
  const data: unknown = JSON.parse(json)
  if (!Array.isArray(data)) throw new Error('Die Liste muss mit [ beginnen')
  const weekly: Weekly[] = []
  const skips: Change[] = []
  const adds: Change[] = []
  for (const entry of data as unknown[]) {
    if (typeof entry !== 'object' || entry === null) continue
    const e = entry as Record<string, unknown>
    const start = text(e.start)
    if (!isTime(start)) continue
    const day = WEEKDAYS.find(
      (d) => d.toLowerCase() === text(e.day).toLowerCase()
    )
    if (day) {
      weekly.push({ day, start: shortTime(start) })
      continue
    }
    const date = text(e.date)
    if (!isDate(date)) continue
    const dated = { date, start: shortTime(start) }
    const note = text(e.note)
    if (e.skip === true) skips.push({ skip: dated, add: null, note })
    else adds.push({ skip: null, add: dated, note })
  }
  return { weekly, changes: pairMoves(skips, adds) }
}

/** Ausfall und Zusatztermin mit gleichem Anlass, höchstens 7 Tage auseinander → Verschiebung. */
function pairMoves(skips: Change[], adds: Change[]): Change[] {
  const free = [...adds]
  const changes = skips.map((skip) => {
    const i = free.findIndex(
      (add) =>
        skip.note !== '' &&
        add.note === skip.note &&
        Math.abs(daysBetween(skip.skip!.date, add.add!.date)) <= 7
    )
    if (i < 0) return skip
    const [add] = free.splice(i, 1)
    return { skip: skip.skip, add: add!.add, note: skip.note }
  })
  return [...changes, ...free].sort((a, b) =>
    firstDate(a).localeCompare(firstDate(b))
  )
}

function daysBetween(a: string, b: string): number {
  return (Date.parse(b) - Date.parse(a)) / 86_400_000
}

function firstDate(c: Change): string {
  const dates = [c.skip?.date, c.add?.date].filter((d): d is string => !!d)
  return dates.sort()[0] ?? ''
}

/** Letzter betroffener Tag; danach ist die Ausnahme erledigt. */
export function lastDate(c: Change): string {
  const dates = [c.skip?.date, c.add?.date].filter((d): d is string => !!d)
  return dates.sort().at(-1) ?? ''
}

/** Fehler in einem Eintrag, oder null, wenn alles passt. */
export function changeError(c: Change): string | null {
  for (const d of [c.skip, c.add]) {
    if (d && !d.date) return 'Datum fehlt'
    if (d && !isDate(d.date)) return 'Datum gibt es nicht'
    if (d && !isTime(d.start)) return 'Uhrzeit fehlt'
  }
  if (!c.skip && !c.add) return 'Leer'
  return null
}

/**
 * Anlass ohne Zeichen, die den kleinen JSON-Leser im Windows-Client stören
 * könnten (Klammern, Anführungszeichen, Backslash), höchstens 40 Zeichen.
 */
export function cleanNote(note: string): string {
  return note
    .replace(/[{}"\\]/g, '')
    .trim()
    .slice(0, 40)
}

/** Die JSON für den Gist: ein Eintrag pro Zeile, gut lesbar und von Hand änderbar. */
export function toJson(table: Timetable): string {
  const lines: string[] = []
  for (const w of table.weekly) {
    if (isTime(w.start)) {
      lines.push(JSON.stringify({ day: w.day, start: w.start }))
    }
  }
  for (const c of table.changes) {
    if (changeError(c)) continue
    const clean = cleanNote(c.note)
    const note = clean ? { note: clean } : {}
    if (c.add) lines.push(JSON.stringify({ ...c.add, ...note }))
    if (c.skip) lines.push(JSON.stringify({ ...c.skip, skip: true, ...note }))
  }
  const body = lines.map(
    (l) => '  ' + l.replaceAll('":', '": ').replaceAll(',"', ', "')
  )
  return '[\n' + body.join(',\n') + '\n]\n'
}

/**
 * Adresse, unter der eine Gist-Datei immer in der neuesten Fassung zu haben ist.
 * Gist-Seite und „Raw“-Knopf (mit fester Fassung) werden umgeschrieben.
 */
export function latestGistUrl(url: string): string {
  const trimmed = url.trim()
  // Anker (#file-zeiten-json) und Parameter gehören bei Gists nicht zur Datei.
  const u = /^https:\/\/gist\.(github|githubusercontent)\.com\//i.test(trimmed)
    ? trimmed.split(/[#?]/)[0]!
    : trimmed
  const page = u.match(
    /^https:\/\/gist\.github\.com\/([^/]+)\/([0-9a-f]+)(\/raw)?\/?$/i
  )
  if (page)
    return `https://gist.githubusercontent.com/${page[1]}/${page[2]}/raw`
  const raw = u.match(
    /^https:\/\/gist\.githubusercontent\.com\/([^/]+)\/([^/]+)\/raw\/[0-9a-f]{40}\/(.+)$/i
  )
  if (raw)
    return `https://gist.githubusercontent.com/${raw[1]}/${raw[2]}/raw/${raw[3]}`
  return u
}
