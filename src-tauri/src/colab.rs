use crate::audio::{analyze_wav_qa, extract_wav_peaks_hex, is_valid_pcm_wav, DEFAULT_WAVEFORM_PEAK_BINS};
use crate::db::StudioDb;
use crate::voice::SpeechTakeHistoryEntry;
use crate::voice_db::{
    SpeechChapterRecord, SpeechProjectRecord, SpeechSegmentRecord, VoiceProfileRecord,
    VoiceTrainingJobRecord,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColabExportResult {
    pub export_dir: String,
    pub notebook_path: String,
    pub bundle_zip_path: String,
    pub item_count: usize,
    pub estimated_gpu_minutes: i32,
    pub colab_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColabCheckpointImportResult {
    pub voice_profile_id: String,
    pub checkpoint_path: String,
    pub training_job_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColabAudiobookImportResult {
    pub project_id: String,
    pub imported_count: usize,
    pub skipped_count: usize,
    pub warnings: Vec<String>,
}

fn sanitize_slug(raw: &str) -> String {
    let s: String = raw
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' })
        .collect();
    let compact: String = s
        .split('_')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    let trimmed: String = compact.chars().take(40).collect();
    if trimmed.is_empty() {
        "localiosound_export".into()
    } else {
        trimmed
    }
}

fn quiet_cmd(program: &str) -> Command {
    #[cfg_attr(not(target_os = "windows"), allow(unused_mut))]
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd
}

pub fn create_zip_from_dir(source_dir: &Path, dest_zip: &Path) -> Result<(), String> {
    if dest_zip.exists() {
        let _ = fs::remove_file(dest_zip);
    }
    if let Some(parent) = dest_zip.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Cannot create zip parent dir: {e}"))?;
    }
    let abs_dest = if dest_zip.is_absolute() {
        dest_zip.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|e| e.to_string())?
            .join(dest_zip)
    };

    let status = if cfg!(target_os = "windows") {
        let src_glob = format!("{}\\*", source_dir.display());
        quiet_cmd("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "Compress-Archive -Path $args[0] -DestinationPath $args[1] -Force",
                &src_glob,
                &abs_dest.to_string_lossy(),
            ])
            .status()
            .map_err(|e| format!("Failed to run PowerShell Compress-Archive: {e}"))?
    } else {
        quiet_cmd("zip")
            .current_dir(source_dir)
            .args(["-r", "-q", &abs_dest.to_string_lossy(), "."])
            .status()
            .map_err(|e| format!("Failed to run zip command: {e}"))?
    };

    if !status.success() || !abs_dest.exists() {
        return Err("Failed to package Colab ZIP bundle.".to_string());
    }
    Ok(())
}

pub fn extract_zip_to_dir(zip_path: &Path, dest_dir: &Path) -> Result<(), String> {
    // Pre-flight Zip-Slip check on Unix via `unzip -Z1` before unpacking any entries
    #[cfg(not(target_os = "windows"))]
    {
        let list_out = quiet_cmd("unzip")
            .args(["-Z1", &zip_path.to_string_lossy()])
            .output()
            .map_err(|e| format!("Failed to inspect ZIP archive: {e}"))?;
        if !list_out.status.success() {
            return Err("Invalid or unreadable ZIP archive.".to_string());
        }
        let listing = String::from_utf8_lossy(&list_out.stdout);
        for raw_entry in listing.lines() {
            let entry = raw_entry.trim();
            if entry.is_empty() {
                continue;
            }
            let p = Path::new(entry);
            if p.is_absolute()
                || entry.starts_with('/')
                || entry.starts_with('\\')
                || p.components().any(|c| matches!(c, Component::ParentDir))
            {
                return Err(format!(
                    "Security check: rejected unsafe path traversal entry '{entry}' in ZIP archive."
                ));
            }
        }
    }

    fs::create_dir_all(dest_dir).map_err(|e| format!("Cannot create unpack dir: {e}"))?;
    let status = if cfg!(target_os = "windows") {
        quiet_cmd("powershell")
            .args([
                "-NoProfile",
                "-Command",
                "Expand-Archive -Path $args[0] -DestinationPath $args[1] -Force",
                &zip_path.to_string_lossy(),
                &dest_dir.to_string_lossy(),
            ])
            .status()
            .map_err(|e| format!("Failed to unpack ZIP: {e}"))?
    } else {
        quiet_cmd("unzip")
            .args([
                "-o",
                "-q",
                &zip_path.to_string_lossy(),
                "-d",
                &dest_dir.to_string_lossy(),
            ])
            .status()
            .map_err(|e| format!("Failed to run unzip: {e}"))?
    };
    if !status.success() {
        return Err("Could not unpack ZIP archive.".to_string());
    }
    Ok(())
}

fn md_cell(lines: Vec<&str>) -> serde_json::Value {
    let src: Vec<String> = lines
        .into_iter()
        .enumerate()
        .map(|(i, l)| if i == 0 { l.to_string() } else { format!("\n{l}") })
        .collect();
    json!({
        "cell_type": "markdown",
        "metadata": {},
        "source": src,
    })
}

fn code_cell(code: &str) -> serde_json::Value {
    let raw_lines: Vec<&str> = code.lines().collect();
    let len = raw_lines.len();
    let src: Vec<String> = raw_lines
        .into_iter()
        .enumerate()
        .map(|(i, l)| if i + 1 < len { format!("{l}\n") } else { l.to_string() })
        .collect();
    json!({
        "cell_type": "code",
        "execution_count": null,
        "metadata": {},
        "outputs": [],
        "source": src,
    })
}

fn wrap_colab_notebook(title: &str, cells: Vec<serde_json::Value>) -> String {
    let nb = json!({
        "nbformat": 4,
        "nbformat_minor": 5,
        "metadata": {
            "colab": {
                "name": title,
                "provenance": [],
                "gpuType": "L4"
            },
            "kernelspec": {
                "name": "python3",
                "display_name": "Python 3"
            },
            "language_info": {
                "name": "python"
            },
            "accelerator": "GPU"
        },
        "cells": cells
    });
    serde_json::to_string_pretty(&nb).unwrap_or_else(|_| "{}".into())
}

