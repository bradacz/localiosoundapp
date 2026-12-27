use std::time::{SystemTime, UNIX_EPOCH};

fn days_to_ymd(days_since_epoch: u64) -> (u64, u64, u64) {
    // Howard Hinnant's civil_from_days algorithm (pure stdlib, UTC)
    let z = days_since_epoch as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year as u64, m, d)
}

fn utc_date_from_epoch(secs: u64) -> String {
    let (y, m, d) = days_to_ymd(secs / 86_400);
    format!("{y:04}-{m:02}-{d:02}")
}

fn main() {
    for key in [
        "LOCALIOSOUND_BUILD_NUMBER",
        "GITHUB_RUN_NUMBER",
        "LOCALIOSOUND_BUILD_DATE",
        "SOURCE_DATE_EPOCH",
        "LOCALIOSOUND_GIT_SHA",
        "GITHUB_SHA",
        "LOCALIOSOUND_RELEASE_CHANNEL",
        "LOCALIOSOUND_PACKAGE_TYPE",
    ] {
        println!("cargo:rerun-if-env-changed={key}");
    }

    let build_number = std::env::var("LOCALIOSOUND_BUILD_NUMBER")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| std::env::var("GITHUB_RUN_NUMBER").ok().filter(|s| !s.trim().is_empty()))
        .map(|s| s.trim().to_string())
        .unwrap_or_default();

    let build_date = std::env::var("LOCALIOSOUND_BUILD_DATE")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string())
        .or_else(|| {
            std::env::var("SOURCE_DATE_EPOCH")
                .ok()
                .and_then(|s| s.trim().parse::<u64>().ok())
                .map(utc_date_from_epoch)
        })
        .unwrap_or_else(|| {
            let secs = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            utc_date_from_epoch(secs)
        });

    let git_sha = std::env::var("LOCALIOSOUND_GIT_SHA")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| std::env::var("GITHUB_SHA").ok().filter(|s| !s.trim().is_empty()))
        .map(|s| s.trim().chars().take(8).collect::<String>())
        .unwrap_or_default();

    let channel = std::env::var("LOCALIOSOUND_RELEASE_CHANNEL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_else(|| {
            if build_number.is_empty() {
                "dev".to_string()
            } else {
                "stable".to_string()
            }
        });

    let package_type = std::env::var("LOCALIOSOUND_PACKAGE_TYPE")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();

    println!("cargo:rustc-env=LS_BUILD_NUMBER={build_number}");
    println!("cargo:rustc-env=LS_BUILD_DATE={build_date}");
    println!("cargo:rustc-env=LS_GIT_SHA={git_sha}");
    println!("cargo:rustc-env=LS_CHANNEL={channel}");
    println!("cargo:rustc-env=LS_PACKAGE_TYPE={package_type}");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        let bundle_version = if build_number.is_empty() {
            std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "1.0.0".to_string())
        } else {
            build_number.clone()
        };
        let plist = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n  <key>CFBundleVersion</key>\n  <string>{bundle_version}</string>\n</dict>\n</plist>\n"
        );
        let plist_path = std::path::Path::new("Info.plist");
        let existing = std::fs::read_to_string(plist_path).ok();
        if existing.as_deref() != Some(plist.as_str()) {
            let _ = std::fs::write(plist_path, plist);
        }
    }

    tauri_build::build();
}
