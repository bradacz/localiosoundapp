use std::net::IpAddr;
use std::time::Duration;
use url::{Host, Url};

pub fn build_safe_http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(120))
        .user_agent("LocalioSound-Studio-Desktop/1.0")
        .build()
        .expect("Failed to build reqwest client")
}

fn is_disallowed_remote_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let octets = v4.octets();
            let is_cgnat = octets[0] == 100 && (octets[1] & 0b1100_0000) == 64;
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_multicast()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || is_cgnat
        }
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_disallowed_remote_ip(IpAddr::V4(v4));
            }
            let segs = v6.segments();
            let is_unique_local = (segs[0] & 0xfe00) == 0xfc00;
            let is_link_local = (segs[0] & 0xffc0) == 0xfe80;
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || is_unique_local
                || is_link_local
        }
    }
}

pub fn is_localhost_host(host: &str) -> bool {
    let lower = host.trim().trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase();
    lower == "localhost" || lower == "127.0.0.1" || lower == "::1"
}

fn host_matches(parsed: &Url, expected: &str) -> bool {
    let exp = expected.trim().trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase();
    if exp.is_empty() {
        return true;
    }
    match parsed.host() {
        Some(Host::Domain(d)) => d.to_ascii_lowercase() == exp,
        Some(Host::Ipv4(v4)) => v4.to_string() == exp,
        Some(Host::Ipv6(v6)) => v6.to_string().to_ascii_lowercase() == exp,
        None => false,
    }
}

pub fn validate_provider_url(
    url_str: &str,
    is_local: bool,
    allowed_host: Option<&str>,
) -> Result<Url, String> {
    let parsed = Url::parse(url_str.trim()).map_err(|e| format!("Invalid URL: {e}"))?;
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("URL must not contain embedded credentials.".to_string());
    }
    let host = parsed
        .host()
        .ok_or_else(|| "URL must contain a valid host.".to_string())?;

    if is_local {
        if parsed.scheme() != "http" && parsed.scheme() != "https" {
            return Err("Local provider URL must use http:// or https://.".to_string());
        }
        let ok_loopback = match host {
            Host::Domain(d) => d.eq_ignore_ascii_case("localhost"),
            Host::Ipv4(v4) => v4.is_loopback(),
            Host::Ipv6(v6) => v6.is_loopback(),
        };
        if !ok_loopback {
            return Err("Local provider URL must point to localhost / 127.0.0.1 / ::1.".to_string());
        }
    } else {
        if parsed.scheme() != "https" {
            return Err("Remote provider URL must use https://.".to_string());
        }
        match host {
            Host::Domain(d) => {
                if is_localhost_host(d) {
                    return Err("Remote provider cannot point to localhost.".to_string());
                }
            }
            Host::Ipv4(v4) => {
                if is_disallowed_remote_ip(IpAddr::V4(v4)) {
                    return Err("Remote provider cannot target private, loopback, CGNAT, or link-local IP addresses.".to_string());
                }
            }
            Host::Ipv6(v6) => {
                if is_disallowed_remote_ip(IpAddr::V6(v6)) {
                    return Err("Remote provider cannot target private, loopback, or link-local IPv6 addresses.".to_string());
                }
            }
        }
    }

    if let Some(expected) = allowed_host {
        if !host_matches(&parsed, expected) {
            let actual = parsed.host_str().unwrap_or("");
            return Err(format!(
                "Host mismatch: secret is bound to '{}', refusing to send to '{actual}'.",
                expected.trim()
            ));
        }
    }

    Ok(parsed)
}

/// Resolves a relative or absolute target URL against `base_url` and enforces
/// identical scheme, host, and effective port (preventing Bearer token leaks).
pub fn validate_same_origin_url(base_url: &str, target: &str) -> Result<Url, String> {
    let base = Url::parse(base_url.trim()).map_err(|e| format!("Invalid base URL: {e}"))?;
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return Err("Target URL is empty.".to_string());
    }
    let resolved = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        Url::parse(trimmed).map_err(|e| format!("Invalid target URL: {e}"))?
    } else {
        base.join(trimmed).map_err(|e| format!("Invalid relative URL: {e}"))?
    };

    if !resolved.username().is_empty() || resolved.password().is_some() {
        return Err("Target URL must not contain embedded credentials.".to_string());
    }

    let base_is_loopback = base
        .host_str()
        .map(is_localhost_host)
        .unwrap_or(false);
    if resolved.scheme() != "https" && !(base_is_loopback && resolved.scheme() == "http") {
        return Err("Target URL must use https://.".to_string());
    }

    if resolved.scheme() != base.scheme()
        || resolved.host() != base.host()
        || resolved.port_or_known_default() != base.port_or_known_default()
    {
        return Err("Refusing to send account token to a different origin.".to_string());
    }
    Ok(resolved)
}