pub fn build_voice_lora_notebook(
    voice_name: &str,
    voice_id: &str,
    language: &str,
    clip_count: usize,
) -> String {
    let safe_name = voice_name.replace('"', "'");
    let header = md_cell(vec![
        &format!("# LocalioSound Studio · Multi-clip speaker adapter ({safe_name})"),
        "",
        "Prepared automatically by **LocalioSound Studio** for **Google Colab GPU (L4 / A100)** — ideal for your **Google AI Pro** monthly Colab Compute Units.",
        "",
        "### Quick Start",
        "1. In Google Colab, open **Runtime → Change runtime type → Hardware accelerator: L4 GPU (or A100)**.",
        "2. Run **Cell 1** to verify GPU and install packages.",
        "3. Run **Cell 2** and upload `voice_dataset.zip` (generated right next to this notebook).",
        "4. Run **Cell 3** to average the speaker embeddings from your clips.",
        "5. Run **Cell 4** to test your voice and download `trained_voice_adapter.zip` back into LocalioSound Studio (**Voice Lab → Import Colab Checkpoint**).",
        "",
        &format!("- **Voice ID:** `{voice_id}`  |  **Language:** `{language}`  |  **Clips:** `{clip_count}`"),
    ]);

    let cell_env = code_cell(
        r#"# 1. Verify Google Colab GPU & install Chatterbox + audio tooling
!nvidia-smi
!pip install -q --upgrade chatterbox-tts torchaudio soundfile safetensors tqdm
import torch
print("CUDA available:", torch.cuda.is_available(), "| Device:", torch.cuda.get_device_name(0) if torch.cuda.is_available() else "CPU")
"#,
    );

    let cell_upload = code_cell(
        r#"# 2. Upload voice_dataset.zip exported by LocalioSound Studio
import os, zipfile, json
from pathlib import Path

WORK_DIR = Path("/content/localiosound_voice")
WORK_DIR.mkdir(parents=True, exist_ok=True)

zip_path = WORK_DIR / "voice_dataset.zip"
if not zip_path.exists():
    try:
        from google.colab import files
        uploaded = files.upload()
        for fname, data in uploaded.items():
            if fname.endswith(".zip"):
                zip_path.write_bytes(data)
                break
    except ImportError:
        raise RuntimeError("Place voice_dataset.zip inside /content/localiosound_voice/ first.")

with zipfile.ZipFile(zip_path, "r") as zf:
    zf.extractall(WORK_DIR)

wavs = sorted(WORK_DIR.rglob("*.wav"))
print(f"Unpacked {len(wavs)} WAV clips ready for speaker conditioning.")
for p in wavs[:5]:
    print(" -", p.name)
"#,
    );

    let encoded_id = json!(voice_id);
    let encoded_name = json!(voice_name);
    let encoded_language = json!(language);
    let cell_train = code_cell(&format!(
        r#"# 3. Extract multi-clip averaged speaker conditioning
import json, time
import torch
import torchaudio
from pathlib import Path
from tqdm import tqdm

DEVICE = "cuda" if torch.cuda.is_available() else "cpu"
VOICE_ID = {encoded_id}
VOICE_NAME = {encoded_name}
LANGUAGE = {encoded_language}

WORK_DIR = Path("/content/localiosound_voice")
OUT_DIR = Path("/content/localiosound_output")
OUT_DIR.mkdir(parents=True, exist_ok=True)

if LANGUAGE.lower() in ("en", "en-us", "en-gb"):
    from chatterbox.tts import ChatterboxTTS
    model = ChatterboxTTS.from_pretrained(device=DEVICE)
    is_multilingual = False
else:
    from chatterbox.mtl_tts import ChatterboxMultilingualTTS
    model = ChatterboxMultilingualTTS.from_pretrained(device=DEVICE)
    is_multilingual = True

wav_files = sorted([p for p in WORK_DIR.rglob("*.wav") if p.stat().st_size > 16000])
assert len(wav_files) > 0, "No valid WAV clips found in dataset."

# Build multi-clip averaged speaker conditioning
t3_embs = []
ve_embs = []
ref_conds = None

for idx, wav_path in enumerate(tqdm(wav_files[:64], desc="Encoding voice clips")):
    model.prepare_conditionals(str(wav_path), exaggeration=0.55)
    conds = model.conds
    if ref_conds is None:
        ref_conds = conds
    if hasattr(conds, "t3") and hasattr(conds.t3, "speaker_emb") and conds.t3.speaker_emb is not None:
        t3_embs.append(conds.t3.speaker_emb.detach().cpu().float())
    if hasattr(conds, "gen") and isinstance(conds.gen, dict) and "embedding" in conds.gen:
        ve_embs.append(conds.gen["embedding"].detach().cpu().float())

if ref_conds is not None and t3_embs:
    avg_t3 = torch.stack(t3_embs, dim=0).mean(dim=0)
    ref_conds.t3.speaker_emb = avg_t3.to(DEVICE)
if ref_conds is not None and ve_embs:
    avg_ve = torch.stack(ve_embs, dim=0).mean(dim=0)
    ref_conds.gen["embedding"] = avg_ve.to(DEVICE)

model.conds = ref_conds
assert t3_embs and ve_embs, "This Chatterbox version does not expose both speaker embeddings."
adapter_path = OUT_DIR / "speaker_adapter.json"
adapter = {{
    "schema_version": 1,
    "voice_id": VOICE_ID,
    "multilingual": is_multilingual,
    "speaker_embedding": avg_t3.flatten().tolist(),
    "generator_embedding": avg_ve.flatten().tolist(),
}}
adapter_path.write_text(json.dumps(adapter, allow_nan=False))
print("Saved multi-clip voice adapter:", adapter_path)
"#
    ));

    let cell_test_download = code_cell(
        r#"# 4. Preview sample & download trained_voice_adapter.zip back to LocalioSound Studio
import zipfile
from IPython.display import Audio, display
import soundfile as sf

SAMPLE_TEXT = "The harbor was quiet except for the wind tapping gently against the cranes." if LANGUAGE.startswith("en") else "Přístav byl tichý, jen vítr lehce klepal do starých jeřábů."
gen_kwargs = {"exaggeration": 0.55}
if is_multilingual:
    gen_kwargs["language_id"] = LANGUAGE[:2]

wav_tensor = model.generate(SAMPLE_TEXT, **gen_kwargs)
sample_out = OUT_DIR / "preview_sample.wav"
sf.write(str(sample_out), wav_tensor.squeeze().cpu().numpy(), model.sr)
display(Audio(str(sample_out)))

bundle_out = Path("/content/trained_voice_adapter.zip")
with zipfile.ZipFile(bundle_out, "w", zipfile.ZIP_DEFLATED) as zf:
    for f in [adapter_path, sample_out]:
        zf.write(f, f.name)

print("Ready to import into LocalioSound Studio:", bundle_out)
try:
    from google.colab import files
    files.download(str(bundle_out))
except ImportError:
    pass
"#
    );

    wrap_colab_notebook(
        &format!("LocalioSound_Speaker_Adapter_{}.ipynb", sanitize_slug(voice_name)),
        vec![header, cell_env, cell_upload, cell_train, cell_test_download],
    )
}

