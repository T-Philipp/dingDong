import { describe, expect, it } from 'vitest'
import {
  changeError,
  cleanNote,
  isDate,
  lastDate,
  latestGistUrl,
  parseTimetable,
  toJson,
  type Timetable
} from './timetable'
import saal from '../public/zus-zeiten.json?raw'

const dienstwoche: Timetable = {
  weekly: [
    { day: 'Do', start: '19:00' },
    { day: 'Sa', start: '16:00' }
  ],
  changes: [
    {
      skip: { date: '2027-04-22', start: '19:00' },
      add: { date: '2027-04-20', start: '19:00' },
      note: 'Dienstwoche'
    }
  ]
}

describe('Zeiten-Liste', () => {
  it('liest die Liste von dingdong.tavra.de', () => {
    expect(parseTimetable(saal)).toEqual(dienstwoche)
  })

  it('schreibt und liest dieselbe Liste', () => {
    expect(parseTimetable(toJson(dienstwoche))).toEqual(dienstwoche)
  })

  it('schreibt einen Eintrag pro Zeile', () => {
    expect(toJson(dienstwoche)).toBe(
      '[\n' +
        '  {"day": "Do", "start": "19:00"},\n' +
        '  {"day": "Sa", "start": "16:00"},\n' +
        '  {"date": "2027-04-20", "start": "19:00", "note": "Dienstwoche"},\n' +
        '  {"date": "2027-04-22", "start": "19:00", "skip": true, "note": "Dienstwoche"}\n' +
        ']\n'
    )
  })

  it('überspringt kaputte Einträge', () => {
    const json =
      '[{"day":"Xx","start":"19:00"},{"day":"Do","start":"25:00"},' +
      '{"day":"so","start":"09:30:00"},{"date":"2027-02-30","start":"10:00"},7]'
    expect(parseTimetable(json)).toEqual({
      weekly: [{ day: 'So', start: '09:30' }],
      changes: []
    })
    expect(() => parseTimetable('{}')).toThrow()
  })

  it('paart Ausfall und Zusatztermin nur mit gleichem Anlass', () => {
    const json =
      '[{"date":"2027-05-01","start":"10:00","skip":true},' +
      '{"date":"2027-05-03","start":"19:00"}]'
    expect(parseTimetable(json).changes).toHaveLength(2)
  })

  it('prüft Ausnahmen', () => {
    const change = dienstwoche.changes[0]!
    expect(changeError(change)).toBeNull()
    expect(lastDate(change)).toBe('2027-04-22')
    expect(changeError({ ...change, add: { date: '', start: '19:00' } })).toBe(
      'Datum fehlt'
    )
    expect(changeError({ skip: null, add: null, note: '' })).toBe('Leer')
    expect(isDate('2028-02-29')).toBe(true)
    expect(isDate('2027-02-29')).toBe(false)
  })

  it('Gist-Adressen zeigen auf die neueste Fassung', () => {
    expect(latestGistUrl('https://gist.github.com/anna/abc123')).toBe(
      'https://gist.githubusercontent.com/anna/abc123/raw'
    )
    const sha = '0123456789abcdef0123456789abcdef01234567'
    expect(
      latestGistUrl(
        `https://gist.githubusercontent.com/anna/abc123/raw/${sha}/zeiten.json`
      )
    ).toBe('https://gist.githubusercontent.com/anna/abc123/raw/zeiten.json')
    expect(
      latestGistUrl('https://gist.github.com/anna/abc123#file-zeiten-json')
    ).toBe('https://gist.githubusercontent.com/anna/abc123/raw')
    expect(latestGistUrl(' https://example.org/x.json ')).toBe(
      'https://example.org/x.json'
    )
  })

  it('entschärft den Anlass', () => {
    expect(cleanNote(' Kongress "Gott" {x}\\ ')).toBe('Kongress Gott x')
    expect(cleanNote('a'.repeat(60))).toHaveLength(40)
  })
})
