use super::*;
use std::path::Path;
use std::sync::Arc;
use tauri::Manager;

struct Studio(AppState, String);
impl Drop for Studio {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0.media_dir);
    }
}

impl Studio {
    fn new() -> Self {
        let db = StudioDb::open_in_memory().unwrap();
        let session = db.create_session("Regression", "", None).unwrap();
        let media_dir = std::env::temp_dir().join(format!("studio-audit-{}", Uuid::new_v4()));
        fs::create_dir_all(media_dir.join(&session.id)).unwrap();
        Self(
            AppState {
                db: Arc::new(Mutex::new(db)),
                http: build_safe_http_client(),
                media_dir,
                cloud_url: "http://127.0.0.1:1".into(),
                mcp: Arc::new(mcp::McpRuntime::new()),
                app_handle: Arc::new(Mutex::new(None)),
            },
            session.id,
        )
    }

    fn track(&self, id: &str, origin: &str) -> TakeRecord {
        let mut take = tests::sample_take(&self.1);
        let path = self.0.media_dir.join(&self.1).join(format!("{id}.wav"));
        let samples: Vec<_> = (0..48000)
            .map(|i| (i as f64 * 0.06).sin() * 0.125)
            .collect();
        let wav = audio::encode_stereo_f64_to_wav(48000, &samples, &samples, "m1", id);
        take.id = id.into();
        take.provider_origin = origin.into();
        take.duration_sec = 1;
        take.sha256 = Some(compute_bytes_sha256(&wav));
        take.file_path = Some(path.to_string_lossy().into());
        fs::write(&path, wav).unwrap();
        self.0.db.lock().unwrap().insert_take(&take).unwrap();
        take
    }
}

#[test]
fn audible_sources_restrict_mixes_and_masters_even_with_ai_metadata() {
    let studio = Studio::new();
    let music = studio.track("music", "local:acestep-mps");
    let voice = studio.track("speech", "voice:local-speech");
    let mut mixer: MixerState = serde_json::from_value(serde_json::json!({
        "target_sample_rate": 48000,
        "channels": [
            {"id":"a", "label":"A", "file_path":music.file_path},
            {"id":"b", "label":"B", "file_path":voice.file_path}
        ]
    }))
    .unwrap();
    let render = |mixer: &MixerState| {
        render_mixer_take(
            &studio.0,
            studio.1.clone(),
            Some(music.id.clone()),
            mixer.clone(),
            None,
        )
        .unwrap()
        .0
    };
    let eligible = |t: &TakeRecord| {
        sync::check_public_eligibility_chain(&studio.0.db.lock().unwrap(), t).is_ok()
    };
    assert!(eligible(&music));
    assert!(!eligible(&voice));
    let mixed = render(&mixer);
    assert_eq!(mixed.provider_origin, "private:multitrack-mix");
    let saved = studio
        .0
        .db
        .lock()
        .unwrap()
        .get_take(&mixed.id)
        .unwrap()
        .unwrap();
    assert_eq!(saved.mix_sources.len(), 2);
    assert_eq!(saved.mix_sources[1].take_id.as_deref(), Some("speech"));
    assert!(!eligible(&saved));
    let master =
        apply_mastering_chain_core(&studio.0, saved.id, -16.0, false, false, None, None).unwrap();
    assert!(!eligible(&master));
    mixer.channels[1].mute = true;
    let mut clean = render(&mixer);
    assert!(eligible(&clean));
    assert_eq!(clean.mix_sources.len(), 1);
    clean.mix_sources.clear(); // legacy bounce, no evidence of active channels
    assert!(!eligible(&clean));
    mixer.channels[1].mute = false;
    mixer.channels[0].solo = true;
    assert!(eligible(&render(&mixer)));
    fs::copy(voice.file_path.unwrap(), music.file_path.unwrap()).unwrap();
    assert!(!eligible(&render(&mixer)));
}

#[test]
fn mastering_preview_uses_scoped_media_and_only_releases_preview_files() {
    let studio = Studio::new();
    let music = studio.track("music", "local:acestep-mps");
    let mut ctx = tauri::test::mock_context(tauri::test::noop_assets());
    *ctx.config_mut() = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
    let app = tauri::test::mock_builder().build(ctx).unwrap();
    app.manage(studio.0.clone());
    let path =
        render_mastering_preview_cmd(app.state(), music.id, -16.0, false, false, 0.1, 0.1).unwrap();
    assert!(Path::new(&path).is_file());
    assert!(valid_preview_path(&studio.0.media_dir, Path::new(&path)));
    // Project the relative path onto the normal media root without touching the user's library.
    let relative = Path::new(&path).strip_prefix(&studio.0.media_dir).unwrap();
    assert!(app
        .asset_protocol_scope()
        .is_allowed(resolve_data_dir().join("media").join(relative)));
    assert!(discard_mastering_preview_cmd(app.state(), music.file_path.clone().unwrap()).is_err());
    discard_mastering_preview_cmd(app.state(), path.clone()).unwrap();
    assert!(!Path::new(&path).exists());
    assert!(Path::new(&music.file_path.unwrap()).exists());
}
