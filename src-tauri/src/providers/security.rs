use std::net::IpAddr;
use std::time::Duration;
use url::Url;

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
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_multicast()
                || v4.is_unspecified()
                || v4.is_broadcast()
        }
        IpAddr::V6(v6) => v6.is_loopback() || v6.is_unspecified() || v6.is_multicast(),
    }
}

pub fn is_localhost_host(host: &str) -> bool {
    let lower = host.trim().to_ascii_lowercase();
    lower == "localhost" || lower == "127.0.0.1" || lower == "::1" || lower == "[::1]"
}

pub fn validate_provider_url(
    url_str: &str,
    is_local: bool,
    allowed_host: Option<&str>,
) -> Result<Url, String> {
    let parsed = Url::parse(url_str.trim()).map_err(|e| format!("Invalid URL: {e}"))?;
    let host = parsed
        .host_str()
        .ok_or_else(|| "URL must contain a valid host.".to_string())?;

    if is_local {
        if parsed.scheme() != "http" && parsed.scheme() != "https" {
            return Err("Local provider URL must use http:// or https://.".to_string());
        }
        if !is_localhost_host(host) {
            return Err("Local provider URL must point to localhost / 127.0.0.1.".to_string());
        }
    } else {
        if parsed.scheme() != "https" {
            return Err("Remote provider URL must use https://.".to_string());
        }
        if is_localhost_host(host) {
            return Err("Remote provider cannot point to localhost.".to_string());
        }
        if let Ok(ip) = host.parse::<IpAddr>() {
            if is_disallowed_remote_ip(ip) {
                return Err("Remote provider cannot target private or link-local IP addresses.".to_string());
            }
        }
    }

    if let Some(expected) = allowed_host {
        let exp = expected.trim().to_ascii_lowercase();
        if !exp.is_empty() && host.to_ascii_lowercase() != exp {
            return Err(format!(
                "Host mismatch: secret is bound to '{exp}', refusing to send to '{host}'."
            ));
        }
    }

    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_remote_and_local_urls_and_host_binding() {
        assert!(validate_provider_url("https://api.runpod.ai/v2/abc/run", false, Some("api.runpod.ai")).is_ok());
        assert!(validate_provider_url("http://api.runpod.ai/v2/abc/run", false, None).is_err());
        assert!(validate_provider_url("https://192.168.1.5/api", false, None).is_err());
        assert!(validate_provider_url("https://127.0.0.1:8000/api", false, None).is_err());
        assert!(validate_provider_url("https://evil.example.com/steal", false, Some("api.runpod.ai")).is_err());

        assert!(validate_provider_url("http://127.0.0.1:8000/generate", true, Some("127.0.0.1")).is_ok());
        assert!(validate_provider_url("http://localhost:8188/prompt", true, None).is_ok());
        assert!(validate_provider_url("http://example.com:8000/generate", true, None).is_err());
        assert!(validate_provider_url("file:///etc/passwd", true, None).is_err());
    }
}
