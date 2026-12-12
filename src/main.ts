import '@fontsource-variable/inter'
import '@fontsource/space-grotesk/300.css'
import '@fontsource-variable/fraunces'
import '@fontsource-variable/jetbrains-mono'
import './style.css'

import {
  FINAL_MS,
  fixedState,
  fixedTarget,
  formatRemaining,
  formatTarget,
  msToNextSecond,
  parseClock,
  startState
} from './time'
import {
  ACCENTS,
  BACKGROUNDS,
  CARD_STYLES,
  FONTS,
  applyQuery,
  loadSettings,
  saveSettings,
  toQuery,
  type Settings
} from './settings'
import { ACCENT_DEFS, BACKGROUND_DEFS, CARD_DEFS, FONT_DEFS } from './themes'
import { endTimerState } from './endTimer'
import { clockStatus, now, syncClock } from './clock'

function el<T extends HTMLElement | SVGElement = HTMLElement>(id: string): T {
  const node = document.getElementById(id)
  if (!node) throw new Error(`Element #${id} fehlt`)
  return node as T
}

const store = (() => {
  try {
    return window.localStorage
  } catch {
    return undefined
  }
})()

const ui = {
  root: document.documentElement,
  body: document.body,
  bg: document.querySelector<HTMLElement>('.bg') ?? document.body,
  start: el('start'),
  startEyebrow: el('start-eyebrow'),
  startDigits: el('start-digits'),
  startBar: el('start-bar'),
  startRing: el<SVGCircleElement>('start-ring'),
  end: el('end'),
  endDigits: el('end-digits'),
  endRing: el<SVGCircleElement>('end-ring'),
  controls: document.querySelector<HTMLElement>('.controls') ?? el('menu'),
  menu: el('menu'),
  menuBtn: el<HTMLButtonElement>('menu-btn'),
  fsBtn: el<HTMLButtonElement>('fs-btn'),
  lights: el<HTMLInputElement>('opt-lights'),
  startAuto: el<HTMLButtonElement>('start-auto'),
  startTime: el<HTMLInputElement>('start-time'),
  endBtn: el<HTMLButtonElement>('end-btn'),
  startBtn: el<HTMLButtonElement>('start-btn'),
  shareBtn: el<HTMLButtonElement>('share-btn'),
  clockStatus: el('clock-status')
}

/* ---------------- Zustand ---------------- */

type View = 'start' | 'end'

const query = new URLSearchParams(window.location.search)
let settings: Settings = applyQuery(loadSettings(store), query)
saveSettings(store, settings)

let view: View = 'start'
let endStartedAt: number | null = null
/** Feste Beginnzeit [h, m]; bewusst nicht gespeichert, damit sie nächste Woche nicht stört. */
let fixedClock: [number, number] | null = parseClock(query.get('start'))

/* ---------------- Einstellungen anwenden ---------------- */

let shownBackground: string | null | undefined

function applyBackground(): void {
  const url = BACKGROUND_DEFS[settings.background].url
  if (url === shownBackground) return
  shownBackground = url
  if (!url) {
    ui.root.style.setProperty('--bg-image', 'none')
    ui.bg.classList.add('is-loaded')
    return
  }
  // Erst dekodieren, dann zeigen: kein halb geladenes Bild, kein Aufblitzen.
  const img = new Image()
  img.src = url
  img
    .decode()
    .catch(() => undefined)
    .finally(() => {
      if (shownBackground !== url) return
      ui.root.style.setProperty('--bg-image', `url("${url}")`)
      ui.bg.classList.add('is-loaded')
    })
}

function applySettings(): void {
  const { root } = ui
  root.dataset.bg = settings.background
  root.dataset.card = settings.card
  root.dataset.lights = settings.lights ? 'on' : 'off'
  const accent = ACCENT_DEFS[settings.accent]
  root.style.setProperty('--a1', accent.a1)
  root.style.setProperty('--a2', accent.a2)
  const font = FONT_DEFS[settings.font]
  root.style.setProperty('--display', font.display)
  root.style.setProperty('--display-weight', String(font.displayWeight))
  root.style.setProperty('--tracking', font.tracking)
  root.style.setProperty('--text', font.text)
  applyBackground()
  ui.lights.checked = settings.lights
  for (const chip of ui.menu.querySelectorAll<HTMLButtonElement>(
    '.chip[data-key]'
  )) {
    const key = chip.dataset.key as keyof Settings
    chip.setAttribute(
      'aria-checked',
      String(settings[key] === chip.dataset.value)
    )
  }
}

function update(patch: Partial<Settings>): void {
  settings = { ...settings, ...patch }
  saveSettings(store, settings)
  applySettings()
}

/* ---------------- Menü aufbauen ---------------- */

type ChipKey = 'background' | 'card' | 'accent' | 'font'