pub fn build_audiobook_colab_notebook(
    project_title: &str,
    project_id: &str,
    engine_preset: &str,
    pending_count: usize,
) -> String {
    let safe_title = project_title.replace('"', "'");
    let use_kokoro = engine_preset.eq_ignore_ascii_case("kokoro");
    let engine_label = if use_kokoro {
        "Kokoro-82M (Fast Neural TTS)"
    } else {
        "Chatterbox TTS (Zero-Shot Cloned Voices)"
    };

    let header = md_cell(vec![
        &format!("# LocalioSound Studio · Colab GPU Audiobook Batch Render ({safe_title})"),
        "",
        &format!("Engine: **{engine_label}** · Pending segments: **{pending_count}** · Project ID: `{project_id}`"),
        "",
        "### How to run with your Google AI Pro Colab GPU",
        "1. Select **Runtime → Change runtime type → L4 GPU (or T4 / A100)**.",
        "2. Run **Cell 1** (install dependencies) & **Cell 2** (upload `audiobook_bundle.zip`).",
        "3. Run **Cell 3** to synthesize every segment at 24 kHz mono WAV on GPU.",
        "4. Run **Cell 4** to download `rendered_segments.zip`, then click **Import Colab WAVs** in LocalioSound Audiobook Studio.",
    ]);

    let cell_install = if use_kokoro {
        code_cell(
            r#"# 1. Verify GPU & install Kokoro-82M + audio dependencies
!nvidia-smi
!apt-get -qq install -y espeak-ng > /dev/null
!pip install -q kokoro soundfile scipy tqdm
"#,
        )
    } else {
        code_cell(
            r#"# 1. Verify GPU & install Chatterbox TTS + audio dependencies
!nvidia-smi
!pip install -q --upgrade chatterbox-tts torchaudio soundfile scipy tqdm
import torch
print("CUDA:", torch.cuda.is_available(), torch.cuda.get_device_name(0) if torch.cuda.is_available() else "CPU")
"#,
        )
    };

    let cell_upload = code_cell(
        r#"# 2. Upload audiobook_bundle.zip exported from LocalioSound Studio
import json, zipfile
from pathlib import Path

WORK_DIR = Path("/content/localiosound_audiobook")
WORK_DIR.mkdir(parents=True, exist_ok=True)
bundle_zip = WORK_DIR / "audiobook_bundle.zip"

if not bundle_zip.exists():
    try:
        from google.colab import files
        uploaded = files.upload()
        for fname, data in uploaded.items():
            if fname.endswith(".zip"):
                bundle_zip.write_bytes(data)
                break
    except ImportError:
        raise RuntimeError("Upload audiobook_bundle.zip to /content/localiosound_audiobook/ first.")

with zipfile.ZipFile(bundle_zip, "r") as zf:
    zf.extractall(WORK_DIR)

manifest = json.loads((WORK_DIR / "manifest.json").read_text(encoding="utf-8"))
print(f"Loaded project: {manifest['title']} ({len(manifest['segments'])} segments, lang={manifest['target_language']})")
"#,
    );

    let cell_render = if use_kokoro {
        code_cell(
            r#"# 3. Batch-render all segments on Colab GPU (Kokoro-82M -> 24 kHz mono WAV)
import numpy as np
import soundfile as sf
from pathlib import Path
from tqdm import tqdm
from kokoro import KPipeline

OUT_DIR = Path("/content/rendered_segments")
OUT_DIR.mkdir(parents=True, exist_ok=True)

lang_code = "a"  # American English default
pipeline = KPipeline(lang_code=lang_code)

rendered = 0
for seg in tqdm(manifest["segments"], desc="Rendering audiobook"):
    if seg.get("already_ready"):
        continue
    text = (seg.get("normalized_text") or seg.get("target_text") or "").strip()
    if not text:
        continue
    voice = seg.get("remote_voice_id") or "af_heart"
    speed = float(seg.get("speed_ratio") or 1.0)
    chunks = []
    for _, _, audio in pipeline(text, voice=voice, speed=speed):
        if audio is not None and len(audio) > 0:
            chunks.append(np.asarray(audio, dtype=np.float32))
    if chunks:
        full = np.concatenate(chunks)
        sf.write(str(OUT_DIR / f"{seg['id']}.wav"), full, 24000, subtype="PCM_16")
        rendered += 1

print(f"Rendered {rendered} segments to {OUT_DIR}")
"#,
        )
    } else {
        code_cell(
            r#"# 3. Batch-render all segments on Colab GPU (Chatterbox with cloned voice references -> 24 kHz mono WAV)
import torch
import numpy as np
import soundfile as sf
from scipy.signal import resample_poly
from math import gcd
from pathlib import Path
from tqdm import tqdm

DEVICE = "cuda" if torch.cuda.is_available() else "cpu"
OUT_DIR = Path("/content/rendered_segments")
OUT_DIR.mkdir(parents=True, exist_ok=True)

lang = (manifest.get("target_language") or "en").lower()
if lang in ("en", "en-us", "en-gb"):
    from chatterbox.tts import ChatterboxTTS
    model = ChatterboxTTS.from_pretrained(device=DEVICE)
    is_mtl = False
else:
    from chatterbox.mtl_tts import ChatterboxMultilingualTTS
    model = ChatterboxMultilingualTTS.from_pretrained(device=DEVICE)
    is_mtl = True

def to_24k(audio_np, src_sr):
    if src_sr == 24000:
        return audio_np
    g = gcd(int(src_sr), 24000)
    return resample_poly(audio_np, 24000 // g, int(src_sr) // g).astype(np.float32)

rendered = 0
for seg in tqdm(manifest["segments"], desc="Rendering audiobook"):
    if seg.get("already_ready"):
        continue
    text = (seg.get("normalized_text") or seg.get("target_text") or "").strip()
    if not text:
        continue
    ref_rel = seg.get("voice_ref_file")
    ref_path = (WORK_DIR / ref_rel) if ref_rel else None
    exag = 0.45 if seg.get("emotion_hint") == "calm" else 0.70
    kwargs = {"exaggeration": exag}
    if ref_path and ref_path.exists():
        kwargs["audio_prompt_path"] = str(ref_path)
    if is_mtl:
        kwargs["language_id"] = lang[:2]

    wav_tensor = model.generate(text, **kwargs)
    audio_np = wav_tensor.squeeze().cpu().numpy().astype(np.float32)
    audio_24k = to_24k(audio_np, model.sr)
    sf.write(str(OUT_DIR / f"{seg['id']}.wav"), audio_24k, 24000, subtype="PCM_16")
    rendered += 1

print(f"Rendered {rendered} segments to {OUT_DIR}")
"#,
        )
    };

    let cell_download = code_cell(
        r#"# 4. Package rendered_segments.zip and download for 1-click import into LocalioSound Studio
import zipfile
from pathlib import Path

zip_out = Path("/content/rendered_segments.zip")
wavs = sorted(OUT_DIR.glob("*.wav"))
with zipfile.ZipFile(zip_out, "w", zipfile.ZIP_DEFLATED) as zf:
    for w in wavs:
        zf.write(w, w.name)

print(f"Packaged {len(wavs)} rendered WAV segments -> {zip_out}")
try:
    from google.colab import files
    files.download(str(zip_out))
except ImportError:
    pass
"#,
    );

    wrap_colab_notebook(
        &format!("LocalioSound_Audiobook_Colab_{}.ipynb", sanitize_slug(project_title)),
        vec![header, cell_install, cell_upload, cell_render, cell_download],
    )
}

pub fn export_voice_lora_colab(
    profile: &VoiceProfileRecord,
    latest_job: Option<&VoiceTrainingJobRecord>,
    out_root: &Path,
) -> Result<ColabExportResult, String> {
    if !profile.consent_confirmed {
        return Err(
            "CONSENT_REQUIRED: Confirm voice owner consent before exporting a Colab training bundle."
                .to_string(),
        );
    }

    let slug = sanitize_slug(&profile.name);
    let ts = Utc::now().format("%Y%m%d_%H%M%S");
    let export_dir = out_root.join(format!("{slug}_speaker_colab_{ts}"));
    let stage_dir = export_dir.join("_staging");
    let clips_stage = stage_dir.join("clips");
    fs::create_dir_all(&clips_stage).map_err(|e| format!("Cannot create staging dir: {e}"))?;

    let mut clip_count: usize = 0;


    if let Some(job) = latest_job {
        let ds_dir = Path::new(&job.dataset_dir);
        if ds_dir.is_dir() {
            let clips_src = ds_dir.join("clips");
            if clips_src.is_dir() {
                for ent in fs::read_dir(&clips_src).map_err(|e| e.to_string())?.flatten() {
                    let p = ent.path();
                    if p.extension().and_then(|s| s.to_str()) == Some("wav") {
                        let dst = clips_stage.join(ent.file_name());
                        fs::copy(&p, &dst).map_err(|e| e.to_string())?;
                        clip_count += 1;
                    }
                }
            }
            for meta_file in ["metadata.csv", "dataset_manifest.json"] {
                let src = ds_dir.join(meta_file);
                if src.is_file() {
                    let _ = fs::copy(&src, stage_dir.join(meta_file));
                }
            }
        }
    }

    if clip_count == 0 {
        if let Some(ref_wav) = profile.prepared_ref_wav_path.as_deref() {
            let src = Path::new(ref_wav);
            if src.is_file() {
                fs::copy(src, clips_stage.join("clip_0000.wav"))
                    .map_err(|e| format!("Could not copy voice reference WAV: {e}"))?;
                clip_count = 1;
            }
        }
    }

    if clip_count == 0 {
        let _ = fs::remove_dir_all(&export_dir);
        return Err(
            "No prepared voice sample or audio dataset found for this profile. Add a sample or build a dataset first."
                .to_string(),
        );
    }

    let profile_meta = json!({
        "voice_profile_id": profile.id,
        "name": profile.name,
        "language": profile.language,
        "clip_count": clip_count,
        "exported_at": Utc::now().to_rfc3339(),
    });
    fs::write(
        stage_dir.join("profile.json"),
        serde_json::to_string_pretty(&profile_meta).unwrap_or_default(),
    )
    .map_err(|e| e.to_string())?;

    let bundle_zip = export_dir.join("voice_dataset.zip");
    create_zip_from_dir(&stage_dir, &bundle_zip)?;
    let _ = fs::remove_dir_all(&stage_dir);

    let nb_content = build_voice_lora_notebook(
        &profile.name,
        &profile.id,
        &profile.language,
        clip_count,
    );
    let nb_path = export_dir.join("LocalioSound_Speaker_Adapter_Colab.ipynb");
    fs::write(&nb_path, nb_content).map_err(|e| format!("Could not write Colab notebook: {e}"))?;

    let readme = format!(
        "LocalioSound Studio — Google Colab Speaker Adapter Export\n\
         ====================================================\n\
         Voice: {} ({})\n\
         Clips: {}\n\n\
         Steps:\n\
         1. Open https://colab.research.google.com/ and click File -> Upload notebook.\n\
         2. Upload LocalioSound_Speaker_Adapter_Colab.ipynb from this folder.\n\
         3. Select Runtime -> Change runtime type -> L4 GPU (included in Google AI Pro 200 Compute Units/month).\n\
         4. Run the cells and upload voice_dataset.zip when prompted.\n\
         5. Download trained_voice_adapter.zip and import it back into LocalioSound Voice Lab.\n",
        profile.name, profile.language, clip_count
    );
    let _ = fs::write(export_dir.join("README_COLAB.txt"), readme);

    let est_min = ((clip_count as f64 * 0.25).ceil() as i32).clamp(3, 45);
    Ok(ColabExportResult {
        export_dir: export_dir.to_string_lossy().to_string(),
        notebook_path: nb_path.to_string_lossy().to_string(),
        bundle_zip_path: bundle_zip.to_string_lossy().to_string(),
        item_count: clip_count,
        estimated_gpu_minutes: est_min,
        colab_url: "https://colab.research.google.com/".to_string(),
    })
}

// Transport numeric data only. Older PyTorch checkpoints remain archival
// files and are never deserialized or sent to inference services.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SpeakerAdapter {
    schema_version: u32,
    voice_id: String,
    multilingual: bool,
    speaker_embedding: Vec<f32>,
    generator_embedding: Vec<f32>,
}

