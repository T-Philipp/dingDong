import '@fontsource-variable/inter'
import '@fontsource/space-grotesk/300.css'
import './style.css'

import {
  formatRemaining,
  formatTarget,
  msToNextSecond,
  startState
} from './time'
import {
  ACCENTS,
  BACKGROUNDS,
  CARD_STYLES,
  loadSettings,
  saveSettings,
  type Settings
} from './settings'
import { ACCENT_DEFS, BACKGROUND_DEFS, CARD_DEFS } from './themes'
import { endTimerState } from './endTimer'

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
  endBtn: el<HTMLButtonElement>('end-btn'),
  startBtn: el<HTMLButtonElement>('start-btn')
}

/* ---------------- Zustand ---------------- */

type View = 'start' | 'end'

let settings: Settings = loadSettings(store)
let view: View = 'start'
let endStartedAt: number | null = null

/* ---------------- Einstellungen anwenden ---------------- */

function applySettings(): void {
  const { root } = ui
  root.dataset.bg = settings.background
  root.dataset.card = settings.card
  root.dataset.lights = settings.lights ? 'on' : 'off'
  const accent = ACCENT_DEFS[settings.accent]
  root.style.setProperty('--a1', accent.a1)
  root.style.setProperty('--a2', accent.a2)
  const url = BACKGROUND_DEFS[settings.background].url
  root.style.setProperty('--bg-image', url ? `url("${url}")` : 'none')
  ui.lights.checked = settings.lights
  for (const chip of ui.menu.querySelectorAll<HTMLButtonElement>('.chip')) {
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

function buildChips<K extends 'background' | 'card' | 'accent'>(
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

const isMenuOpen = (): boolean => !ui.menu.hasAttribute('hidden')

function setMenu(open: boolean): void {
  ui.menu.toggleAttribute('hidden', !open)
  ui.menuBtn.setAttribute('aria-expanded', String(open))
  ui.controls.classList.toggle('is-open', open)
}

ui.menuBtn.addEventListener('click', () => {
  setMenu(!isMenuOpen())
})
document.addEventListener('pointerdown', (e) => {
  if (isMenuOpen() && !ui.controls.contains(e.target as Node)) setMenu(false)
})
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && isMenuOpen()) {
    setMenu(false)
    ui.menuBtn.focus()
  }
})

let switchTimer: number | undefined
function switchView(next: View): void {
  ui.body.classList.add('switching')
  window.clearTimeout(switchTimer)
  switchTimer = window.setTimeout(() => {
    ui.body.classList.remove('switching')
  }, 1500)
  view = next
}

ui.endBtn.addEventListener('click', () => {
  switchView('end')
  endStartedAt = Date.now()
  setMenu(false)
  render()
})
ui.startBtn.addEventListener('click', () => {
  switchView('start')
  endStartedAt = null
  setMenu(false)
  render()
})

/* ---------------- Vollbild ---------------- */

ui.fsBtn.addEventListener('click', () => {
  setMenu(false)
  ui.root.requestFullscreen().catch(() => {
    // Vollbild abgelehnt (z. B. eingebettet): Seite funktioniert trotzdem.
  })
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
for (const type of ['pointermove', 'pointerdown', 'keydown'] as const) {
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

/* ---------------- Rendern ---------------- */

function setText(node: HTMLElement, text: string): void {
  if (node.textContent !== text) node.textContent = text
}

function render(): void {
  const now = new Date()

  if (view === 'end' && endStartedAt !== null) {
    const s = endTimerState(now.getTime(), endStartedAt)
    ui.start.classList.remove('is-visible')
    ui.end.classList.toggle('is-visible', s.running)
    setText(ui.endDigits, String(Math.ceil(s.remainingMs / 1000)))
    ui.endRing.style.strokeDashoffset = String(100 * (1 - s.progress))
    return
  }

  ui.end.classList.remove('is-visible')
  const s = startState(now)
  if (s.kind !== 'countdown') {
    ui.start.classList.remove('is-visible')
    return
  }
  ui.start.classList.add('is-visible')
  setText(ui.startEyebrow, formatTarget(s.target, now))
  setText(ui.startDigits, formatRemaining(s.remainingMs))
  ui.startBar.style.transform = `scaleX(${String(s.progress)})`
  ui.startRing.style.strokeDashoffset = String(100 * (1 - s.progress))
}

// Exakt zum Sekundenwechsel neu zeichnen, statt dauernd zu rendern.
function loop(): void {
  render()
  window.setTimeout(loop, msToNextSecond(new Date()) + 5)
}

document.addEventListener('visibilitychange', () => {
  render()
  void keepAwake()
})

applySettings()
loop()
// Übergänge erst nach dem ersten Bild aktivieren, sonst animiert alles beim Laden.
requestAnimationFrame(() => {
  requestAnimationFrame(() => {
    ui.body.classList.add('ready')
  })
})
wake()
void keepAwake()
