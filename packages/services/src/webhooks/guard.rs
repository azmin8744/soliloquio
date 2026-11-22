//! SSRF guard: URL rules at save time, IP rules at send time.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use url::Url;

pub const MAX_URL_LEN: usize = 2000;

/// Save-time URL check. `https` only unless `allow_private`.
pub fn validate_url(raw: &str, allow_private: bool) -> Result<Url, String> {
    if raw.chars().count() > MAX_URL_LEN {
        return Err(format!("url must be {MAX_URL_LEN} characters or fewer"));
    }
    let url = Url::parse(raw).map_err(|_| "url must be a valid URL".to_string())?;
    match url.scheme() {
        "https" => {}
        "http" if allow_private => {}
        _ => return Err("url must use https".into()),
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("url must not contain credentials".into());
    }
    if url.host_str().is_none_or(str::is_empty) {
        return Err("url must have a host".into());
    }
    Ok(url)
}

fn is_public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_multicast()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || a == 0
        || (a == 100 && (64..128).contains(&b)) // CGNAT 100.64/10
        || (a == 198 && (b == 18 || b == 19)) // benchmark 198.18/15
        || (a == 192 && b == 0 && c == 0) // IETF 192.0.0/24
        || a >= 240) // reserved 240/4
}

fn is_public_v6(ip: Ipv6Addr) -> bool {
    let seg = ip.segments();
    // v4-mapped ::ffff:a.b.c.d / v4-compat ::a.b.c.d
    if let Some(v4) = ip.to_ipv4() {
        return !ip.is_loopback() && !ip.is_unspecified() && is_public_v4(v4);
    }
    // NAT64 64:ff9b::/96 → embedded v4 in last 32 bits
    if seg[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
        return is_public_v4(Ipv4Addr::new((seg[6] >> 8) as u8, seg[6] as u8, (seg[7] >> 8) as u8, seg[7] as u8));
    }
    // 6to4 2002:V4ADDR::/48
    if seg[0] == 0x2002 {
        return is_public_v4(Ipv4Addr::new((seg[1] >> 8) as u8, seg[1] as u8, (seg[2] >> 8) as u8, seg[2] as u8));
    }
    let first = seg[0];
    !(ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || (first & 0xfe00) == 0xfc00 // ULA fc00::/7
        || (first & 0xffc0) == 0xfe80) // link-local fe80::/10
}

/// `false` for loopback / private / link-local / CGNAT / ULA / multicast / unspecified.
pub fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_public_v4(v4),
        IpAddr::V6(v6) => is_public_v6(v6),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_url() {
        assert!(validate_url("https://api.netlify.com/build_hooks/x", false).is_ok());
        assert!(validate_url("http://example.com", false).is_err());
        assert!(validate_url("http://localhost:9000", true).is_ok());
        assert!(validate_url("ftp://example.com", true).is_err());
        assert!(validate_url("https://u:p@example.com", false).is_err());
        assert!(validate_url("https://u@example.com", false).is_err());
        assert!(validate_url("not a url", false).is_err());
        let long = format!("https://example.com/{}", "a".repeat(MAX_URL_LEN));
        assert!(validate_url(&long, false).is_err());
    }

    #[test]
    fn test_is_public_ip() {
        let blocked = [
            "127.0.0.1", "10.1.2.3", "172.16.0.1", "192.168.1.1", "169.254.169.254", "100.64.0.1",
            "100.127.255.255", "224.0.0.1", "0.0.0.0", "255.255.255.255", "::1", "::", "fc00::1",
            "fd12::1", "fe80::1", "ff02::1", "::ffff:127.0.0.1", "::ffff:10.0.0.1",
            "198.18.0.1", "192.0.0.8", "240.0.0.1", "::127.0.0.1", "::10.0.0.1",
            "64:ff9b::7f00:1", "64:ff9b::a9fe:a9fe", "2002:7f00:1::", "2002:c0a8:101::1",
        ];
        for s in blocked {
            assert!(!is_public_ip(s.parse().unwrap()), "{s}");
        }
        for s in ["8.8.8.8", "100.128.0.1", "140.82.112.3", "2606:4700::1111", "::ffff:8.8.8.8", "64:ff9b::808:808", "2002:808:808::1", "192.0.2.1"] {
            assert!(is_public_ip(s.parse().unwrap()), "{s}");
        }
    }
}
