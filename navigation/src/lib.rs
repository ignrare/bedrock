pub mod adblock;
use url::Url;

#[derive(Debug)]
pub struct Destination(Url);

impl Destination {
    pub fn parse(raw: &str) -> Option<Self> {
        if raw.len() > 8192 || raw.chars().any(char::is_control) {
            return None;
        }
        let s = raw.trim();
        if s.is_empty() || s.contains('\\') {
            return None;
        }
        let host = s.split(['/', '?', '#']).next()?;
        let (name, port) = host.rsplit_once(':').unwrap_or((host, ""));
        let domain = name.contains('.') || name == "localhost" || name.starts_with('[');
        let explicit = s
            .get(..7)
            .is_some_and(|p| p.eq_ignore_ascii_case("http://"))
            || s.get(..8)
                .is_some_and(|p| p.eq_ignore_ascii_case("https://"));
        let url = if explicit {
            Url::parse(s).ok()?
        } else if domain
            && !s.contains(char::is_whitespace)
            && (port.is_empty() || port.parse::<u16>().is_ok())
        {
            Url::parse(&format!("https://{s}")).ok()?
        } else {
            if host.contains([':', '@']) || s.starts_with('/') {
                return None;
            }
            let mut u = Url::parse("https://duckduckgo.com/").ok()?;
            u.query_pairs_mut().append_pair("q", s);
            u
        };
        (url.has_host()
            && url.username().is_empty()
            && url.password().is_none()
            && matches!(url.scheme(), "http" | "https"))
        .then_some(Self(url))
    }
    pub fn address(&self) -> &str {
        self.0.as_str()
    }
}

pub trait BrowserEngine {
    type Error;
    fn navigate(&self, destination: &Destination) -> Result<(), Self::Error>;
    fn back(&self) -> Result<(), Self::Error>;
    fn forward(&self) -> Result<(), Self::Error>;
    fn reload(&self) -> Result<(), Self::Error>;
    fn stop(&self) -> Result<(), Self::Error>;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn routes() {
        for (s, want) in [
            ("example.org", "https://example.org/"),
            ("localhost:9000/x", "https://localhost:9000/x"),
            ("http://example.org", "http://example.org/"),
            ("one & two", "https://duckduckgo.com/?q=one+%26+two"),
        ] {
            assert_eq!(Destination::parse(s).unwrap().address(), want);
        }
    }
    #[test]
    fn rejects() {
        for s in [
            "",
            "javascript:alert(1)",
            "file:///c:/",
            "data:text/html,test",
            "https://u:p@site.test",
            "a\nb",
            "\\\\server",
            "https://",
            "mailto:a@b.test",
        ] {
            assert!(Destination::parse(s).is_none(), "{s}")
        }
        assert!(Destination::parse(&"x".repeat(8193)).is_none());
    }
}
pub mod runtime;