function buildChips<K extends ChipKey>(
  key: K,
  groupId: string,
  values: readonly Settings[K][],
  label: (v: Settings[K]) => string,
  swatch?: (v: Settings[K]) => [string, string]
): void {
  const group = el(groupId)
  group.setAttribute('role', 'radiogroup')
  group.setAttribute('aria-labelledby', `${groupId}-label`)
  group.querySelector('.menu__label')?.setAttribute('id', `${groupId}-label`)
  for (const value of values) {
    const chip = document.createElement('button')
    chip.type = 'button'
    chip.className = 'chip'
    chip.setAttribute('role', 'radio')
    chip.dataset.key = key
    chip.dataset.value = value
    if (swatch) {
      const [a, b] = swatch(value)
      const dot = document.createElement('span')
      dot.className = 'chip__swatch'
      dot.style.background = `linear-gradient(135deg, ${a}, ${b})`
      chip.append(dot)
    }
    chip.append(label(value))
    chip.addEventListener('click', () => {
      update({ [key]: value } as Partial<Settings>)
    })
    group.append(chip)
  }
}

buildChips(
  'background',
  'opt-background',
  BACKGROUNDS,
  (v) => BACKGROUND_DEFS[v].label
)
buildChips('card', 'opt-card', CARD_STYLES, (v) => CARD_DEFS[v].label)
buildChips('font', 'opt-font', FONTS, (v) => FONT_DEFS[v].label)
buildChips(
  'accent',
  'opt-accent',
  ACCENTS,
  (v) => ACCENT_DEFS[v].label,
  (v) => [ACCENT_DEFS[v].a1, ACCENT_DEFS[v].a2]
)
ui.lights.addEventListener('change', () => {
  update({ lights: ui.lights.checked })
})

/* Beginnzeit: automatisch oder fest */

const pad2 = (n: number): string => String(n).padStart(2, '0')

function applyStartChoice(): void {
  ui.startAuto.setAttribute('aria-pressed', String(fixedClock === null))
  ui.startTime.classList.toggle('is-set', fixedClock !== null)
  ui.startTime.value = fixedClock
    ? `${pad2(fixedClock[0])}:${pad2(fixedClock[1])}`
    : ''
}

ui.startAuto.addEventListener('click', () => {
  fixedClock = null
  applyStartChoice()
  render()
})
ui.startTime.addEventListener('change', () => {
  fixedClock = parseClock(ui.startTime.value)
  applyStartChoice()
  render()
})

/* Menü öffnen/schließen */

const isMenuOpen = (): boolean => !ui.menu.hasAttribute('hidden')

function setMenu(open: boolean): void {
  ui.menu.toggleAttribute('hidden', !open)
  ui.menuBtn.setAttribute('aria-expanded', String(open))
  ui.controls.classList.toggle('is-open', open)
  if (open) renderClockStatus()
}

ui.menuBtn.addEventListener('click', () => {
  setMenu(!isMenuOpen())
})
document.addEventListener('pointerdown', (e) => {
  if (isMenuOpen() && !ui.controls.contains(e.target as Node)) setMenu(false)
})

/* Ansichten wechseln */

let switchTimer: number | undefined
function switchView(next: View): void {
  ui.body.classList.add('switching')
  window.clearTimeout(switchTimer)
  switchTimer = window.setTimeout(() => {
    ui.body.classList.remove('switching')
  }, 1500)
  view = next
  endStartedAt = next === 'end' ? now().getTime() : null
  setMenu(false)
  render()
}

ui.endBtn.addEventListener('click', () => {
  switchView('end')
})
ui.startBtn.addEventListener('click', () => {
  switchView('start')
})

/* Link teilen */

const shareLabel = ui.shareBtn.textContent
ui.shareBtn.addEventListener('click', () => {
  const params = toQuery(settings)
  if (fixedClock) params.set('start', ui.startTime.value)
  const link = `${window.location.origin}/?${params.toString()}`
  navigator.clipboard
    .writeText(link)
    .then(() => {
      ui.shareBtn.textContent = 'Link kopiert ✓'
    })
    .catch(() => {
      ui.shareBtn.textContent = link
    })
    .finally(() => {
      window.setTimeout(() => {
        ui.shareBtn.textContent = shareLabel
      }, 2500)
    })
})

/* ---------------- Vollbild ---------------- */

function toggleFullscreen(): void {
  setMenu(false)
  if (document.fullscreenElement) {
    document.exitFullscreen().catch(() => undefined)
    return
  }
  ui.root.requestFullscreen().catch(() => {
    // Vollbild abgelehnt (z. B. eingebettet): Seite funktioniert trotzdem.
  })
}
ui.fsBtn.addEventListener('click', toggleFullscreen)

/* ---------------- Tastenkürzel ----------------
 * Wichtig für Zoom: So muss das Menü während der Bildschirmfreigabe nicht
 * geöffnet werden, die Teilnehmer sehen nichts davon.
 */