pub(crate) fn read_speaker_adapter(path: &Path, voice_id: &str) -> Result<SpeakerAdapter, String> {
    use std::io::Read;
    let file = fs::File::open(path).map_err(|e| format!("Cannot open speaker adapter: {e}"))?;
    let mut data = Vec::new();
    file.take(262145).read_to_end(&mut data).map_err(|e| e.to_string())?;
    if data.len() > 262144 {
        return Err("Speaker adapter exceeds 256 KiB.".into());
    }
    let adapter: SpeakerAdapter = serde_json::from_slice(&data)
        .map_err(|e| format!("Invalid speaker adapter: {e}"))?;
    if adapter.schema_version != 1 || adapter.voice_id != voice_id {
        return Err("Incompatible speaker adapter or voice profile.".into());
    }
    for values in [&adapter.speaker_embedding, &adapter.generator_embedding] {
        if values.is_empty() || values.len() > 4096 || values.iter().any(|v| !v.is_finite()) {
            return Err("Invalid speaker embedding.".into());
        }
    }
    Ok(adapter)
}

pub fn import_voice_colab_checkpoint(
    db: &StudioDb,
    media_dir: &Path,
    voice_profile_id: &str,
    source_path: &Path,
) -> Result<ColabCheckpointImportResult, String> {
    let mut profile = db
        .get_voice_profile(voice_profile_id)?
        .ok_or_else(|| "Voice profile not found.".to_string())?;
    if !source_path.is_file() {
        return Err("Selected checkpoint file does not exist.".to_string());
    }

    let adapter_dir = media_dir.join("voices").join("adapters").join(&profile.id);
    fs::create_dir_all(&adapter_dir).map_err(|e| format!("Cannot create adapters dir: {e}"))?;

    let ext = source_path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    let final_ckpt_path = if ext == "zip" {
        let unpack_dir = adapter_dir.join(format!("colab_{}", Uuid::new_v4().simple()));
        extract_zip_to_dir(source_path, &unpack_dir)?;
        let canon_unpack = fs::canonicalize(&unpack_dir).map_err(|e| e.to_string())?;
        let mut found: Option<PathBuf> = None;
        for ent in fs::read_dir(&unpack_dir).map_err(|e| e.to_string())?.flatten() {
            let p = ent.path();
            if p.is_file() {
                let Ok(canon_p) = fs::canonicalize(&p) else {
                    continue;
                };
                if !canon_p.starts_with(&canon_unpack) {
                    continue;
                }
                let e = canon_p
                    .extension()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if canon_p.file_name().is_some_and(|n| n == "speaker_adapter.json") {
                    read_speaker_adapter(&canon_p, &profile.id)?;
                    found = Some(canon_p);
                    break;
                }
                if matches!(e.as_str(), "pt" | "pth" | "safetensors" | "bin" | "ckpt") {
                    found = Some(canon_p);
                }
            }
        }
        found.ok_or_else(|| {
            "ZIP archive does not contain speaker_adapter.json or a legacy checkpoint."
                .to_string()
        })?
    } else if matches!(ext.as_str(), "pt" | "pth" | "safetensors" | "bin" | "ckpt") {
        let fname = source_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("voice_adapter.pt");
        let dst = adapter_dir.join(fname);
        fs::copy(source_path, &dst).map_err(|e| format!("Failed to copy checkpoint: {e}"))?;
        dst
    } else {
        return Err(
            "Unsupported checkpoint file. Select .zip, .pt, .safetensors, or .ckpt from Colab."
                .to_string(),
        );
    };

    let now = Utc::now().to_rfc3339();
    let jobs = db.list_voice_training_jobs(Some(voice_profile_id))?;
    let mut job = jobs.into_iter().next().unwrap_or(VoiceTrainingJobRecord {
        id: format!("vtj_{}", Uuid::new_v4().simple()),
        voice_profile_id: profile.id.clone(),
        dataset_dir: adapter_dir.to_string_lossy().to_string(),
        clip_count: 1,
        total_audio_sec: profile.sample_duration_sec,
        status: "completed".into(),
        progress_pct: 100,
        steps_total: 400,
        output_checkpoint_path: None,
        metrics_json: "{}".into(),
        error_message: None,
        created_at: now.clone(),
        updated_at: now.clone(),
    });
    let ckpt_str = final_ckpt_path.to_string_lossy().to_string();
    job.status = "completed".into();
    job.progress_pct = 100;
    job.output_checkpoint_path = Some(ckpt_str.clone());
    job.updated_at = now.clone();
    db.upsert_voice_training_job(&job)?;

    profile.checkpoint_path = Some(ckpt_str.clone());
    if profile.kind == "finetuned_lora" {
        profile.kind = "zero_shot_clone".into();
    }
    profile.updated_at = now;
    db.upsert_voice_profile(&profile)?;

    Ok(ColabCheckpointImportResult {
        voice_profile_id: profile.id,
        checkpoint_path: ckpt_str,
        training_job_id: job.id,
    })
}

