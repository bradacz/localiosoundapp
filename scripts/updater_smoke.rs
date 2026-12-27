// Copied to src-tauri/tests in the private CI job. The only trusted TLS root
// added here is the ephemeral certificate of that job's loopback server.
use reqwest_updater::Certificate;
use std::{env, fs, path::PathBuf};
use tauri_plugin_updater::UpdaterExt;

#[tokio::test]
async fn signed_release_download() {
    let required = |key| env::var(key).expect(key);
    let root = PathBuf::from(required("STUDIO_TEST_ROOT"));
    let target = required("STUDIO_TEST_TARGET");
    let public_key = fs::read_to_string(root.join("updater.pub")).unwrap();
    let endpoint = required("STUDIO_TEST_ENDPOINT");
    let certificate = Certificate::from_pem(&fs::read(root.join("https.crt")).unwrap()).unwrap();

    let mut context = tauri::test::mock_context(tauri::test::noop_assets());
    context.package_info_mut().version = "1.0.99".parse().unwrap();
    context.config_mut().plugins.0.insert(
        "updater".into(),
        serde_json::json!({"pubkey": public_key.trim()}),
    );
    let app = tauri::test::mock_builder()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .build(context)
        .unwrap();

    let build = |location: &str, key: &str| {
        app.updater_builder()
            .target(&target)
            .endpoints(vec![format!("{endpoint}/{location}").parse().unwrap()])
            .unwrap()
            .pubkey(key.trim())
            .configure_client({
                let certificate = certificate.clone();
                move |client| client.add_root_certificate(certificate.clone())
            })
            .executable_path(root.join("installed.AppImage"))
            .build()
            .unwrap()
    };

    let update = build("latest.json", &public_key).check().await.unwrap().unwrap();
    assert_eq!(update.current_version, "1.0.99");
    assert_eq!(update.version, "1.1.0");
    let payload = update.download(|_, _| {}, || {}).await.unwrap();
    assert_eq!(payload, fs::read(root.join("installer")).unwrap());

    let invalid = build("tampered.json", &public_key).check().await.unwrap().unwrap();
    assert!(matches!(
        invalid.download(|_, _| {}, || {}).await,
        Err(tauri_plugin_updater::Error::Minisign(_))
    ));

    let current = build("current.json", &public_key).check().await.unwrap();
    assert!(current.is_none(), "must not offer the installed version again");

    #[cfg(target_os = "linux")]
    if target.starts_with("linux-") {
        let installed = root.join("installed.AppImage");
        assert_ne!(fs::read(&installed).unwrap(), payload);
        update.install(&payload).unwrap();
        assert_eq!(fs::read(installed).unwrap(), payload, "AppImage was not replaced");
    }

    println!("{target}: newer release found and downloaded, signature checked, tampering rejected");
}
