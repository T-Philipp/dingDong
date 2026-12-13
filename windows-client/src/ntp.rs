//! Prüft die PC-Uhr per NTP und liefert die Abweichung.
//!
//! dingDong korrigiert damit intern seine Uhrzeit, damit der Gong auch dann
//! pünktlich kommt, wenn die PC-Uhr falsch geht.

use crate::clock::{DAY, SECOND, Ticks, UNIX_EPOCH};
use std::net::UdpSocket;
use std::time::{Duration, SystemTime};

/// NTP zählt ab 01.01.1900; das sind so viele Sekunden nach dem 01.01.1601.
const NTP_EPOCH_SECONDS: i64 = 9_435_484_800;

/// Größere Abweichungen gelten als Fehlmessung und werden ignoriert.
const MAX_PLAUSIBLE_OFFSET: Ticks = 30 * DAY;

pub const SERVERS: [&str; 3] = ["pool.ntp.org", "time.windows.com", "time.google.com"];

/// Abweichung „richtige Zeit minus PC-Zeit“ vom ersten erreichbaren Server.
pub fn measure_offset() -> Option<Ticks> {
    SERVERS.iter().find_map(|host| query(host))
}

fn query(host: &str) -> Option<Ticks> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    socket.connect((host, 123)).ok()?;
    socket.send(&request()).ok()?;
    let mut reply = [0u8; 48];
    if socket.recv(&mut reply).ok()? < reply.len() {
        return None;
    }
    let offset = parse_reply(&reply)? - system_now_utc();
    (offset.abs() < MAX_PLAUSIBLE_OFFSET).then_some(offset)
}

/// Minimale Client-Anfrage: Version 3, Modus 3 (Client).
pub fn request() -> [u8; 48] {
    let mut packet = [0u8; 48];
    packet[0] = 0x1B;
    packet
}

/// Sendezeitpunkt des Servers (UTC) aus einer NTP-Antwort.
pub fn parse_reply(reply: &[u8; 48]) -> Option<Ticks> {
    let secs = u32::from_be_bytes(reply[40..44].try_into().ok()?) as i64;
    let fraction = u32::from_be_bytes(reply[44..48].try_into().ok()?) as i64;
    if secs == 0 {
        return None; // Server hat keine Zeit geliefert
    }
    Some((secs + NTP_EPOCH_SECONDS) * SECOND + ((fraction * SECOND) >> 32))
}

/// Aktuelle Systemzeit (UTC) in Ticks.
fn system_now_utc() -> Ticks {
    let since_1970 = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default();
    UNIX_EPOCH + since_1970.as_nanos() as Ticks / 100
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::format_timestamp;

    #[test]
    fn reply_timestamp_is_decoded() {
        let mut reply = [0u8; 48];
        // 01.01.2026 00:00:00 UTC = 3_976_214_400 s seit 1900, plus eine halbe Sekunde
        reply[40..44].copy_from_slice(&3_976_214_400u32.to_be_bytes());
        reply[44..48].copy_from_slice(&0x8000_0000u32.to_be_bytes());
        let t = parse_reply(&reply).unwrap();
        assert_eq!(format_timestamp(t), "2026-01-01 00:00:00");
        assert_eq!(t % SECOND, SECOND / 2);
    }

    #[test]
    fn empty_reply_is_rejected() {
        assert_eq!(parse_reply(&[0u8; 48]), None);
    }

    #[test]
    fn request_is_client_mode() {
        assert_eq!(request()[0], 0x1B);
    }
}
