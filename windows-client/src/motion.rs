//! Animationen des Hinweisfensters als reine Funktionen von „Phase 0…1“.

/// Stellung des Drehreglers in Grad: −135° = 0 %, +135° = 100 %.
/// Ein Zyklus: kurz warten, sanft von 0 % auf 40 % drehen, dann halten.
pub fn knob_angle(phase: f64) -> f64 {
    const FROM: f64 = -135.0;
    const TO: f64 = -135.0 + 0.40 * 270.0;
    let t = ((phase.rem_euclid(1.0) - 0.15) / 0.40).clamp(0.0, 1.0);
    let eased = t * t * (3.0 - 2.0 * t); // Smoothstep
    FROM + (TO - FROM) * eased
}

/// Schallwelle beim Gong: Radiusfaktor und Deckkraft (0…1) für eine Phase.
pub fn wave(phase: f64) -> (f64, f64) {
    let p = phase.rem_euclid(1.0);
    (0.6 + 0.9 * p, 1.0 - p)
}

/// Phase 0…1 einer Animation mit Periode `period_ms` zum Zeitpunkt `now_ms`.
pub fn phase(now_ms: u64, period_ms: u64) -> f64 {
    (now_ms % period_ms) as f64 / period_ms as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knob_turns_from_zero_to_forty_percent() {
        assert_eq!(knob_angle(0.0), -135.0);
        assert!((knob_angle(0.8) - -27.0).abs() < 1e-9);
        let mid = knob_angle(0.35);
        assert!(mid > -135.0 && mid < -27.0);
        assert_eq!(knob_angle(1.0), knob_angle(0.0));
    }

    #[test]
    fn waves_grow_and_fade() {
        assert_eq!(wave(0.0), (0.6, 1.0));
        let (r, a) = wave(0.5);
        assert!(r > 0.6 && a < 1.0);
    }

    #[test]
    fn phase_wraps() {
        assert_eq!(phase(0, 1000), 0.0);
        assert_eq!(phase(1500, 1000), 0.5);
    }
}
