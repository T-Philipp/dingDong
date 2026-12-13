/**
 * Zeiten-Baukasten: Online-Liste für den Windows-Client zusammenklicken.
 *
 * Alles passiert im Browser. Der Entwurf liegt im localStorage, damit er nach
 * dem Abstecher zu GitHub noch da ist.
 */
import './baukasten.css'
import {
  WEEKDAYS,
  changeError,
  isDate,
  lastDate,
  latestGistUrl,
  parseTimetable,
  toJson,
  type Change,
  type Dated,
  type Timetable,
  type Weekday
} from './timetable'

const STORAGE_KEY = 'dingdong.baukasten.v1'
const NOTES = ['Dienstwoche', 'Kongress', 'Kreiskongress', 'Gedächtnismahl']

type Kind = 'moved' | 'skip' | 'add'

function el<T extends HTMLElement = HTMLElement>(id: string): T {
  const node = document.getElementById(id)
  if (!node) throw new Error(`Element #${id} fehlt`)
  return node as T
}

/** Kleines Element mit Attributen und Kindern. */
function h<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  props: Partial<HTMLElementTagNameMap[K]> = {},
  ...children: (Node | string)[]
): HTMLElementTagNameMap[K] {
  const node = Object.assign(document.createElement(tag), props)
  node.append(...children)
  return node
}

/** „1 Termin“, „2 Termine“ */
function count(n: number, one: string, many: string): string {
  return `${n} ${n === 1 ? one : many}`
}