pub fn export_audiobook_colab(
    project: &SpeechProjectRecord,
    chapters: &[SpeechChapterRecord],
    segments: &[SpeechSegmentRecord],
    profiles: &[VoiceProfileRecord],
    engine_preset: &str,
    out_root: &Path,
) -> Result<ColabExportResult, String> {
    if segments.is_empty() {
        return Err("Audiobook project has no segments to export.".to_string());
    }

    let slug = sanitize_slug(&project.title);
    let ts = Utc::now().format("%Y%m%d_%H%M%S");
    let export_dir = out_root.join(format!("{slug}_audiobook_colab_{ts}"));
    let stage_dir = export_dir.join("_staging");
    let voices_dir = stage_dir.join("voices");
    fs::create_dir_all(&voices_dir).map_err(|e| format!("Cannot create staging dir: {e}"))?;

    let profile_map: HashMap<&str, &VoiceProfileRecord> =
        profiles.iter().map(|p| (p.id.as_str(), p)).collect();
    let mut copied_voices: HashSet<String> = HashSet::new();
    let mut seg_entries: Vec<serde_json::Value> = Vec::with_capacity(segments.len());
    let mut pending_count = 0usize;

    for seg in segments {
        let already_ready = (seg.status == "ready" || seg.status == "approved")
            && seg.audio_path.as_deref().map(|p| Path::new(p).is_file()).unwrap_or(false);
        if !already_ready {
            pending_count += 1;
        }
        let vp_id = seg
            .voice_profile_id
            .as_deref()
            .or(project.default_voice_profile_id.as_deref());

        let mut voice_ref_rel: Option<String> = None;
        let mut remote_voice_id: Option<String> = None;
        if let Some(id) = vp_id {
            if let Some(vp) = profile_map.get(id) {
                remote_voice_id = vp.remote_voice_id.clone();
                if vp.consent_confirmed {
                    if let Some(ref_p) = vp.prepared_ref_wav_path.as_deref() {
                        let src = Path::new(ref_p);
                        if src.is_file() {
                            let rel = format!("voices/{}.wav", vp.id);
                            if copied_voices.insert(vp.id.clone()) {
                                let _ = fs::copy(src, voices_dir.join(format!("{}.wav", vp.id)));
                            }
                            voice_ref_rel = Some(rel);
                        }
                    }
                }
            }
        }

        seg_entries.push(json!({
            "id": seg.id,
            "chapter_id": seg.chapter_id,
            "order_index": seg.order_index,
            "speaker_label": seg.speaker_label,
            "voice_profile_id": vp_id,
            "voice_ref_file": voice_ref_rel,
            "remote_voice_id": remote_voice_id,
            "target_text": seg.target_text,
            "normalized_text": seg.normalized_text,
            "emotion_hint": seg.emotion_hint,
            "speed_ratio": seg.speed_ratio,
            "already_ready": already_ready,
        }));
    }

    let manifest = json!({
        "schema_version": 1,
        "project_id": project.id,
        "title": project.title,
        "target_language": project.target_language,
        "engine_preset": engine_preset,
        "chapter_count": chapters.len(),
        "segment_count": segments.len(),
        "pending_count": pending_count,
        "exported_at": Utc::now().to_rfc3339(),
        "segments": seg_entries,
    });
    fs::write(
        stage_dir.join("manifest.json"),
        serde_json::to_string_pretty(&manifest).unwrap_or_default(),
    )
    .map_err(|e| e.to_string())?;

    let bundle_zip = export_dir.join("audiobook_bundle.zip");
    create_zip_from_dir(&stage_dir, &bundle_zip)?;
    let _ = fs::remove_dir_all(&stage_dir);

    let nb_content = build_audiobook_colab_notebook(
        &project.title,
        &project.id,
        engine_preset,
        pending_count.max(1),
    );
    let nb_path = export_dir.join("LocalioSound_Audiobook_Colab.ipynb");
    fs::write(&nb_path, nb_content).map_err(|e| format!("Could not write Colab notebook: {e}"))?;

    let readme = format!(
        "LocalioSound Studio — Google Colab Audiobook Batch Render\n\
         =========================================================\n\
         Project: {} ({} segments, {} pending)\n\
         Engine: {}\n\n\
         Steps:\n\
         1. Open https://colab.research.google.com/ and upload LocalioSound_Audiobook_Colab.ipynb.\n\
         2. Choose Runtime -> Change runtime type -> L4 GPU.\n\
         3. Run Cells 1–4 (upload audiobook_bundle.zip in Cell 2).\n\
         4. Import downloaded rendered_segments.zip back in LocalioSound Audiobook Studio.\n",
        project.title,
        segments.len(),
        pending_count,
        engine_preset
    );
    let _ = fs::write(export_dir.join("README_COLAB.txt"), readme);

    let est_min = ((pending_count as f64 * 0.18).ceil() as i32).clamp(2, 60);
    Ok(ColabExportResult {
        export_dir: export_dir.to_string_lossy().to_string(),
        notebook_path: nb_path.to_string_lossy().to_string(),
        bundle_zip_path: bundle_zip.to_string_lossy().to_string(),
        item_count: pending_count,
        estimated_gpu_minutes: est_min,
        colab_url: "https://colab.research.google.com/".to_string(),
    })
}

