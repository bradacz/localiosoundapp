use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    LocaliosoundCloud,
    RunpodServerless,
    FalAi,
    Replicate,
    GoogleLyria,
    ElevenlabsMusic,
    SunoGateway,
    LocalAcestep,
    ComfyuiLocal,
    LocalCli,
    CustomHttp,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderCapabilities {
    pub billing_mode: String,
    pub execution_mode: String,
    pub duration_mode: String,
    pub allowed_durations_sec: Option<Vec<i32>>,
    pub min_duration_sec: i32,
    pub max_duration_sec: i32,
    pub supports_vocals: bool,
    pub supports_lyrics: bool,
    pub supported_vocal_languages: Vec<String>,
    pub supports_bpm: bool,
    pub supports_seed: bool,
    pub supports_negative_prompt: bool,
    pub supports_reference_audio: bool,
    pub supports_continuation: bool,
    pub supports_cancel: bool,
    pub max_batch_size: i32,
    pub output_formats: Vec<String>,
}

#[allow(dead_code)]
pub fn is_local_provider(kind: &ProviderKind) -> bool {
    matches!(
        kind,
        ProviderKind::LocalAcestep | ProviderKind::ComfyuiLocal | ProviderKind::LocalCli
    )
}

pub fn is_vertex_lyria(model_id: Option<&str>, base_url: Option<&str>) -> bool {
    let url_lower = base_url.unwrap_or("").trim().to_ascii_lowercase();
    if url_lower.contains(":predict") || url_lower.contains("aiplatform.googleapis.com") {
        return true;
    }
    let model_lower = model_id.unwrap_or("").trim().to_ascii_lowercase();
    model_lower == "lyria-002"
}

pub fn provider_sends_reference_audio(
    kind: &ProviderKind,
    model_id: Option<&str>,
    base_url: Option<&str>,
) -> bool {
    match kind {
        ProviderKind::LocalAcestep | ProviderKind::RunpodServerless => true,
        ProviderKind::GoogleLyria => {
            if is_vertex_lyria(model_id, base_url) {
                return false;
            }
            let model_lower = model_id.unwrap_or("").trim().to_ascii_lowercase();
            model_lower.is_empty() || model_lower.starts_with("lyria-4")
        }
        _ => false,
    }
}

pub fn google_lyria_capabilities(
    model_id: Option<&str>,
    base_url: Option<&str>,
) -> ProviderCapabilities {
    if is_vertex_lyria(model_id, base_url) {
        return ProviderCapabilities {
            billing_mode: "byok_cloud".into(),
            execution_mode: "sync_json_url".into(),
            duration_mode: "fixed_list".into(),
            allowed_durations_sec: Some(vec![30]),
            min_duration_sec: 30,
            max_duration_sec: 30,
            supports_vocals: false,
            supports_lyrics: false,
            supported_vocal_languages: vec![],
            supports_bpm: false,
            supports_seed: true,
            supports_negative_prompt: true,
            supports_reference_audio: false,
            supports_continuation: false,
            supports_cancel: false,
            max_batch_size: 2,
            output_formats: vec!["wav".into()],
        };
    }

    let model_lower = model_id.unwrap_or("lyria-4").trim().to_ascii_lowercase();
    let langs = vec![
        "en".into(),
        "cs".into(),
        "sk".into(),
        "de".into(),
        "es".into(),
        "fr".into(),
        "other".into(),
    ];

    if model_lower.contains("clip") {
        ProviderCapabilities {
            billing_mode: "byok_cloud".into(),
            execution_mode: "sync_json_url".into(),
            duration_mode: "fixed_list".into(),
            allowed_durations_sec: Some(vec![30]),
            min_duration_sec: 30,
            max_duration_sec: 30,
            supports_vocals: true,
            supports_lyrics: true,
            supported_vocal_languages: langs,
            supports_bpm: true,
            supports_seed: false,
            supports_negative_prompt: true,
            supports_reference_audio: false,
            supports_continuation: false,
            supports_cancel: false,
            max_batch_size: 2,
            output_formats: vec!["mp3".into(), "wav".into()],
        }
    } else if model_lower.starts_with("lyria-3.5") || model_lower.starts_with("lyria-3-pro") {
        ProviderCapabilities {
            billing_mode: "byok_cloud".into(),
            execution_mode: "sync_json_url".into(),
            duration_mode: "range".into(),
            allowed_durations_sec: None,
            min_duration_sec: 15,
            max_duration_sec: 180,
            supports_vocals: true,
            supports_lyrics: true,
            supported_vocal_languages: langs,
            supports_bpm: true,
            supports_seed: false,
            supports_negative_prompt: true,
            supports_reference_audio: false,
            supports_continuation: false,
            supports_cancel: false,
            max_batch_size: 2,
            output_formats: vec!["mp3".into(), "wav".into()],
        }
    } else {
        ProviderCapabilities {
            billing_mode: "byok_cloud".into(),
            execution_mode: "sync_json_url".into(),
            duration_mode: "range".into(),
            allowed_durations_sec: None,
            min_duration_sec: 45,
            max_duration_sec: 300,
            supports_vocals: true,
            supports_lyrics: true,
            supported_vocal_languages: langs,
            supports_bpm: true,
            supports_seed: false,
            supports_negative_prompt: true,
            supports_reference_audio: true,
            supports_continuation: true,
            supports_cancel: false,
            max_batch_size: 2,
            output_formats: vec!["mp3".into(), "wav".into()],
        }
    }
}

