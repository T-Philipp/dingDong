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
    fn rejects_other_schemes_and_garbage() {
        assert_eq!(HttpUrl::parse("ftp://x"), None);
        assert_eq!(HttpUrl::parse("https://"), None);
        assert_eq!(HttpUrl::parse("https://host:abc/x"), None);
    }
}
