//! Zerlegt eine HTTP(S)-Adresse in die Teile, die WinHTTP braucht.

#[derive(Debug, PartialEq)]
pub struct HttpUrl {
    pub secure: bool,
    pub host: String,
    pub port: u16,
    pub path: String,
}

impl HttpUrl {
    pub fn parse(url: &str) -> Option<HttpUrl> {
        let url = url.trim();
        let (secure, rest) = match url.strip_prefix("https://") {
            Some(rest) => (true, rest),
            None => (false, url.strip_prefix("http://")?),
        };
        let (host_port, path) = rest.find('/').map_or((rest, "/"), |i| rest.split_at(i));
        let (host, port) = match host_port.rsplit_once(':') {
            Some((host, port)) => (host, port.parse().ok()?),
            None => (host_port, if secure { 443 } else { 80 }),
        };
        (!host.is_empty()).then(|| HttpUrl { secure, host: host.into(), port, path: path.into() })
    }
}

/// Macht aus einer kopierten GitHub-Gist-Adresse die Adresse, die immer die neueste
/// Fassung liefert:
/// - Gist-Seite `https://gist.github.com/name/id` → `https://gist.githubusercontent.com/name/id/raw`
/// - „Raw“-Knopf `https://gist.githubusercontent.com/name/id/raw/<fassung>/datei.json`
///   → ohne `<fassung>` (sonst bliebe es für immer beim alten Stand)
///
/// Andere Adressen bleiben unverändert.
pub fn latest_gist_url(url: &str) -> String {
    let url = url.trim();
    // Anker (#file-zeiten-json) und Parameter gehören bei Gists nicht zur Datei.
    let gist = url.starts_with("https://gist.github.com/") || url.starts_with("https://gist.githubusercontent.com/");
    let bare = if gist { url.split(['#', '?']).next().unwrap_or(url) } else { url };
    let parts: Vec<&str> = bare.split('/').collect();
    match parts[..] {
        ["https:", "", "gist.github.com", user, id] | ["https:", "", "gist.github.com", user, id, "raw" | ""] if !id.is_empty() => {
            format!("https://gist.githubusercontent.com/{user}/{id}/raw")
        }
        ["https:", "", "gist.githubusercontent.com", user, id, "raw", revision, file]
            if revision.len() == 40 && revision.bytes().all(|b| b.is_ascii_hexdigit()) =>
        {
            format!("https://gist.githubusercontent.com/{user}/{id}/raw/{file}")
        }
        _ => bare.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn https_with_path() {
        let u = HttpUrl::parse("https://dingdong.tavra.de/zus-zeiten.json").unwrap();
        assert_eq!(u, HttpUrl { secure: true, host: "dingdong.tavra.de".into(), port: 443, path: "/zus-zeiten.json".into() });
    }

    #[test]
    fn http_with_port_without_path() {
        let u = HttpUrl::parse(" http://127.0.0.1:8765 ").unwrap();
        assert_eq!(u, HttpUrl { secure: false, host: "127.0.0.1".into(), port: 8765, path: "/".into() });
    }

    #[test]
    fn gist_urls_point_to_latest_version() {
        assert_eq!(latest_gist_url(" https://gist.github.com/anna/abc123 "), "https://gist.githubusercontent.com/anna/abc123/raw");
        assert_eq!(latest_gist_url("https://gist.github.com/anna/abc123/raw"), "https://gist.githubusercontent.com/anna/abc123/raw");
        assert_eq!(latest_gist_url("https://gist.github.com/anna/abc123#file-zeiten-json"), "https://gist.githubusercontent.com/anna/abc123/raw");
        assert_eq!(latest_gist_url("https://gist.github.com/anna/abc123/"), "https://gist.githubusercontent.com/anna/abc123/raw");
        assert_eq!(latest_gist_url("https://example.org/x.json?v=1"), "https://example.org/x.json?v=1");
        let sha = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(
            latest_gist_url(&format!("https://gist.githubusercontent.com/anna/abc123/raw/{sha}/zeiten.json")),
            "https://gist.githubusercontent.com/anna/abc123/raw/zeiten.json"
        );
        let other = "https://gist.githubusercontent.com/anna/abc123/raw/zeiten.json";
        assert_eq!(latest_gist_url(other), other);
        assert_eq!(latest_gist_url("https://dingdong.tavra.de/zus-zeiten.json"), "https://dingdong.tavra.de/zus-zeiten.json");
    }

    #[test]
    fn rejects_other_schemes_and_garbage() {
        assert_eq!(HttpUrl::parse("ftp://x"), None);
        assert_eq!(HttpUrl::parse("https://"), None);
        assert_eq!(HttpUrl::parse("https://host:abc/x"), None);
    }
}