fn collect_wav_files_safe(root: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let canonical_root = fs::canonicalize(root).map_err(|e| e.to_string())?;
    fn walk(dir: &Path, canonical_root: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
        for ent in fs::read_dir(dir).map_err(|e| e.to_string())?.flatten() {
            let p = ent.path();
            if p.components().any(|c| matches!(c, Component::ParentDir)) {
                continue;
            }
            if p.is_dir() {
                walk(&p, canonical_root, out)?;
            } else if p.is_file()
                && p.extension()
                    .and_then(|s| s.to_str())
                    .map(|s| s.eq_ignore_ascii_case("wav"))
                    .unwrap_or(false)
            {
                if let Ok(canon) = fs::canonicalize(&p) {
                    if canon.starts_with(canonical_root) {
                        out.push(canon);
                    }
                }
            }
        }
        Ok(())
    }
    walk(root, &canonical_root, out)?;
    Ok(())
}

pub fn import_audiobook_colab_wavs(
    db: &StudioDb,
    media_dir: &Path,
    project_id: &str,
    archive_or_dir: &Path,
) -> Result<ColabAudiobookImportResult, String> {
    let _project = db
        .get_speech_project(project_id)?
        .ok_or_else(|| "Audiobook project not found.".to_string())?;
    let segments = db.list_speech_segments(project_id)?;
    let mut seg_by_id: HashMap<String, SpeechSegmentRecord> =
        segments.into_iter().map(|s| (s.id.clone(), s)).collect();

    let mut temp_unpack: Option<PathBuf> = None;
    let scan_root = if archive_or_dir.is_dir() {
        archive_or_dir.to_path_buf()
    } else if archive_or_dir.is_file() {
        let tmp = std::env::temp_dir().join(format!("ls_colab_import_{}", Uuid::new_v4().simple()));
        extract_zip_to_dir(archive_or_dir, &tmp)?;
        temp_unpack = Some(tmp.clone());
        tmp
    } else {
        return Err("Selected Colab archive or directory does not exist.".to_string());
    };

    let mut wav_files = Vec::new();
    let collect_res = collect_wav_files_safe(&scan_root, &mut wav_files);
    if let Err(e) = collect_res {
        if let Some(t) = temp_unpack {
            let _ = fs::remove_dir_all(t);
        }
        return Err(e);
    }

    let seg_dir = media_dir.join("speech").join(project_id);
    fs::create_dir_all(&seg_dir).map_err(|e| e.to_string())?;

    let mut imported_count = 0usize;
    let mut skipped_count = 0usize;
    let mut warnings: Vec<String> = Vec::new();

    for wav_path in wav_files {
        let stem = wav_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        let Some(mut seg) = seg_by_id.remove(&stem) else {
            skipped_count += 1;
            continue;
        };

        let bytes = match fs::read(&wav_path) {
            Ok(b) if is_valid_pcm_wav(&b) => b,
            _ => {
                warnings.push(format!("{stem}: invalid WAV skipped"));
                skipped_count += 1;
                continue;
            }
        };

        let next_idx = seg.take_count + 1;
        let out_wav = seg_dir.join(format!("{}_colab_t{}.wav", seg.id, next_idx));
        fs::write(&out_wav, &bytes).map_err(|e| e.to_string())?;

        let qa = analyze_wav_qa(&bytes, 10);
        let peaks = extract_wav_peaks_hex(&bytes, DEFAULT_WAVEFORM_PEAK_BINS);
        let now = Utc::now().to_rfc3339();
        let dur = (qa.duration_sec * 10.0).round() / 10.0;

        let mut hist: Vec<SpeechTakeHistoryEntry> =
            serde_json::from_str(&seg.take_history_json).unwrap_or_default();
        hist.push(SpeechTakeHistoryEntry {
            stale: false,
            take_index: next_idx,
            audio_path: out_wav.to_string_lossy().to_string(),
            duration_sec: dur,
            peaks_hex: peaks.clone(),
            engine_name: "Google Colab GPU".into(),
            created_at: now.clone(),
        });

        seg.qa_wer = None;
        seg.spoken_transcript = None;
        seg.audio_path = Some(out_wav.to_string_lossy().to_string());
        seg.audio_duration_sec = Some(dur);
        seg.peaks_hex = Some(peaks);
        seg.take_count = next_idx;
        seg.active_take_index = next_idx;
        seg.take_history_json = serde_json::to_string(&hist).unwrap_or_else(|_| "[]".into());
        seg.updated_at = now;

        if qa.clipping_detected || qa.total_silence_ratio > 0.6 {
            seg.status = "qa_warning".into();
            seg.qa_notes = Some("Colab import: clipping or high silence detected.".into());
            warnings.push(format!("{stem}: DSP QA warning"));
        } else {
            seg.status = "ready".into();
            seg.qa_notes = Some(format!("Colab GPU import · {:.1} LUFS", qa.estimated_lufs));
        }

        db.upsert_speech_segment(&seg)?;
        imported_count += 1;
    }

    if let Some(t) = temp_unpack {
        let _ = fs::remove_dir_all(t);
    }

    Ok(ColabAudiobookImportResult {
        project_id: project_id.to_string(),
        imported_count,
        skipped_count,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::synthesize_demo_wav_styled;

    #[test]
    fn generates_valid_colab_notebooks_json() {
        let nb1 = build_voice_lora_notebook("Emma Narrator", "vp_1", "en", 24);
        let parsed1: serde_json::Value = serde_json::from_str(&nb1).expect("valid ipynb");
        assert!(nb1.contains("speaker_adapter.json"));
        assert!(!nb1.contains("torch.save"));
        assert!(!nb1.contains("LoRA"));
        assert_eq!(parsed1["nbformat"], 4);
        assert_eq!(parsed1["metadata"]["accelerator"], "GPU");
        assert!(parsed1["cells"].as_array().unwrap().len() >= 5);

        let nb2 = build_audiobook_colab_notebook("The Harbor", "sp_1", "chatterbox", 42);
        let parsed2: serde_json::Value = serde_json::from_str(&nb2).expect("valid ipynb");
        assert_eq!(parsed2["nbformat"], 4);
        assert!(parsed2["cells"].as_array().unwrap().len() >= 5);
    }

    #[test]
    fn export_and_import_audiobook_colab_roundtrip() {
        let tmp = std::env::temp_dir().join(format!("ls_colab_test_{}", Uuid::new_v4().simple()));
        fs::create_dir_all(&tmp).unwrap();
        let db = StudioDb::open(&tmp.join("studio.sqlite")).unwrap();

        let wav_bytes = synthesize_demo_wav_styled(
            &crate::audio::SynthStyleParams {
                prompt: "voice test",
                bpm: 100,
                seed: 1,
                musical_key: None,
                energy_level: 3,
                role_hint: None,
                outro_resolve: false,
            },
            2,
            &crate::audio::AudioProvenance {
                model_revision: "test",
                job_id: "colab_test",
            },
        );
        let ref_wav = tmp.join("ref.wav");
        fs::write(&ref_wav, &wav_bytes).unwrap();

        let now = Utc::now().to_rfc3339();
        let vp = VoiceProfileRecord {
            id: "vp_colab".into(),
            name: "Emma Test".into(),
            language: "en".into(),
            kind: "zero_shot_clone".into(),
            color: "#14B8A6".into(),
            sample_paths_json: "[]".into(),
            prepared_ref_wav_path: Some(ref_wav.to_string_lossy().to_string()),
            sample_duration_sec: 2.0,
            default_engine_id: None,
            remote_voice_id: None,
            checkpoint_path: None,
            consent_confirmed: true,
            consent_at: Some(now.clone()),
            consent_note: Some("Self".into()),
            qa_json: None,
            peaks_hex: None,
            notes: "".into(),
            created_at: now.clone(),
            updated_at: now.clone(),
            deleted_at: None,
        };
        db.upsert_voice_profile(&vp).unwrap();

        let proj = db
            .create_speech_project(
                "audiobook",
                "Colab Test Book",
                "en",
                "en",
                None,
                Some(&vp.id),
            )
            .unwrap();

        let seg = SpeechSegmentRecord {
            id: "seg_colab_1".into(),
            project_id: proj.id.clone(),
            chapter_id: None,
            order_index: 0,
            speaker_label: "Narrator".into(),
            voice_profile_id: Some(vp.id.clone()),
            source_text: "Hello from Colab.".into(),
            target_text: "Hello from Colab.".into(),
            normalized_text: "Hello from Colab.".into(),
            emotion_hint: "calm".into(),
            speed_ratio: 1.0,
            pause_after_ms: 400,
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
        db.upsert_speech_segment(&seg).unwrap();

        let exp = export_audiobook_colab(&proj, &[], &[seg.clone()], &[vp.clone()], "chatterbox", &tmp).unwrap();
        assert!(Path::new(&exp.notebook_path).is_file());
        assert!(Path::new(&exp.bundle_zip_path).is_file());
        assert_eq!(exp.item_count, 1);

        // Simulate Colab rendered_segments.zip containing seg_colab_1.wav
        let rend_dir = tmp.join("rend_stage");
        fs::create_dir_all(&rend_dir).unwrap();
        fs::write(rend_dir.join("seg_colab_1.wav"), &wav_bytes).unwrap();
        let rend_zip = tmp.join("rendered_segments.zip");
        create_zip_from_dir(&rend_dir, &rend_zip).unwrap();

        let imp = import_audiobook_colab_wavs(&db, &tmp.join("media"), &proj.id, &rend_zip).unwrap();
        assert_eq!(imp.imported_count, 1);
        assert_eq!(imp.skipped_count, 0);

        let updated_seg = db.get_speech_segment(&seg.id).unwrap().unwrap();
        assert!(updated_seg.audio_path.is_some());
        assert_eq!(updated_seg.take_count, 1);

        // Speaker adapter export and import for the selected profile.
        let lora_exp = export_voice_lora_colab(&vp, None, &tmp).unwrap();
        assert!(Path::new(&lora_exp.notebook_path).is_file());
        assert!(Path::new(&lora_exp.bundle_zip_path).is_file());

        let json_path = rend_dir.join("speaker_adapter.json");
        fs::write(&json_path, json!({
            "schema_version": 1, "voice_id": vp.id, "multilingual": false,
            "speaker_embedding": [0.5, 0.1], "generator_embedding": [0.2, -0.5]
        }).to_string()).unwrap();
        assert!(read_speaker_adapter(&json_path, "wrong-profile").is_err());
        let adapter_zip = tmp.join("adapter.zip");
        create_zip_from_dir(&rend_dir, &adapter_zip).unwrap();
        let imported = import_voice_colab_checkpoint(&db, &tmp.join("media"), &vp.id, &adapter_zip).unwrap();
        assert!(imported.checkpoint_path.ends_with("speaker_adapter.json"));
        assert_ne!(db.get_voice_profile(&vp.id).unwrap().unwrap().kind, "finetuned_lora");

        let _ = fs::remove_dir_all(&tmp);
    }
}