/// Validates an identifier interpolated into an outbound HTTP URL path.
pub fn validate_path_segment<'a>(value: &'a str, label: &str, allow_slash: bool) -> Result<&'a str, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(format!("{label} is empty."));
    }
    if trimmed.starts_with('/') || trimmed.ends_with('/') {
        return Err(format!("{label} must not start or end with '/'."));
    }
    if trimmed.contains("..")
        || trimmed.contains("://")
        || trimmed.contains('?')
        || trimmed.contains('#')
        || trimmed.contains('@')
        || trimmed.contains('\\')
        || trimmed.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(format!("{label} contains disallowed characters."));
    }
    if !allow_slash && trimmed.contains('/') {
        return Err(format!("{label} must not contain '/'."));
    }
    Ok(trimmed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_remote_and_local_urls_and_host_binding() {
        assert!(validate_provider_url("https://api.runpod.ai/v2/abc/run", false, Some("api.runpod.ai")).is_ok());
        assert!(validate_provider_url("http://api.runpod.ai/v2/abc/run", false, None).is_err());
        assert!(validate_provider_url("https://192.168.1.5/api", false, None).is_err());
        assert!(validate_provider_url("https://169.254.169.254/latest/meta-data", false, None).is_err());
        assert!(validate_provider_url("https://100.64.0.1/api", false, None).is_err());
        assert!(validate_provider_url("https://127.0.0.1:8000/api", false, None).is_err());
        assert!(validate_provider_url("https://0.0.0.0/api", false, None).is_err());
        assert!(validate_provider_url("https://[fe80::1]/api", false, None).is_err());
        assert!(validate_provider_url("https://[fc00::1]/api", false, None).is_err());
        assert!(validate_provider_url("https://[::ffff:127.0.0.1]/api", false, None).is_err());
        assert!(validate_provider_url("https://[::ffff:169.254.169.254]/api", false, None).is_err());
        assert!(validate_provider_url("https://user:pass@api.runpod.ai/v2/abc", false, None).is_err());
        assert!(validate_provider_url("https://evil.example.com/steal", false, Some("api.runpod.ai")).is_err());

        assert!(validate_provider_url("http://127.0.0.1:8000/generate", true, Some("127.0.0.1")).is_ok());
        assert!(validate_provider_url("http://localhost:8188/prompt", true, None).is_ok());
        assert!(validate_provider_url("http://[::1]:8188/prompt", true, None).is_ok());
        assert!(validate_provider_url("http://example.com:8000/generate", true, None).is_err());
        assert!(validate_provider_url("file:///etc/passwd", true, None).is_err());
    }

    #[test]
    fn validates_same_origin_and_path_segments() {
        assert!(validate_same_origin_url("https://localiosound.com", "/api/v1/library/tracks/t1/audio").is_ok());
        assert!(validate_same_origin_url("https://localiosound.com", "https://localiosound.com/api/v1/x").is_ok());
        assert!(validate_same_origin_url("https://localiosound.com", "https://evil.example.com/steal").is_err());
        assert!(validate_same_origin_url("https://localiosound.com", "http://localiosound.com/api").is_err());
        assert!(validate_same_origin_url("https://localiosound.com", "https://localiosound.com:8443/api").is_err());
        assert!(validate_same_origin_url("https://localiosound.com", "https://localiosound.com@evil.com/x").is_err());

        assert_eq!(validate_path_segment("abc123def", "endpoint", false).unwrap(), "abc123def");
        assert_eq!(validate_path_segment("fal-ai/ace-step", "model", true).unwrap(), "fal-ai/ace-step");
        assert!(validate_path_segment("../admin", "endpoint", false).is_err());
        assert!(validate_path_segment("foo/bar", "endpoint", false).is_err());
        assert!(validate_path_segment("foo?bar=1", "model", true).is_err());
        assert!(validate_path_segment("foo@evil.com", "model", true).is_err());
    }
}
