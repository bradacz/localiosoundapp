use crate::updater::current_update_info;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppIdentity {
    pub product_name: String,
    pub publisher: String,
    pub version: String,
    pub build_number: Option<String>,
    pub build_date: String,
    pub git_sha: Option<String>,
    pub channel: String,
    pub os_family: String,
    pub desktop_env: String,
    pub arch: String,
    pub install_type: String,
    pub auto_update_supported: bool,
    pub license: String,
    pub copyright: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticsSnapshot {
    pub product_name: String,
    pub version: String,
    pub build_number: Option<String>,
    pub build_date: String,
    pub git_sha: Option<String>,
    pub channel: String,
    pub install_type: String,
    pub os_family: String,
    pub desktop_env: String,
    pub arch: String,
    pub lang: String,
    pub updater_status: String,
    pub ffmpeg_available: bool,
    pub ffprobe_available: bool,
    pub demucs_available: bool,
    pub summary_text: String,
}

pub fn detect_linux_desktop_env(xdg_current_desktop: Option<&str>, desktop_session: Option<&str>) -> &'static str {
    let combined = format!(
        "{} {}",
        xdg_current_desktop.unwrap_or(""),
        desktop_session.unwrap_or("")
    )
    .to_ascii_lowercase();
    if combined.contains("gnome") || combined.contains("ubuntu") || combined.contains("pop") {
        "gnome"
    } else if combined.contains("kde") || combined.contains("plasma") {
        "kde"
    } else {
        "linux_other"
    }
}

pub fn detect_desktop_env() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else {
        let xdg = std::env::var("XDG_CURRENT_DESKTOP").ok();
        let sess = std::env::var("DESKTOP_SESSION").ok();
        detect_linux_desktop_env(xdg.as_deref(), sess.as_deref())
    }
}

pub fn is_auto_update_supported_for_package(install_type: &str) -> bool {
    matches!(install_type, "dmg" | "nsis" | "appimage")
}

fn detect_install_type_runtime() -> String {
    let env_pkg = option_env!("LS_PACKAGE_TYPE").unwrap_or("").trim().to_ascii_lowercase();
    if !env_pkg.is_empty() {
        return env_pkg;
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(exe) = std::env::current_exe() {
            let s = exe.to_string_lossy();
            if s.contains(".app/Contents/MacOS/") {
                return "dmg".to_string();
            }
        }
        "dev".to_string()
    }

    #[cfg(target_os = "linux")]
    {
        if std::env::var("APPIMAGE").ok().filter(|s| !s.trim().is_empty()).is_some() {
            return "appimage".to_string();
        }
        if let Ok(exe) = std::env::current_exe() {
            let s = exe.to_string_lossy();
            if s.starts_with("/usr/bin/") || s.starts_with("/usr/local/bin/") {
                if Path::new("/var/lib/dpkg/info/localiosound-studio.list").exists()
                    || Path::new("/var/lib/dpkg/info/localiosound-desktop.list").exists()
                {
                    return "deb".to_string();
                }
            }
        }
        "dev".to_string()
    }

    #[cfg(target_os = "windows")]
    {
        if cfg!(debug_assertions) {
            return "dev".to_string();
        }
        if let Ok(exe) = std::env::current_exe() {
            let lower = exe.to_string_lossy().to_ascii_lowercase();
            if lower.contains("\\program files\\") || lower.contains("\\program files (x86)\\") {
                return "msi".to_string();
            }
            if lower.contains("\\appdata\\local\\") {
                return "nsis".to_string();
            }
        }
        return "unknown".to_string();
    }
}

pub fn get_app_identity() -> AppIdentity {
    let build_number = option_env!("LS_BUILD_NUMBER")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);
    let build_date = option_env!("LS_BUILD_DATE")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("unknown")
        .to_string();
    let git_sha = option_env!("LS_GIT_SHA")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);
    let channel = option_env!("LS_CHANNEL")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("dev")
        .to_string();

    let os_family = match std::env::consts::OS {
        "macos" => "macos",
        "windows" => "windows",
        _ => "linux",
    }
    .to_string();

    let install_type = detect_install_type_runtime();
    let auto_update_supported = is_auto_update_supported_for_package(&install_type);

    AppIdentity {
        product_name: "LocalioSound Studio".to_string(),
        publisher: "Localio Labs s.r.o.".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        build_number,
        build_date,
        git_sha,
        channel,
        os_family,
        desktop_env: detect_desktop_env().to_string(),
        arch: std::env::consts::ARCH.to_string(),
        install_type,
        auto_update_supported,
        license: "MIT".to_string(),
        copyright: "© 2026 Localio Labs s.r.o.".to_string(),
    }
}

pub fn detect_demucs_available() -> bool {
    let bin = if cfg!(target_os = "windows") { "demucs.exe" } else { "demucs" };
    let path_var = match std::env::var_os("PATH") {
        Some(v) => v,
        None => return false,
    };
    let candidate = std::env::split_paths(&path_var)
        .map(|d| d.join(bin))
        .find(|p| p.is_file());
    if let Some(p) = candidate {
        return Command::new(p)
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
    }
    let _ = Path::new("");
    false
}