function today(): string {
  const d = new Date()
  const pad = (n: number) => String(n).padStart(2, '0')
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`
}

function load(): Timetable {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY)
    if (raw) return parseTimetable(raw)
  } catch {
    // kaputter oder gesperrter Speicher: leer anfangen
  }
  return { weekly: [{ day: 'Do', start: '19:00' }], changes: [] }
}

let table = load()

function save(): void {
  try {
    window.localStorage.setItem(STORAGE_KEY, toJson(table))
  } catch {
    // ohne Speicher geht es auch, nur ohne Entwurf
  }
}

function kindOf(c: Change): Kind {
  if (c.skip && c.add) return 'moved'
  return c.skip ? 'skip' : 'add'
}

const pad = (n: number) => String(n).padStart(2, '0')

/** Auswahlliste; `value` wird vorausgewählt (oder der Platzhalter, wenn leer). */
function choice(
  label: string,
  options: [string, string][],
  value: string,
  placeholder?: string
) {
  const select = h('select')
  select.setAttribute('aria-label', label)
  if (placeholder)
    select.append(h('option', { value: '', textContent: placeholder }))
  for (const [v, text] of options) {
    select.append(
      h('option', { value: v, textContent: text, selected: v === value })
    )
  }
  return select
}

/** Uhrzeit als zwei Listen: Stunde und Minute (5-Minuten-Schritte). */
function timeFields(start: string, onChange: (value: string) => void) {
  const [hh = '19', mm = '00'] = start.split(':')
  const hours = Array.from({ length: 24 }, (_, i): [string, string] => [
    pad(i),
    pad(i)
  ])
  const minutes = Array.from({ length: 12 }, (_, i): [string, string] => [
    pad(i * 5),
    pad(i * 5)
  ])
  if (!minutes.some(([m]) => m === mm)) minutes.push([mm, mm])
  const hour = choice('Stunde', hours, hh)
  const minute = choice('Minute', minutes, mm)
  const changed = () => onChange(`${hour.value}:${minute.value}`)
  hour.addEventListener('change', changed)
  minute.addEventListener('change', changed)
  return h('span', { className: 'time' }, hour, ':', minute)
}

/** Datum als drei Listen (Tag, Monat, Jahr) plus Wochentag zur Kontrolle. */
function dateFields(date: string, onChange: (value: string) => void) {
  const [yy = '', mm = '', dd = ''] = date ? date.split('-') : []
  const thisYear = new Date().getFullYear()
  const years = [thisYear, thisYear + 1, thisYear + 2].map(String)
  if (yy && !years.includes(yy)) years.unshift(yy)
  const monthName = new Intl.DateTimeFormat(undefined, { month: 'long' })
  const day = choice(
    'Tag',
    Array.from({ length: 31 }, (_, i): [string, string] => [
      pad(i + 1),
      `${i + 1}.`
    ]),
    dd,
    'Tag'
  )
  const month = choice(
    'Monat',
    Array.from({ length: 12 }, (_, i): [string, string] => [
      pad(i + 1),
      monthName.format(new Date(2000, i, 1))
    ]),
    mm,
    'Monat'
  )
  const year = choice(
    'Jahr',
    years.map((y): [string, string] => [y, y]),
    yy,
    'Jahr'
  )
  const weekday = h('span', { className: 'weekday' })
  const show = (value: string) => {
    weekday.textContent = isDate(value)
      ? new Date(`${value}T12:00:00`).toLocaleDateString(undefined, {
          weekday: 'short'
        })
      : ''
  }
  const changed = () => {
    const value =
      day.value && month.value && year.value
        ? `${year.value}-${month.value}-${day.value}`
        : ''
    show(value)
    onChange(value)
  }
  for (const select of [day, month, year])
    select.addEventListener('change', changed)
  show(date)
  return h('span', { className: 'date' }, weekday, day, month, year)
}

/** Datum und Uhrzeit nebeneinander, z. B. „Statt [Datum] [Zeit]“. */
function datedFields(label: string, d: Dated, onChange: () => void) {
  const date = dateFields(d.date, (value) => {
    d.date = value
    onChange()
  })
  const time = timeFields(d.start, (value) => {
    d.start = value
    onChange()
  })
  return h(
    'div',
    { className: 'dated' },
    h('span', { className: 'label', textContent: label }),
    date,
    time
  )
}

function removeButton(onClick: () => void) {
  const button = h('button', {
    type: 'button',
    className: 'remove',
    textContent: '✕',
    title: 'Entfernen'
  })
  button.setAttribute('aria-label', 'Entfernen')
  button.addEventListener('click', onClick)
  return button
}

function renderWeekly(): void {
  const list = el('weekly')
  list.replaceChildren(
    ...table.weekly.map((w, i) => {
      const day = h('select', { 'aria-label': 'Wochentag' } as object)
      for (const d of WEEKDAYS) {
        day.append(
          h('option', { value: d, textContent: d, selected: d === w.day })
        )
      }
      day.addEventListener('change', () => {
        w.day = day.value as Weekday
        update()
      })
      const time = timeFields(w.start, (value) => {
        w.start = value
        update()
      })
      const remove = removeButton(() => {
        table.weekly.splice(i, 1)
        render()
      })
      return h('div', { className: 'entry' }, day, time, remove)
    })
  )
}

function renderChanges(): void {
  const list = el('changes')
  const now = today()
  list.replaceChildren(
    ...table.changes.map((c, i) => {
      const kind = h('select')
      const kinds: [Kind, string][] = [
        ['moved', 'Verschoben'],
        ['skip', 'Fällt aus'],
        ['add', 'Zusätzlich']
      ]
      for (const [value, label] of kinds) {
        kind.append(
          h('option', {
            value,
            textContent: label,
            selected: value === kindOf(c)
          })
        )
      }
      kind.addEventListener('change', () => {
        const blank = (): Dated => ({ date: '', start: '19:00' })
        const k = kind.value as Kind
        c.skip = k === 'add' ? null : (c.skip ?? blank())
        c.add = k === 'skip' ? null : (c.add ?? blank())
        render()
      })
      const fields: HTMLElement[] = []
      if (c.skip) {
        fields.push(datedFields(c.add ? 'Statt' : 'Am', c.skip, update))
      }
      if (c.add) fields.push(datedFields(c.skip ? 'Neu' : 'Am', c.add, update))
      const note = h('input', {
        className: 'grow',
        value: c.note,
        placeholder: 'Anlass, z. B. Dienstwoche'
      })
      note.setAttribute('list', 'notes')
      note.addEventListener('input', () => {
        c.note = note.value
        update()
      })
      const entry = h('div', { className: 'entry' }, kind, ...fields, note)
      const error = changeError(c)
      if (error)
        entry.append(h('span', { className: 'error', textContent: error }))
      if (!error && lastDate(c) < now) {
        entry.classList.add('past')
        entry.append(h('span', { className: 'badge', textContent: 'vorbei' }))
      }
      entry.append(
        removeButton(() => {
          table.changes.splice(i, 1)
          render()
        })
      )
      return entry
    })
  )
  el('drop-past').hidden = !table.changes.some(
    (c) => !changeError(c) && lastDate(c) < now
  )
}

/** Ergebnis neu schreiben und Entwurf speichern (ohne die Felder neu aufzubauen). */
function update(): void {
  el('json').textContent = toJson(table)
  el('copy-status').textContent = ''
  save()
  const list = el('changes')
  table.changes.forEach((c, i) => {
    const entry = list.children[i]
    const old = entry?.querySelector('.error')
    const error = changeError(c)
    if (old && !error) old.remove()
    if (!old && error && entry) {
      entry.insertBefore(
        h('span', { className: 'error', textContent: error }),
        entry.lastChild
      )
    }
    if (old && error) old.textContent = error
  })
}

function render(): void {
  renderWeekly()
  renderChanges()
  update()
}

el('add-weekly').addEventListener('click', () => {
  const last = table.weekly.at(-1)
  const next = last
    ? WEEKDAYS[(WEEKDAYS.indexOf(last.day) + 2) % 7]!
    : ('Do' as Weekday)
  table.weekly.push({ day: next, start: last?.start ?? '19:00' })
  render()
})

el('add-change').addEventListener('click', () => {
  table.changes.push({
    skip: { date: '', start: table.weekly[0]?.start ?? '19:00' },
    add: { date: '', start: '19:00' },
    note: 'Dienstwoche'
  })
  render()
})

el('drop-past').addEventListener('click', () => {
  const now = today()
  table.changes = table.changes.filter(
    (c) => changeError(c) !== null || lastDate(c) >= now
  )
  render()
})

el('load').addEventListener('submit', async (event) => {
  event.preventDefault()
  const status = el('load-status')
  const url = latestGistUrl(el<HTMLInputElement>('load-url').value)
  if (!url) return
  status.textContent = 'Lade …'
  try {
    const response = await fetch(url, { cache: 'no-store' })
    if (!response.ok) throw new Error(`Antwort ${response.status}`)
    table = parseTimetable(await response.text())
    render()
    status.textContent = `Geladen: ${count(table.weekly.length, 'Termin', 'Termine')} pro Woche, ${count(table.changes.length, 'Ausnahme', 'Ausnahmen')}.`
  } catch (error) {
    const reason = error instanceof Error ? error.message : String(error)
    status.textContent = `Laden hat nicht geklappt (${reason}). Für Gists bitte die Adresse der Gist-Seite verwenden.`
  }
})

el('copy').addEventListener('click', async () => {
  const status = el('copy-status')
  try {
    await navigator.clipboard.writeText(toJson(table))
    status.textContent = 'Kopiert.'
  } catch {
    const range = document.createRange()
    range.selectNodeContents(el('json'))
    window.getSelection()?.removeAllRanges()
    window.getSelection()?.addRange(range)
    status.textContent = 'Markiert, bitte mit Strg+C kopieren.'
  }
})

el('download').addEventListener('click', () => {
  const blob = new Blob([toJson(table)], { type: 'application/json' })
  const link = h('a', {
    href: URL.createObjectURL(blob),
    download: 'zeiten.json'
  })
  link.click()
  URL.revokeObjectURL(link.href)
})

document.body.append(
  h('datalist', { id: 'notes' }, ...NOTES.map((n) => h('option', { value: n })))
)
render()