document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && isMenuOpen()) {
    setMenu(false)
    ui.menuBtn.focus()
    return
  }
  if (e.ctrlKey || e.metaKey || e.altKey || e.repeat) return
  if (e.target instanceof HTMLInputElement) return
  switch (e.key.toLowerCase()) {
    case 'f':
      toggleFullscreen()
      break
    case 'e':
      switchView('end')
      break
    case 's':
      switchView('start')
      break
  }
})

/* ---------------- Bedienelemente bei Ruhe ausblenden ---------------- */

let idleTimer: number | undefined
function wake(): void {
  ui.body.classList.remove('idle')
  window.clearTimeout(idleTimer)
  idleTimer = window.setTimeout(() => {
    ui.body.classList.add('idle')
  }, 2500)
}
for (const type of ['pointermove', 'pointerdown'] as const) {
  window.addEventListener(type, wake, { passive: true })
}

/* ---------------- Bildschirm wach halten ---------------- */

let wakeLock: WakeLockSentinel | null = null
async function keepAwake(): Promise<void> {
  if (document.visibilityState !== 'visible' || wakeLock) return
  try {
    wakeLock = await navigator.wakeLock.request('screen')
    wakeLock.addEventListener('release', () => {
      wakeLock = null
    })
  } catch {
    // Nicht unterstützt oder verweigert: ohne Wake Lock weiter.
  }
}

/* ---------------- Uhrzeit vom Server ---------------- */

function renderClockStatus(): void {
  const s = clockStatus()
  const node = ui.clockStatus
  if (s.source === 'server') {
    // Versatz der PC-Uhr gegenüber dem Server (positiv = PC geht vor).
    const diff = -s.offsetMs / 1000
    const sign = diff >= 0 ? '+' : '−'
    const abs = Math.abs(diff).toLocaleString('de-DE', {
      maximumFractionDigits: 1
    })
    node.textContent =
      Math.abs(diff) < 0.5
        ? 'Zeit: Server (PC-Uhr stimmt)'
        : `Zeit: Server (PC-Uhr ${sign}${abs} s)`
    node.classList.toggle('is-warn', Math.abs(diff) >= 30)
  } else {
    node.textContent = 'Zeit: PC-Uhr (Server nicht erreichbar)'
    node.classList.add('is-warn')
  }
}

async function resync(): Promise<void> {
  await syncClock()
  renderClockStatus()
  render()
}

/* ---------------- Rendern ---------------- */

function setText(node: HTMLElement, text: string): void {
  if (node.textContent !== text) node.textContent = text
}

function render(): void {
  const t = now()

  if (view === 'end' && endStartedAt !== null) {
    const s = endTimerState(t.getTime(), endStartedAt)
    ui.start.classList.remove('is-visible')
    ui.end.classList.toggle('is-visible', s.running)
    setText(ui.endDigits, String(Math.ceil(s.remainingMs / 1000)))
    ui.endRing.style.strokeDashoffset = String(100 * (1 - s.progress))
    return
  }

  ui.end.classList.remove('is-visible')
  const s = fixedClock
    ? fixedState(t, fixedTarget(t, fixedClock[0], fixedClock[1]))
    : startState(t)
  if (s.kind !== 'countdown') {
    ui.start.classList.remove('is-visible', 'is-final')
    return
  }
  ui.start.classList.add('is-visible')
  ui.start.classList.toggle('is-final', s.remainingMs <= FINAL_MS)
  setText(ui.startEyebrow, formatTarget(s.target, t))
  setText(ui.startDigits, formatRemaining(s.remainingMs))
  ui.startBar.style.transform = `scaleX(${String(s.progress)})`
  ui.startRing.style.strokeDashoffset = String(100 * (1 - s.progress))
}

// Exakt zum Sekundenwechsel neu zeichnen, statt dauernd zu rendern.
function loop(): void {
  render()
  window.setTimeout(loop, msToNextSecond(now()) + 5)
}

document.addEventListener('visibilitychange', () => {
  if (document.visibilityState === 'visible') void resync()
  void keepAwake()
})

/* ---------------- Start ---------------- */

applySettings()
applyStartChoice()
loop()
// Übergänge erst nach dem ersten Bild aktivieren, sonst animiert alles beim Laden.
requestAnimationFrame(() => {
  requestAnimationFrame(() => {
    ui.body.classList.add('ready')
  })
})
wake()
void keepAwake()
void resync()
window.setInterval(() => void resync(), 15 * 60_000)

// Übrige Hintergründe im Leerlauf vorladen, damit der Wechsel sofort klappt.
window.setTimeout(() => {
  for (const def of Object.values(BACKGROUND_DEFS)) {
    if (def.url) new Image().src = def.url
  }
}, 4000)
