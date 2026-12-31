use crate::colab::{export_audiobook_colab, ColabExportResult};
use crate::db::{LlmConfigRecord, StudioDb};
use crate::providers::llm::run_llm_completion;
use crate::style::SessionStyleDna;
use crate::voice::{llm_auto_cast_segments, normalize_speech_text};
use crate::voice_db::{PronunciationRuleRecord, SpeechSegmentRecord};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProducerChatTurn {
    pub role: String, // "user" | "assistant"
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProducerActionProposal {
    pub id: String,
    pub action: String,
    pub label: String,
    pub description: String,
    pub payload: Value,
    pub requires_confirmation: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProducerChatResponse {
    pub reply: String,
    pub llm_name: String,
    pub llm_kind: String,
    pub proposed_actions: Vec<ProducerActionProposal>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProducerActionExecutionResult {
    pub ok: bool,
    pub message: String,
    pub created_id: Option<String>,
    pub navigate_to: Option<String>,
    pub fill_composer: Option<Value>,
    pub colab_export: Option<ColabExportResult>,
}

const ALLOWED_ACTIONS: &[&str] = &[
    "fill_music_prompt",
    "update_style_dna",
    "create_speech_project",
    "add_speech_segment",
    "add_pronunciation_rule",
    "run_auto_cast",
    "export_audiobook_colab",
    "navigate",
];

pub fn build_studio_context_summary(
    db: &StudioDb,
    active_section: &str,
    active_session_id: Option<&str>,
    active_speech_project_id: Option<&str>,
) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push(format!("Active Studio View: {active_section}"));

    if let Some(sid) = active_session_id {
        if let Ok(Some(sess)) = db.get_session(sid) {
            lines.push(format!(
                "Active Music Session: id='{}', title='{}', takes={}, approved={}",
                sess.id, sess.title, sess.take_count, sess.approved_count
            ));
            if let Ok(Some(dna_str)) = db.get_session_style_dna(sid) {
                if let Ok(dna) = serde_json::from_str::<SessionStyleDna>(&dna_str) {
                    lines.push(format!(
                        "  Style DNA: enabled={}, genre='{}', mood='{}', key='{}', bpm={}..{}, instruments={:?}, avoid={:?}",
                        dna.enabled,
                        dna.genre,
                        dna.mood,
                        dna.musical_key,
                        dna.bpm_min,
                        dna.bpm_max,
                        dna.instruments,
                        dna.negative_elements
                    ));
                }
            }
            if let Ok(takes) = db.list_takes(Some(sid)) {
                let sample: Vec<String> = takes
                    .iter()
                    .take(5)
                    .map(|t| {
                        format!(
                            "'{}' ({} BPM, {}s, status={})",
                            t.title_en, t.bpm, t.duration_sec, t.status
                        )
                    })
                    .collect();
                if !sample.is_empty() {
                    lines.push(format!("  Recent Takes: {}", sample.join("; ")));
                }
            }
        }
    }

    if let Ok(voices) = db.list_voice_profiles() {
        let v_summary: Vec<String> = voices
            .iter()
            .take(10)
            .map(|v| {
                format!(
                    "{} (id='{}', lang={}, kind={}, consent={})",
                    v.name, v.id, v.language, v.kind, v.consent_confirmed
                )
            })
            .collect();
        lines.push(format!("Voice Profiles ({}): {}", voices.len(), v_summary.join("; ")));
    }

    if let Some(sp_id) = active_speech_project_id {
        if let Ok(Some(proj)) = db.get_speech_project(sp_id) {
            let chapters = db.list_speech_chapters(sp_id).unwrap_or_default();
            let segments = db.list_speech_segments(sp_id).unwrap_or_default();
            let ready = segments
                .iter()
                .filter(|s| s.status == "ready" || s.status == "approved")
                .count();
            let warn = segments
                .iter()
                .filter(|s| s.status == "qa_warning" || s.status == "failed")
                .count();
            lines.push(format!(
                "Active Speech Project: id='{}', title='{}', kind='{}', lang={}->{}, chapters={}, segments={} (ready={}, warnings={})",
                proj.id,
                proj.title,
                proj.kind,
                proj.source_language,
                proj.target_language,
                chapters.len(),
                segments.len(),
                ready,
                warn
            ));
            for seg in segments.iter().take(10) {
                let preview: String = seg.target_text.chars().take(70).collect();
                lines.push(format!(
                    "  Seg [{}] speaker='{}' status={}: \"{}\"",
                    seg.id, seg.speaker_label, seg.status, preview
                ));
            }
        }
    }

    lines.join("\n")
}

pub fn parse_producer_reply(raw: &str) -> (String, Vec<ProducerActionProposal>) {
    let fence_start = "```studio-actions";
    let Some(start_idx) = raw.find(fence_start) else {
        return (raw.trim().to_string(), Vec::new());
    };
    let after_start = &raw[start_idx + fence_start.len()..];
    let Some(end_rel) = after_start.find("```") else {
        return (raw.trim().to_string(), Vec::new());
    };

    let json_block = after_start[..end_rel].trim();
    let before = raw[..start_idx].trim();
    let after = after_start[end_rel + 3..].trim();
    let visible = match (before.is_empty(), after.is_empty()) {
        (false, false) => format!("{before}\n\n{after}"),
        (false, true) => before.to_string(),
        (true, false) => after.to_string(),
        (true, true) => "Navrhl jsem následující akce ve Studiu:".to_string(),
    };

    let mut proposals: Vec<ProducerActionProposal> = Vec::new();
    if let Ok(Value::Array(items)) = serde_json::from_str::<Value>(json_block) {
        for item in items.into_iter().take(5) {
            let action = item["action"].as_str().unwrap_or("").trim().to_string();
            if !ALLOWED_ACTIONS.contains(&action.as_str()) {
                continue;
            }
            let label = item["label"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(&action)
                .to_string();
            let description = item["description"]
                .as_str()
                .unwrap_or("")
                .trim()
                .to_string();
            let payload = item.get("payload").cloned().unwrap_or_else(|| json!({}));
            let requires_confirmation = matches!(
                action.as_str(),
                "run_auto_cast" | "export_audiobook_colab" | "update_style_dna" | "create_speech_project"
            );
            proposals.push(ProducerActionProposal {
                id: format!("act_{}", Uuid::new_v4().simple()),
                action,
                label,
                description,
                payload,
                requires_confirmation,
            });
        }
    }

    (visible, proposals)
}

pub async fn run_producer_agent_chat(
    http: &reqwest::Client,
    cfg: &LlmConfigRecord,
    secret: Option<&str>,
    studio_context: &str,
    history: &[ProducerChatTurn],
    user_message: &str,
    lang: &str,
) -> Result<ProducerChatResponse, String> {
    let reply_lang = if lang == "cs" { "Czech" } else { "English" };
    let system_prompt = format!(
        "You are LocalioSound Studio's built-in AI Producer Agent (audio, music, Voice Lab, Audiobooks, Video Dubbing).\n\
         Respond concisely and practically in {reply_lang}.\n\
         Use the LIVE STUDIO CONTEXT below to give concrete, actionable production advice.\n\
         When helpful, you may ALSO propose up to 3 safe clickable Studio actions by appending ONE fenced block at the very end using EXACTLY this syntax:\n\
         ```studio-actions\n\
         [{{\"action\":\"<action_name>\",\"label\":\"Short button label\",\"description\":\"1-line what this does\",\"payload\":{{...}}}}]\n\
         ```\n\
         Allowed actions and payload schemas:\n\
         - fill_music_prompt: {{\"prompt\":\"...\",\"lyrics\":\"optional\",\"genre\":\"cinematic\",\"mood\":\"warm\",\"bpm\":110}}\n\
         - update_style_dna: {{\"session_id\":\"<id>\",\"genre\":\"...\",\"mood\":\"...\",\"bpm_min\":90,\"bpm_max\":115,\"musical_key\":\"A minor\",\"instruments\":[\"piano\"],\"negative_elements\":[\"trap hats\"]}}\n\
         - create_speech_project: {{\"title\":\"...\",\"mode\":\"audiobook\"|\"dubbing\",\"target_language\":\"en\"|\"cs\"}}\n\
         - add_speech_segment: {{\"project_id\":\"<id>\",\"speaker_label\":\"Narrator\",\"target_text\":\"...\"}}\n\
         - add_pronunciation_rule: {{\"project_id\":\"<id_or_null>\",\"pattern\":\"API\",\"replacement\":\"A P I\",\"language\":\"en\"}}\n\
         - run_auto_cast: {{\"project_id\":\"<id>\"}}\n\
         - export_audiobook_colab: {{\"project_id\":\"<id>\",\"engine_preset\":\"chatterbox\"|\"kokoro\"}}\n\
         - navigate: {{\"section\":\"studio\"|\"voices\"|\"audiobooks\"|\"dubbing\"|\"providers\"|\"library\"}}\n\
         NEVER invent IDs — use IDs from LIVE STUDIO CONTEXT. Omit the ```studio-actions block if no action is needed."
    );

    let mut prompt_buf = String::new();
    prompt_buf.push_str("=== LIVE STUDIO CONTEXT ===\n");
    prompt_buf.push_str(studio_context);
    prompt_buf.push_str("\n\n=== RECENT CONVERSATION ===\n");
    for turn in history.iter().rev().take(6).rev() {
        let role_tag = if turn.role == "assistant" { "Assistant" } else { "User" };
        let snippet: String = turn.content.chars().take(600).collect();
        prompt_buf.push_str(&format!("{role_tag}: {snippet}\n"));
    }
    prompt_buf.push_str(&format!("User: {user_message}\n"));

    let raw = run_llm_completion(http, cfg, secret, &system_prompt, &prompt_buf).await?;
    let (reply, proposed_actions) = parse_producer_reply(&raw);
    Ok(ProducerChatResponse {
        reply,
        llm_name: cfg.name.clone(),
        llm_kind: cfg.kind.clone(),
        proposed_actions,
    })
}

pub async fn execute_producer_action(
    http: &reqwest::Client,
    db_lock: &std::sync::Mutex<StudioDb>,
    media_dir: &Path,
    llm_cfg: Option<(&LlmConfigRecord, Option<&str>)>,
    action: &str,
    payload: &Value,
) -> Result<ProducerActionExecutionResult, String> {
    match action {
        "navigate" => {
            let section = payload["section"]
                .as_str()
                .unwrap_or("studio")
                .to_string();
            Ok(ProducerActionExecutionResult {
                ok: true,
                message: format!("Switched view to {section}."),
                created_id: None,
                navigate_to: Some(section),
                fill_composer: None,
                colab_export: None,
            })
        }
        "fill_music_prompt" => Ok(ProducerActionExecutionResult {
            ok: true,
            message: "Filled Music Composer with Producer Agent prompt.".into(),
            created_id: None,
            navigate_to: Some("studio".into()),
            fill_composer: Some(payload.clone()),
            colab_export: None,
        }),
        "update_style_dna" => {
            let sid = payload["session_id"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| "Missing session_id for update_style_dna.".to_string())?;
            let db = db_lock.lock().map_err(|_| "DB lock".to_string())?;
            let existing = db
                .get_session_style_dna(sid)?
                .and_then(|s| serde_json::from_str::<SessionStyleDna>(&s).ok())
                .unwrap_or_default();
            let mut dna = existing;
            dna.enabled = true;
            if let Some(g) = payload["genre"].as_str().filter(|s| !s.is_empty()) {
                dna.genre = g.to_string();
            }
            if let Some(m) = payload["mood"].as_str().filter(|s| !s.is_empty()) {
                dna.mood = m.to_string();
            }
            if let Some(k) = payload["musical_key"].as_str().filter(|s| !s.is_empty()) {
                dna.musical_key = k.to_string();
            }
            if let Some(lo) = payload["bpm_min"].as_i64() {
                dna.bpm_min = (lo as i32).clamp(40, 220);
            }
            if let Some(hi) = payload["bpm_max"].as_i64() {
                dna.bpm_max = (hi as i32).clamp(dna.bpm_min, 240);
            }
            if let Some(arr) = payload["instruments"].as_array() {
                dna.instruments = arr
                    .iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect();
            }
            if let Some(arr) = payload["negative_elements"].as_array() {
                dna.negative_elements = arr
                    .iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect();
            }
            let json_str = serde_json::to_string(&dna).map_err(|e| e.to_string())?;
            db.save_session_style_dna(sid, &json_str)?;
            Ok(ProducerActionExecutionResult {
                ok: true,
                message: format!(
                    "Updated Style DNA ({} · {} · {}–{} BPM).",
                    dna.genre, dna.mood, dna.bpm_min, dna.bpm_max
                ),
                created_id: Some(sid.to_string()),
                navigate_to: Some("studio".into()),
                fill_composer: None,
                colab_export: None,
            })
        }
        "create_speech_project" => {
            let title = payload["title"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("New Voice Project")
                .to_string();
            let raw_mode = payload["mode"].as_str().unwrap_or("audiobook");
            let kind = match raw_mode {
                "dubbing" | "video_dub" => "video_dub",
                _ => "audiobook",
            };
            let target_lang = payload["target_language"].as_str().unwrap_or("en").to_string();
            let db = db_lock.lock().map_err(|_| "DB lock".to_string())?;
            let default_vp = db.list_voice_profiles().ok().and_then(|v| v.into_iter().next().map(|p| p.id));
            let proj = db.create_speech_project(
                kind,
                &title,
                &target_lang,
                &target_lang,
                None,
                default_vp.as_deref(),
            )?;
            Ok(ProducerActionExecutionResult {
                ok: true,
                message: format!("Created {kind} project '{title}'."),
                created_id: Some(proj.id),
                navigate_to: Some(if kind == "video_dub" { "dubbing".into() } else { "audiobooks".into() }),
                fill_composer: None,
                colab_export: None,
            })
        }
        "add_speech_segment" => {
            let pid = payload["project_id"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| "Missing project_id for add_speech_segment.".to_string())?;
            let text = payload["target_text"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "Segment target_text cannot be empty.".to_string())?
                .to_string();
            let speaker = payload["speaker_label"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("Narrator")
                .to_string();
            let db = db_lock.lock().map_err(|_| "DB lock".to_string())?;
            let proj = db
                .get_speech_project(pid)?
                .ok_or_else(|| "Speech project not found.".to_string())?;
            let existing = db.list_speech_segments(pid)?;
            let next_ord = existing.iter().map(|s| s.order_index).max().unwrap_or(-1) + 1;
            let rules = db.list_pronunciation_rules(Some(pid))?;
            let norm = normalize_speech_text(&text, &proj.target_language, &rules);
            let now = Utc::now().to_rfc3339();
            let seg = SpeechSegmentRecord {
                id: format!("seg_{}", Uuid::new_v4().simple()),
                project_id: pid.to_string(),
                chapter_id: db.list_speech_chapters(pid)?.first().map(|c| c.id.clone()),
                order_index: next_ord,
                speaker_label: speaker,
                voice_profile_id: proj.default_voice_profile_id.clone(),
                source_text: text.clone(),
                target_text: text,
                normalized_text: norm,
                emotion_hint: "calm".into(),
                speed_ratio: 1.0,
                pause_after_ms: 420,
                source_start_sec: None,
                source_end_sec: None,
                target_start_sec: None,
                target_end_sec: None,
                audio_path: None,
                audio_duration_sec: None,
                peaks_hex: None,
                take_count: 0,
                active_take_index: 0,
                take_history_json: "[]".into(),
                status: "draft".into(),
                qa_wer: None,
                qa_notes: None,
                spoken_transcript: None,
                created_at: now.clone(),
                updated_at: now,
            };
            db.upsert_speech_segment(&seg)?;
            Ok(ProducerActionExecutionResult {
                ok: true,
                message: "Added new segment to speech project.".into(),
                created_id: Some(seg.id),
                navigate_to: Some(if proj.kind == "video_dub" { "dubbing".into() } else { "audiobooks".into() }),
                fill_composer: None,
                colab_export: None,
            })
        }
        "add_pronunciation_rule" => {
            let pattern = payload["pattern"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "Missing pattern for pronunciation rule.".to_string())?
                .to_string();
            let replacement = payload["replacement"]
                .as_str()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "Missing replacement for pronunciation rule.".to_string())?
                .to_string();
            let language = payload["language"].as_str().unwrap_or("en").to_string();
            let project_id = payload["project_id"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .map(String::from);
            let rule = PronunciationRuleRecord {
                id: format!("pr_{}", Uuid::new_v4().simple()),
                project_id,
                language,
                pattern: pattern.clone(),
                replacement: replacement.clone(),
                is_regex: false,
                enabled: true,
                created_at: Utc::now().to_rfc3339(),
            };
            let db = db_lock.lock().map_err(|_| "DB lock".to_string())?;
            db.upsert_pronunciation_rule(&rule)?;
            Ok(ProducerActionExecutionResult {
                ok: true,
                message: format!("Saved pronunciation rule: '{pattern}' -> '{replacement}'."),
                created_id: Some(rule.id),
                navigate_to: None,
                fill_composer: None,
                colab_export: None,
            })
        }
        "run_auto_cast" => {
            let pid = payload["project_id"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| "Missing project_id for Auto-Cast.".to_string())?;
            let (cfg, secret) = llm_cfg.ok_or_else(|| "No active LLM Co-pilot configured.".to_string())?;
            let (pairs, voices) = {
                let db = db_lock.lock().map_err(|_| "DB lock".to_string())?;
                let segs = db.list_speech_segments(pid)?;
                let voices = db.list_voice_profiles()?;
                let pairs: Vec<(String, String)> = segs
                    .iter()
                    .take(40)
                    .map(|s| (s.id.clone(), s.target_text.clone()))
                    .collect();
                (pairs, voices)
            };
            let suggestions = llm_auto_cast_segments(http, cfg, secret, &pairs).await?;
            let db = db_lock.lock().map_err(|_| "DB lock".to_string())?;
            let mut updated = 0usize;
            for sug in suggestions {
                if let Some(mut seg) = db.get_speech_segment(&sug.segment_id)? {
                    seg.speaker_label = sug.speaker.clone();
                    seg.emotion_hint = sug.emotion;
                    if !voices.is_empty() {
                        let idx = if sug.speaker.eq_ignore_ascii_case("narrator") {
                            0
                        } else {
                            sug.speaker.bytes().fold(0usize, |a, b| a.wrapping_add(b as usize))
                                % voices.len()
                        };
                        seg.voice_profile_id = Some(voices[idx].id.clone());
                    }
                    seg.updated_at = Utc::now().to_rfc3339();
                    db.upsert_speech_segment(&seg)?;
                    updated += 1;
                }
            }
            Ok(ProducerActionExecutionResult {
                ok: true,
                message: format!("Auto-Cast updated {updated} segments."),
                created_id: Some(pid.to_string()),
                navigate_to: Some("audiobooks".into()),
                fill_composer: None,
                colab_export: None,
            })
        }
        "export_audiobook_colab" => {
            let pid = payload["project_id"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| "Missing project_id for Colab export.".to_string())?;
            let engine = payload["engine_preset"].as_str().unwrap_or("chatterbox");
            let (proj, chapters, segments, profiles) = {
                let db = db_lock.lock().map_err(|_| "DB lock".to_string())?;
                let proj = db
                    .get_speech_project(pid)?
                    .ok_or_else(|| "Audiobook project not found.".to_string())?;
                let chapters = db.list_speech_chapters(pid)?;
                let segments = db.list_speech_segments(pid)?;
                let profiles = db.list_voice_profiles()?;
                (proj, chapters, segments, profiles)
            };
            let out_root = dirs::audio_dir()
                .or_else(dirs::download_dir)
                .unwrap_or_else(|| media_dir.to_path_buf())
                .join("LocalioSound Colab");
            let res = export_audiobook_colab(&proj, &chapters, &segments, &profiles, engine, &out_root)?;
            Ok(ProducerActionExecutionResult {
                ok: true,
                message: format!(
                    "Exported Google Colab notebook ({} pending segments) to {}.",
                    res.item_count, res.export_dir
                ),
                created_id: Some(pid.to_string()),
                navigate_to: Some("audiobooks".into()),
                fill_composer: None,
                colab_export: Some(res),
            })
        }
        other => Err(format!("Unsupported Producer Agent action: '{other}'.")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_studio_actions_and_filters_disallowed_ones() {
        let raw = "Tady je návrh:\n```studio-actions\n[\n  {\"action\":\"fill_music_prompt\",\"label\":\"Fill Composer\",\"description\":\"Noir piano\",\"payload\":{\"prompt\":\"warm noir piano\",\"bpm\":104}},\n  {\"action\":\"drop_database\",\"label\":\"Bad\",\"description\":\"Nope\",\"payload\":{}}\n]\n```";
        let (reply, actions) = parse_producer_reply(raw);
        assert_eq!(reply, "Tady je návrh:");
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].action, "fill_music_prompt");
        assert_eq!(actions[0].payload["bpm"], 104);
    }

    #[test]
    fn plain_reply_without_actions_passes_through() {
        let (reply, actions) = parse_producer_reply("Doporučuji nastavit BPM na 98.");
        assert_eq!(reply, "Doporučuji nastavit BPM na 98.");
        assert!(actions.is_empty());
    }
}