pub fn effective_capabilities_for_provider(
    kind: &ProviderKind,
    model_id: Option<&str>,
    base_url: Option<&str>,
    config_json: &str,
    stored: Option<ProviderCapabilities>,
) -> ProviderCapabilities {
    if matches!(kind, ProviderKind::LocaliosoundCloud) {
        return default_capabilities(kind);
    }

    let defaults = default_capabilities(kind);
    let mut caps = if matches!(kind, ProviderKind::GoogleLyria) {
        google_lyria_capabilities(model_id, base_url)
    } else {
        let mut c = stored.unwrap_or_else(|| defaults.clone());
        if c.duration_mode == "range" {
            c.max_duration_sec = c.max_duration_sec.max(defaults.max_duration_sec);
        }
        c
    };

    if caps.duration_mode == "range" {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(config_json) {
            if let Some(override_max) = val.get("max_duration_sec").and_then(|v| v.as_i64()) {
                if override_max > 0 {
                    let min_bound = caps.min_duration_sec.max(10);
                    caps.max_duration_sec = (override_max as i32).clamp(min_bound, 1800);
                }
            }
        }
    }

    caps.supports_reference_audio = provider_sends_reference_audio(kind, model_id, base_url);
    caps
}

pub fn default_distribution_rights(kind: &ProviderKind) -> &'static str {
    match kind {
        ProviderKind::LocaliosoundCloud
        | ProviderKind::RunpodServerless
        | ProviderKind::LocalAcestep
        | ProviderKind::ComfyuiLocal
        | ProviderKind::FalAi
        | ProviderKind::Replicate
        | ProviderKind::GoogleLyria => "eligible_for_public_library",
        ProviderKind::ElevenlabsMusic
        | ProviderKind::SunoGateway
        | ProviderKind::LocalCli
        | ProviderKind::CustomHttp => "private_library_only",
    }
}

pub fn provider_origin_tag(kind: &ProviderKind) -> &'static str {
    match kind {
        ProviderKind::LocaliosoundCloud => "localiosound-cloud",
        ProviderKind::RunpodServerless => "byok:runpod-acestep",
        ProviderKind::FalAi => "byok:fal-acestep",
        ProviderKind::Replicate => "byok:replicate-acestep",
        ProviderKind::GoogleLyria => "byok:lyria",
        ProviderKind::ElevenlabsMusic => "byok:elevenlabs",
        ProviderKind::SunoGateway => "byok:suno-gateway",
        ProviderKind::LocalAcestep => "local:acestep-mps",
        ProviderKind::ComfyuiLocal => "local:comfyui-acestep",
        ProviderKind::LocalCli => "local:cli",
        ProviderKind::CustomHttp => "custom:http",
    }
}

