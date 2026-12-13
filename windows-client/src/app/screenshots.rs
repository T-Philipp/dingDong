//! `dingdong.exe --screenshots <ordner>`: rendert alle Ansichten als PNG für die README.
//!
//! Gezeichnet wird mit genau demselben Code wie im Betrieb, nur in doppelter
//! Auflösung, ohne Fenster und mit festen Beispielzeiten. So sehen die Bilder bei
//! jedem Lauf gleich aus. Inszeniert (Hintergrund, Schatten, Animation) werden sie
//! anschließend von `docs/compose.py`.

use super::state::{App, Files, FlyoutState, Look, Phase, PopupState, Schedule, TrayIcons, Warning, Windows};
use crate::ui::flyout::{self, View};
use crate::ui::popup;
use crate::ui::theme::{Fonts, Palette, tray_colors};
use crate::win::{gfx, tray};
use dingdong::clock::{DAY, HOUR, MINUTE, SECOND, Ticks};
use dingdong::schedule::parse_times;
use dingdong::settings::Settings;
use dingdong::tray_icon;
use std::path::Path;
use std::ptr::null_mut;

/// Doppelte Auflösung (200 %), damit die Bilder auch auf hochauflösenden Bildschirmen scharf sind.
const DPI: u32 = 192;

/// Beispieltermin: Do, 17.12.2026, 18:58
const GONG: Ticks = 155_578 * DAY + 18 * HOUR + 58 * MINUTE;

/// Stellung des Drehreglers bei 40 % (Ende der Drehbewegung).
const KNOB_TURNED: u64 = 1920;

pub fn render_all(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    for dark in [true, false] {
        let theme = if dark { "dunkel" } else { "hell" };
        let mut app = sample_app(dark);
        let file = |name: &str| dir.join(format!("{name}-{theme}.png"));

        // Hinweisfenster in seinen Zuständen
        let warning = |acknowledged| Phase::Warning(Warning { gong_at: GONG, acknowledged, rehearsal: false, expanded: false });
        let scenes = [
            ("vorwarnung", warning(false), GONG - 107 * SECOND, KNOB_TURNED),
            ("aufgedreht", warning(false), GONG - 24 * SECOND, KNOB_TURNED / 2),
            ("kompakt", warning(true), GONG - 72 * SECOND, 0),
            ("bereit", warning(true), GONG - 18 * SECOND, 0),
            ("gong", Phase::Playing, GONG, 350),
        ];
        for (name, phase, now, animation_ms) in scenes {
            app.phase = phase;
            render_popup(&app, now, animation_ms, &file(&format!("popup-{name}")))?;
        }

        // Animation der Vorwarnung: Drehregler dreht von 0 auf 40 % (24 Bilder à 100 ms)
        if dark {
            app.phase = warning(false);
            for frame in 0..24u64 {
                let name = dir.join(format!("anim-{frame:02}-dunkel.png"));
                render_popup(&app, GONG - 107 * SECOND, frame * 100, &name)?;
            }
        }

        // Flyout fürs Titelbild: derselbe Moment wie die Vorwarnung (18:56)
        app.phase = warning(false);
        let hero_now = GONG - 107 * SECOND;
        let height = flyout::layout(&app, hero_now).height;
        gfx::render_png((flyout::WIDTH, height), DPI, &file("flyout-titel"), |canvas| flyout::draw(&app, canvas, hero_now))?;

        // Flyout: Hauptansicht und Einrichtung
        app.phase = Phase::Idle;
        let flyout_now = GONG - 2 * DAY - 9 * HOUR - 20 * MINUTE;
        for (name, view) in [("flyout", View::Main), ("einrichtung", View::Setup)] {
            app.flyout.view = view;
            let height = flyout::layout(&app, flyout_now).height;
            gfx::render_png((flyout::WIDTH, height), DPI, &file(name), |canvas| flyout::draw(&app, canvas, flyout_now))?;
        }

        // Tray-Symbol (32 px = 16 px bei 200 %)
        let (glyph, accent) = tray_colors(dark);
        gfx::save_icon_png(&tray_icon::bell(32, false), glyph, accent, &file("tray-ruhig"))?;
        gfx::save_icon_png(&tray_icon::bell(32, true), accent, accent, &file("tray-klingelt"))?;
    }
    Ok(())
}

fn render_popup(app: &App, now: Ticks, animation_ms: u64, file: &Path) -> Result<(), String> {
    let mode = popup::mode(app, now).ok_or("kein Hinweisfenster in diesem Zustand")?;
    let size = popup::size(app, mode);
    gfx::render_png(size, DPI, file, |canvas| popup::draw(app, canvas, now, animation_ms))
}

/// Eine App mit Beispieldaten: Zusammenkünfte Do 18:58 und Sa 15:58.
fn sample_app(dark: bool) -> App {
    let none = null_mut();
    App {
        windows: Windows { main: none, popup: none, flyout: none },
        tray: tray::Tray { hwnd: none, callback_message: 0 },
        tray_icons: TrayIcons { quiet: none, ringing: none },
        files: Files::locate(),
        settings: Settings::default(),
        settings_read_at: None,
        schedule: Schedule {
            slots: parse_times(r#"[{"day":"Do","time":"18:58"},{"day":"Sa","time":"15:58"}]"#),
            fetched_at: Some(GONG - 2 * DAY - 11 * HOUR - 32 * MINUTE),
            next_gong: Some(GONG),
            handled_until: 0,
            skipped: None,
        },
        phase: Phase::Idle,
        player: Default::default(),
        popup: PopupState { size: None, hover: None, animating: false },
        flyout: FlyoutState {
            visible: true,
            hidden_at_ms: 0,
            view: View::Main,
            hover: None,
            sound_list_open: false,
            confirm_exit: false,
            autostart: true,
            sounds: Vec::new(),
        },
        look: Look { dark, taskbar_dark: dark, dpi: DPI, fonts: Fonts::load(DPI), palette: Palette::new(dark) },
    }
}
