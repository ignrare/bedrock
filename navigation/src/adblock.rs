use std::cmp::Ordering;
use url::Url;

const HOSTS: &str = include_str!("../../assets/ad-hosts.txt");

fn contains(host: &str) -> bool {
    let mut list = HOSTS.trim_end();
    while !list.is_empty() {
        let mid = list.len() / 2;
        let start = list[..mid].rfind('\n').map_or(0, |i| i + 1);
        let end = list[mid..].find('\n').map_or(list.len(), |i| mid + i);
        match host.cmp(&list[start..end]) {
            Ordering::Equal => return true,
            Ordering::Less => list = &list[..start.saturating_sub(1)],
            Ordering::Greater => list = &list[(end + 1).min(list.len())..],
        }
    }
    false
}

fn youtube_host(host: &str) -> bool {
    matches!(
        host,
        "www.youtube.com"
            | "youtube.com"
            | "m.youtube.com"
            | "music.youtube.com"
            | "www.youtube-nocookie.com"
    )
}

pub fn youtube_document(raw: &str) -> bool {
    Url::parse(raw).is_ok_and(|url| {
        url.scheme() == "https" && url.port().is_none() && url.host_str().is_some_and(youtube_host)
    })
}

pub fn blocks(raw: &str) -> bool {
    let Ok(url) = Url::parse(raw) else {
        return false;
    };
    if !matches!(url.scheme(), "http" | "https") {
        return false;
    }
    if matches!(
        url.path(),
        "/pagead/js/adsbygoogle.js" | "/pagead/js/adsbygoogle.min.js" | "/pagead/show_ads.js"
    ) {
        return true;
    }
    let Some(host) = url.host_str() else {
        return false;
    };
    let mut host = host.trim_end_matches('.');
    if youtube_host(host) || host == "youtubei.googleapis.com" {
        let path = url.path();
        return path.starts_with("/pagead/")
            || path.starts_with("/api/stats/ads/")
            || matches!(
                path,
                "/api/stats/ads"
                    | "/get_midroll_info"
                    | "/youtubei/v1/player/ad_break"
                    | "/youtubei/v1/player/ad_placement"
            );
    }
    if host.len() > 253 {
        return false;
    }
    while let Some((_, suffix)) = host.split_once('.') {
        if host == "pagead2.googlesyndication.com" || contains(host) {
            return true;
        }
        host = suffix;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn youtube_scope() {
        assert!(youtube_document("https://www.youtube.com/watch?v=abc"));
        assert!(!youtube_document("https://youtube.com.example.org/"));
        assert!(!youtube_document("https://youtube.com@other.example/"));
        assert!(!youtube_document("https://youtube.com:8443/"));
        assert!(!youtube_document("http://www.youtube.com/"));
        assert!(blocks("https://www.youtube.com/api/stats/ads?x=1"));
        assert!(blocks("https://m.youtube.com/pagead/interaction"));
        assert!(blocks(
            "https://youtubei.googleapis.com/youtubei/v1/player/ad_break?key=test"
        ));
        assert!(!blocks("https://example.org/api/stats/ads"));
        assert!(!blocks(
            "https://www.youtube.com/youtubei/v1/player?key=test"
        ));
        assert!(!blocks("https://www.youtube.com/api/stats/watchtime"));
        assert!(!blocks(
            "https://rr1.googlevideo.com/videoplayback?source=youtube"
        ));
    }
    #[test]
    fn offline_index() {
        assert!(HOSTS.is_ascii());
        let mut last = "";
        for entry in HOSTS.lines() {
            assert!(entry > last && contains(entry), "{entry}");
            last = entry;
        }
    }
    #[test]
    fn ad_requests() {
        for url in [
            "https://securepubads.g.doubleclick.net/tag/js/gpt.js",
            "http://ADNXS.COM.:8080/ad",
            "https://pagead2.googlesyndication.com/foo",
            "https://example.test/pagead/js/adsbygoogle.js?client=abc",
        ] {
            assert!(blocks(url), "{url}");
        }
    }
    #[test]
    fn ordinary_requests() {
        for url in [
            "https://notadnxs.com/",
            "https://adnxs.com.example.org",
            "https://adnxs.com@example.org/a",
            "https://example.org/?url=adnxs.com",
            "https://example.org/pagead/js/adsbygoogle.js.map",
            "data:text/plain,adnxs.com",
            "bedrock:/settings",
            "invalid",
        ] {
            assert!(!blocks(url), "{url}");
        }
    }
}