pub fn build_safe_diagnostics(
    identity: &AppIdentity,
    lang: &str,
    ffmpeg_available: bool,
    ffprobe_available: bool,
    demucs_available: bool,
    updater_status: &str,
) -> DiagnosticsSnapshot {
    let norm_lang = if lang == "en" { "en" } else { "cs" }.to_string();
    let build_label = identity
        .build_number
        .as_deref()
        .unwrap_or("dev");
    let sha_label = identity.git_sha.as_deref().unwrap_or("none");
    let yn = |b: bool| if b { "available" } else { "missing" };

    let summary_text = format!(
        "Product: {}\nVersion: {} (build {})\nBuild date: {}\nRevision: {}\nChannel: {}\nPackage: {}\nOS: {} ({})\nDesktop: {}\nLanguage: {}\nUpdater: {}\nFFmpeg: {}\nFFprobe: {}\nDemucs: {}",
        identity.product_name,
        identity.version,
        build_label,
        identity.build_date,
        sha_label,
        identity.channel,
        identity.install_type,
        identity.os_family,
        identity.arch,
        identity.desktop_env,
        norm_lang,
        updater_status,
        yn(ffmpeg_available),
        yn(ffprobe_available),
        yn(demucs_available),
    );

    DiagnosticsSnapshot {
        product_name: identity.product_name.clone(),
        version: identity.version.clone(),
        build_number: identity.build_number.clone(),
        build_date: identity.build_date.clone(),
        git_sha: identity.git_sha.clone(),
        channel: identity.channel.clone(),
        install_type: identity.install_type.clone(),
        os_family: identity.os_family.clone(),
        desktop_env: identity.desktop_env.clone(),
        arch: identity.arch.clone(),
        lang: norm_lang,
        updater_status: updater_status.to_string(),
        ffmpeg_available,
        ffprobe_available,
        demucs_available,
        summary_text,
    }
}

pub fn collect_safe_diagnostics(lang: &str, ffmpeg_available: bool, ffprobe_available: bool) -> DiagnosticsSnapshot {
    let identity = get_app_identity();
    let upd = current_update_info();
    let updater_status = if !identity.auto_update_supported {
        "managed_external"
    } else if upd.configured {
        "configured"
    } else {
        "unconfigured"
    };
    let demucs_available = detect_demucs_available();
    build_safe_diagnostics(
        &identity,
        lang,
        ffmpeg_available,
        ffprobe_available,
        demucs_available,
        updater_status,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_linux_desktop_environments() {
        assert_eq!(detect_linux_desktop_env(Some("GNOME"), None), "gnome");
        assert_eq!(detect_linux_desktop_env(Some("ubuntu:GNOME"), None), "gnome");
        assert_eq!(detect_linux_desktop_env(Some("KDE"), None), "kde");
        assert_eq!(detect_linux_desktop_env(None, Some("plasmawayland")), "kde");
        assert_eq!(detect_linux_desktop_env(Some("sway"), None), "linux_other");
        assert_eq!(detect_linux_desktop_env(None, None), "linux_other");
    }

    #[test]
    fn auto_update_support_respects_package_format() {
        assert!(is_auto_update_supported_for_package("dmg"));
        assert!(is_auto_update_supported_for_package("nsis"));
        assert!(is_auto_update_supported_for_package("appimage"));
        assert!(!is_auto_update_supported_for_package("deb"));
        assert!(!is_auto_update_supported_for_package("msi"));
        assert!(!is_auto_update_supported_for_package("dev"));
        assert!(!is_auto_update_supported_for_package("unknown"));
    }

    #[test]
    fn safe_diagnostics_never_leaks_sensitive_fields() {
        let id = AppIdentity {
            product_name: "LocalioSound Studio".to_string(),
            publisher: "Localio Labs s.r.o.".to_string(),
            version: "1.0.0".to_string(),
            build_number: Some("142".to_string()),
            build_date: "2026-12-26".to_string(),
            git_sha: Some("abc12345".to_string()),
            channel: "stable".to_string(),
            os_family: "macos".to_string(),
            desktop_env: "macos".to_string(),
            arch: "aarch64".to_string(),
            install_type: "dmg".to_string(),
            auto_update_supported: true,
            license: "MIT".to_string(),
            copyright: "© 2026 Localio Labs s.r.o.".to_string(),
        };
        let snap = build_safe_diagnostics(&id, "cs", true, true, false, "configured");
        assert!(snap.summary_text.contains("Version: 1.0.0 (build 142)"));
        assert!(snap.summary_text.contains("FFmpeg: available"));
        assert!(snap.summary_text.contains("Demucs: missing"));
        for forbidden in ["@", "/Users/", "C:\\", "Bearer", "lsd_", "sk-", "http://", "https://", "prompt"] {
            assert!(
                !snap.summary_text.contains(forbidden),
                "unexpected sensitive marker {forbidden} in diagnostics: {}",
                snap.summary_text
            );
        }
    }
}