pub fn default_capabilities(kind: &ProviderKind) -> ProviderCapabilities {
    match kind {
        ProviderKind::LocaliosoundCloud => ProviderCapabilities {
            billing_mode: "localiosound_credits".into(),
            execution_mode: "async_poll".into(),
            duration_mode: "fixed_list".into(),
            allowed_durations_sec: Some(vec![15, 30]),
            min_duration_sec: 15,
            max_duration_sec: 30,
            supports_vocals: true,
            supports_lyrics: true,
            supported_vocal_languages: vec!["en".into()],
            supports_bpm: true,
            supports_seed: true,
            supports_negative_prompt: false,
            supports_reference_audio: false,
            supports_continuation: false,
            supports_cancel: true,
            max_batch_size: 2,
            output_formats: vec!["wav".into()],
        },
        ProviderKind::RunpodServerless | ProviderKind::LocalAcestep => ProviderCapabilities {
            billing_mode: if matches!(kind, ProviderKind::LocalAcestep) {
                "local_free".into()
            } else {
                "byok_cloud".into()
            },
            execution_mode: if matches!(kind, ProviderKind::LocalAcestep) {
                "sync_binary".into()
            } else {
                "async_poll".into()
            },
            duration_mode: "range".into(),
            allowed_durations_sec: None,
            min_duration_sec: 5,
            max_duration_sec: 600,
            supports_vocals: true,
            supports_lyrics: true,
            supported_vocal_languages: vec!["en".into(), "cs".into(), "sk".into(), "de".into(), "es".into(), "fr".into(), "other".into()],
            supports_bpm: true,
            supports_seed: true,
            supports_negative_prompt: true,
            supports_reference_audio: true,
            supports_continuation: true,
            supports_cancel: matches!(kind, ProviderKind::RunpodServerless),
            max_batch_size: 4,
            output_formats: vec!["wav".into(), "flac".into()],
        },
        ProviderKind::ComfyuiLocal => ProviderCapabilities {
            billing_mode: "local_free".into(),
            execution_mode: "websocket".into(),
            duration_mode: "range".into(),
            allowed_durations_sec: None,
            min_duration_sec: 5,
            max_duration_sec: 600,
            supports_vocals: true,
            supports_lyrics: true,
            supported_vocal_languages: vec!["en".into(), "cs".into(), "other".into()],
            supports_bpm: true,
            supports_seed: true,
            supports_negative_prompt: true,
            supports_reference_audio: false,
            supports_continuation: true,
            supports_cancel: false,
            max_batch_size: 4,
            output_formats: vec!["wav".into(), "flac".into()],
        },
        ProviderKind::GoogleLyria => google_lyria_capabilities(Some("lyria-4"), None),
        ProviderKind::ElevenlabsMusic => ProviderCapabilities {
            billing_mode: "byok_cloud".into(),
            execution_mode: "sync_binary".into(),
            duration_mode: "range".into(),
            allowed_durations_sec: None,
            min_duration_sec: 5,
            max_duration_sec: 300,
            supports_vocals: true,
            supports_lyrics: true,
            supported_vocal_languages: vec!["en".into(), "cs".into(), "de".into(), "es".into(), "fr".into(), "other".into()],
            supports_bpm: false,
            supports_seed: false,
            supports_negative_prompt: false,
            supports_reference_audio: false,
            supports_continuation: false,
            supports_cancel: false,
            max_batch_size: 2,
            output_formats: vec!["mp3".into(), "wav".into()],
        },
        ProviderKind::FalAi | ProviderKind::Replicate | ProviderKind::SunoGateway => ProviderCapabilities {
            billing_mode: "byok_cloud".into(),
            execution_mode: "async_poll".into(),
            duration_mode: "range".into(),
            allowed_durations_sec: None,
            min_duration_sec: 10,
            max_duration_sec: 480,
            supports_vocals: true,
            supports_lyrics: true,
            supported_vocal_languages: vec!["en".into(), "cs".into(), "other".into()],
            supports_bpm: true,
            supports_seed: true,
            supports_negative_prompt: false,
            supports_reference_audio: false,
            supports_continuation: matches!(kind, ProviderKind::SunoGateway),
            supports_cancel: true,
            max_batch_size: 4,
            output_formats: vec!["wav".into(), "mp3".into()],
        },
        ProviderKind::LocalCli => ProviderCapabilities {
            billing_mode: "local_free".into(),
            execution_mode: "sync_binary".into(),
            duration_mode: "range".into(),
            allowed_durations_sec: None,
            min_duration_sec: 5,
            max_duration_sec: 1200,
            supports_vocals: true,
            supports_lyrics: true,
            supported_vocal_languages: vec!["en".into(), "cs".into(), "other".into()],
            supports_bpm: true,
            supports_seed: true,
            supports_negative_prompt: true,
            supports_reference_audio: false,
            supports_continuation: false,
            supports_cancel: false,
            max_batch_size: 4,
            output_formats: vec!["wav".into(), "flac".into()],
        },
        ProviderKind::CustomHttp => ProviderCapabilities {
            billing_mode: "byok_cloud".into(),
            execution_mode: "sync_json_url".into(),
            duration_mode: "range".into(),
            allowed_durations_sec: None,
            min_duration_sec: 5,
            max_duration_sec: 1200,
            supports_vocals: true,
            supports_lyrics: true,
            supported_vocal_languages: vec!["en".into(), "cs".into(), "other".into()],
            supports_bpm: true,
            supports_seed: true,
            supports_negative_prompt: true,
            supports_reference_audio: false,
            supports_continuation: false,
            supports_cancel: false,
            max_batch_size: 4,
            output_formats: vec!["wav".into(), "flac".into(), "mp3".into()],
        },
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerateTrackRequest {
    pub prompt: String,
    pub lyrics: Option<String>,
    pub negative_prompt: Option<String>,
    pub genre: String,
    pub mood: String,
    pub bpm: i32,
    pub duration_sec: i32,
    pub voice: String,
    pub vocal_language: String,
    pub voiceover_safe: bool,
    pub seed: i64,
    pub demo_fallback: bool,
    pub musical_key: Option<String>,
    pub reference_audio_path: Option<String>,
    pub style_strength: Option<f64>,
    pub sections_prompt: Option<String>,
    pub generation_mode: String, // "generate" | "inpaint" | "extend" | "loop"
    pub source_audio_path: Option<String>,
    pub inpaint_start_sec: Option<f64>,
    pub inpaint_end_sec: Option<f64>,
    pub energy_level: Option<i32>,
    pub role_hint: Option<String>,
    #[serde(default)]
    pub idempotency_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerateTrackOutput {
    pub bytes: Vec<u8>,
    pub audio_format: String,
    pub model_revision: String,
    pub external_job_id: Option<String>,
    pub is_demo: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectionTestResult {
    pub ok: bool,
    pub latency_ms: u128,
    pub status_code: Option<u16>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderCreditsInfo {
    pub provider_id: String,
    pub supported: bool,
    pub status: String, // "ok" | "not_configured" | "unsupported" | "error"
    pub badge_text: Option<String>,
    pub remaining: Option<f64>,
    pub limit: Option<f64>,
    pub unit: Option<String>,
    pub billing_url: Option<String>,
    pub local_take_count: i64,
    pub local_total_sec: i64,
    pub checked_at: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderBlueprint {
    pub schema_version: u32,
    pub kind: ProviderKind,
    pub name: String,
    pub base_url: Option<String>,
    pub model_id: Option<String>,
    pub endpoint_id: Option<String>,
    pub distribution_rights: String,
    pub config_json: String,
    pub capabilities: ProviderCapabilities,
}
