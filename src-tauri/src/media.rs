use crate::audio::{compute_file_sha256, ensure_wav_ai_act_metadata, sniff_audio_format};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;
use uuid::Uuid;

fn quiet_command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[cfg_attr(not(target_os = "windows"), allow(unused_mut))]
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaToolsStatus {
    pub ffmpeg_found: bool,
    pub ffprobe_found: bool,
    pub ffmpeg_path: Option<String>,
    pub ffprobe_path: Option<String>,
    pub version: Option<String>,
    pub recommended_video_encoder: String,
    pub platform: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoProbeResult {
    pub file_path: String,
    pub duration_sec: f64,
    pub size_bytes: u64,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub fps: Option<f64>,
    pub video_codec: Option<String>,
    pub has_audio: bool,
    pub audio_codec: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoMixCommandOptions {
    pub video_path: String,
    pub music_path: String,
    pub output_path: String,
    pub video_duration_sec: f64,
    pub music_duration_sec: f64,
    pub source_has_audio: bool,
    pub music_offset_sec: f64,
    pub fade_in_sec: f64,
    pub fade_out_sec: f64,
    pub short_music_mode: String, // "once_fade" | "seamless_loop"
    pub ducking_mode: String,     // "adaptive_sidechain" | "constant" | "none"
    pub ducking_db: f64,
    pub loudness_preset: String,  // "social" (-16 LUFS) | "youtube" (-14 LUFS)
    pub video_mode: String,       // "copy" | "hw_h264" | "audio_only_wav"
    pub hw_encoder: String,
    pub embed_ai_act: bool,
    pub model_revision: String,
    pub take_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoMixResult {
    pub output_path: String,
    pub output_bytes: u64,
    pub duration_sec: f64,
    pub encoder_used: String,
    pub elapsed_ms: u128,
}

pub fn recommended_video_encoder() -> &'static str {
    if cfg!(target_os = "macos") {
        "h264_videotoolbox"
    } else if cfg!(target_os = "windows") {
        "h264_mf"
    } else {
        "libx264"
    }
}

fn candidate_binary_paths(name: &str, custom_path: Option<&str>) -> Vec<PathBuf> {
    let mut list = Vec::new();
    if let Some(custom) = custom_path.filter(|s| !s.trim().is_empty()) {
        list.push(PathBuf::from(custom.trim()));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            list.push(dir.join(name));
            list.push(dir.join("binaries").join(name));
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            list.push(dir.join("binaries").join(format!("{name}-aarch64-apple-darwin")));
            #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
            list.push(dir.join("binaries").join(format!("{name}-x86_64-apple-darwin")));
            #[cfg(target_os = "windows")]
            list.push(dir.join(format!("{name}.exe")));
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        list.push(PathBuf::from(format!("/opt/homebrew/bin/{name}")));
        list.push(PathBuf::from(format!("/usr/local/bin/{name}")));
        list.push(PathBuf::from(format!("/usr/bin/{name}")));
    }
    list.push(PathBuf::from(name));
    list
}

fn resolve_binary(name: &str, custom_path: Option<&str>) -> Option<PathBuf> {
    for candidate in candidate_binary_paths(name, custom_path) {
        let is_bare = candidate.components().count() == 1;
        if !is_bare && !candidate.exists() {
            continue;
        }
        if let Ok(out) = quiet_command(&candidate).arg("-version").output() {
            if out.status.success() {
                return Some(candidate);
            }
        }
    }
    None
}

pub fn check_media_tools(custom_ffmpeg: Option<&str>, custom_ffprobe: Option<&str>) -> MediaToolsStatus {
    let ffmpeg = resolve_binary("ffmpeg", custom_ffmpeg);
    let ffprobe = resolve_binary("ffprobe", custom_ffprobe);
    let version = ffmpeg.as_ref().and_then(|bin| {
        let out = quiet_command(bin).arg("-version").output().ok()?;
        let line = String::from_utf8_lossy(&out.stdout)
            .lines()
            .next()
            .map(|s| s.trim().to_string());
        line
    });

    MediaToolsStatus {
        ffmpeg_found: ffmpeg.is_some(),
        ffprobe_found: ffprobe.is_some(),
        ffmpeg_path: ffmpeg.map(|p| p.to_string_lossy().to_string()),
        ffprobe_path: ffprobe.map(|p| p.to_string_lossy().to_string()),
        version,
        recommended_video_encoder: recommended_video_encoder().to_string(),
        platform: std::env::consts::OS.to_string(),
    }
}

fn parse_fps(raw: Option<&str>) -> Option<f64> {
    let s = raw?.trim();
    if let Some((num, den)) = s.split_once('/') {
        let n: f64 = num.parse().ok()?;
        let d: f64 = den.parse().ok()?;
        if d > 0.0 {
            return Some((n / d * 100.0).round() / 100.0);
        }
    }
    s.parse::<f64>().ok()
}

pub fn probe_video(ffprobe_path: &Path, video_path: &Path) -> Result<VideoProbeResult, String> {
    if !video_path.exists() {
        return Err("Zdrojové video nebylo nalezeno.".to_string());
    }
    let meta = fs::metadata(video_path).map_err(|e| format!("Cannot read video metadata: {e}"))?;
    let out = quiet_command(ffprobe_path)
        .args(["-v", "error", "-show_format", "-show_streams", "-of", "json"])
        .arg(video_path)
        .output()
        .map_err(|e| format!("Failed running ffprobe: {e}"))?;
    if !out.status.success() {
        return Err(format!("ffprobe failed: {}", String::from_utf8_lossy(&out.stderr)));
    }

    let json: Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("Invalid ffprobe JSON: {e}"))?;
    let duration_sec = json["format"]["duration"]
        .as_str()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0);

    let mut width = None;
    let mut height = None;
    let mut fps = None;
    let mut video_codec = None;
    let mut has_audio = false;
    let mut audio_codec = None;

    if let Some(streams) = json["streams"].as_array() {
        for s in streams {
            match s["codec_type"].as_str() {
                Some("video") if video_codec.is_none() => {
                    video_codec = s["codec_name"].as_str().map(|v| v.to_string());
                    width = s["width"].as_u64().map(|v| v as u32);
                    height = s["height"].as_u64().map(|v| v as u32);
                    fps = parse_fps(s["r_frame_rate"].as_str());
                }
                Some("audio") if !has_audio => {
                    has_audio = true;
                    audio_codec = s["codec_name"].as_str().map(|v| v.to_string());
                }
                _ => {}
            }
        }
    }

    Ok(VideoProbeResult {
        file_path: video_path.to_string_lossy().to_string(),
        duration_sec,
        size_bytes: meta.len(),
        width,
        height,
        fps,
        video_codec,
        has_audio,
        audio_codec,
    })
}

pub fn pick_local_audio_file() -> Result<Option<String>, String> {
    #[cfg(target_os = "macos")]
    {
        let out = Command::new("osascript")
            .args([
                "-e",
                "try",
                "-e",
                "POSIX path of (choose file with prompt \"Vyberte audio soubor pro import\" of type {\"public.audio\"})",
                "-e",
                "on error number -128",
                "-e",
                "return \"\"",
                "-e",
                "end try",
            ])
            .output()
            .map_err(|e| format!("Cannot open audio file picker: {e}"))?;
        let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if path.is_empty() {
            return Ok(None);
        }
        Ok(Some(path))
    }
    #[cfg(target_os = "windows")]
    {
        let script = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Title = 'Select audio file to import'; $d.Filter = 'Audio files (*.wav;*.mp3;*.flac;*.m4a;*.aac;*.ogg)|*.wav;*.mp3;*.flac;*.m4a;*.aac;*.ogg|All files (*.*)|*.*'; if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { Write-Output $d.FileName }";
        let out = quiet_command("powershell")
            .args(["-NoProfile", "-STA", "-Command", script])
            .output()
            .map_err(|e| format!("Cannot open audio file picker: {e}"))?;
        let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if path.is_empty() {
            return Ok(None);
        }
        return Ok(Some(path));
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        let zenity_res = Command::new("zenity")
            .args([
                "--file-selection",
                "--title=Select audio file to import",
                "--file-filter=Audio files | *.wav *.mp3 *.flac *.m4a *.aac *.ogg",
            ])
            .output();
        if let Ok(out) = zenity_res {
            let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !path.is_empty() {
                return Ok(Some(path));
            }
            return Ok(None);
        }
        return Err("No native file picker available (install zenity).".to_string());
    }
}

#[allow(dead_code)]
pub fn probe_audio_duration_ffprobe(ffprobe_path: &Path, audio_path: &Path) -> Result<f64, String> {
    let out = quiet_command(ffprobe_path)
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(audio_path)
        .output()
        .map_err(|e| format!("Failed running ffprobe: {e}"))?;
    if !out.status.success() {
        return Err(format!("ffprobe failed: {}", String::from_utf8_lossy(&out.stderr)));
    }
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse::<f64>()
        .map_err(|_| "Could not parse audio duration from ffprobe output.".to_string())
}

pub fn build_video_mix_args(opts: &VideoMixCommandOptions) -> Vec<String> {
    let target_lufs = if opts.loudness_preset == "youtube" { -14.0 } else { -16.0 };
    let video_dur = opts.video_duration_sec.max(0.5);
    let offset = opts.music_offset_sec.max(0.0);
    let duck_db = opts.ducking_db.clamp(-24.0, -4.0);
    let fade_in = opts.fade_in_sec.clamp(0.0, 4.0);
    let need_loop = opts.short_music_mode == "seamless_loop"
        && opts.music_duration_sec - offset < video_dur;
    let effective_music_dur = if need_loop || opts.music_duration_sec <= 0.0 {
        video_dur
    } else {
        (opts.music_duration_sec - offset).max(0.5).min(video_dur)
    };
    let fade_out = opts.fade_out_sec.clamp(0.0, 6.0).min(effective_music_dur * 0.5);
    let fade_out_start = (effective_music_dur - fade_out).max(0.0);

    let mut args = vec![
        "-y".to_string(),
        "-nostdin".to_string(),
        "-hide_banner".to_string(),
        "-loglevel".to_string(),
        "error".to_string(),
        "-i".to_string(),
        opts.video_path.clone(),
    ];

    if need_loop {
        args.push("-stream_loop".to_string());
        args.push("-1".to_string());
    }
    args.push("-i".to_string());
    args.push(opts.music_path.clone());

    let mut music_chain = format!("atrim=start={offset:.2}:duration={effective_music_dur:.2},asetpts=PTS-STARTPTS");
    if fade_in > 0.01 {
        music_chain.push_str(&format!(",afade=t=in:st=0:d={fade_in:.2}"));
    }
    if fade_out > 0.01 {
        music_chain.push_str(&format!(",afade=t=out:st={fade_out_start:.2}:d={fade_out:.2}"));
    }
    if !need_loop && effective_music_dur + 0.05 < video_dur {
        music_chain.push_str(&format!(",apad=whole_dur={video_dur:.2}"));
    }
    let loudnorm = format!("aformat=channel_layouts=stereo,loudnorm=I={target_lufs:.1}:TP=-1.0:LRA=11");

    let filter_complex = if !opts.source_has_audio {
        format!("[1:a]{music_chain},{loudnorm}[aout]")
    } else {
        let pad_orig = format!("[0:a]apad=whole_dur={video_dur:.2},atrim=0:{video_dur:.2},asetpts=PTS-STARTPTS[v_pad]");
        match opts.ducking_mode.as_str() {
            "adaptive_sidechain" => format!(
                "[1:a]{music_chain}[music_prep];{pad_orig};[v_pad]asplit=2[v_main][v_sc];[music_prep][v_sc]sidechaincompress=threshold=0.025:ratio=6:attack=40:release=350:makeup=1[music_duck];[v_main][music_duck]amix=inputs=2:duration=first:normalize=0,{loudnorm}[aout]"
            ),
            "constant" => format!(
                "[1:a]{music_chain},volume={duck_db:.1}dB[music_duck];{pad_orig};[v_pad][music_duck]amix=inputs=2:duration=first:normalize=0,{loudnorm}[aout]"
            ),
            _ => format!(
                "[1:a]{music_chain}[music_prep];{pad_orig};[v_pad][music_prep]amix=inputs=2:duration=first:normalize=0,{loudnorm}[aout]"
            ),
        }
    };

    args.push("-filter_complex".to_string());
    args.push(filter_complex);

    if opts.video_mode == "audio_only_wav" {
        args.extend([
            "-map".to_string(),
            "[aout]".to_string(),
            "-vn".to_string(),
            "-c:a".to_string(),
            "pcm_s16le".to_string(),
            "-ar".to_string(),
            "48000".to_string(),
        ]);
    } else {
        args.extend([
            "-map".to_string(),
            "0:v:0".to_string(),
            "-map".to_string(),
            "[aout]".to_string(),
        ]);
        if opts.video_mode == "hw_h264" {
            let encoder = if opts.hw_encoder.trim().is_empty() {
                recommended_video_encoder()
            } else {
                opts.hw_encoder.trim()
            };
            args.extend([
                "-c:v".to_string(),
                encoder.to_string(),
                "-b:v".to_string(),
                "8M".to_string(),
                "-pix_fmt".to_string(),
                "yuv420p".to_string(),
            ]);
        } else {
            args.extend(["-c:v".to_string(), "copy".to_string()]);
        }
        args.extend([
            "-c:a".to_string(),
            "aac".to_string(),
            "-b:a".to_string(),
            "192k".to_string(),
            "-ar".to_string(),
            "48000".to_string(),
            "-shortest".to_string(),
            "-movflags".to_string(),
            "+faststart".to_string(),
        ]);
    }

    if opts.embed_ai_act {
        let comment = format!(
            "ai_generated_audio=true;model={};standard=eu-ai-act-art50;take={}",
            opts.model_revision, opts.take_id
        );
        args.extend(["-metadata".to_string(), format!("comment={comment}")]);
    }
    args.push(opts.output_path.clone());
    args
}

pub fn default_video_output_path(video_path: &Path, audio_only: bool) -> PathBuf {
    let base_dir = dirs::video_dir()
        .or_else(dirs::download_dir)
        .unwrap_or_else(std::env::temp_dir)
        .join("LocalioSound");
    let stem = video_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("mix");
    let stamp = Utc::now().format("%Y%m%d-%H%M%S");
    let ext = if audio_only { "wav" } else { "mp4" };
    base_dir.join(format!("{stem}_localiosound_{stamp}.{ext}"))
}

pub fn execute_offline_video_mix(
    tools: &MediaToolsStatus,
    mut opts: VideoMixCommandOptions,
) -> Result<VideoMixResult, String> {
    let ffmpeg_bin = tools
        .ffmpeg_path
        .as_deref()
        .ok_or_else(|| "FFmpeg nebyl nalezen. Nainstalujte jej přes 'brew install ffmpeg' nebo nastavte vlastní cestu.".to_string())?;
    let ffprobe_bin = tools
        .ffprobe_path
        .as_deref()
        .ok_or_else(|| "ffprobe nebyl nalezen. Nainstalujte FFmpeg balík ('brew install ffmpeg').".to_string())?;

    let src = PathBuf::from(&opts.video_path);
    let dst = PathBuf::from(&opts.output_path);
    if src == dst {
        return Err("Výstupní soubor nesmí přepsat zdrojové video.".to_string());
    }
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Nelze vytvořit výstupní složku: {e}"))?;
    }

    let probed = probe_video(Path::new(ffprobe_bin), &src)?;
    if opts.video_duration_sec <= 0.1 {
        opts.video_duration_sec = probed.duration_sec;
    }
    opts.source_has_audio = probed.has_audio;
    if opts.hw_encoder.trim().is_empty() {
        opts.hw_encoder = tools.recommended_video_encoder.clone();
    }

    let start = Instant::now();
    let final_dst = dst.clone();
    let ext = final_dst.extension().and_then(|s| s.to_str()).unwrap_or("mp4");
    let tmp_dst = final_dst
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(format!(".ls_mix_tmp_{}.{ext}", Uuid::new_v4()));
    let mut render_opts = opts.clone();
    render_opts.output_path = tmp_dst.to_string_lossy().to_string();

    let args = build_video_mix_args(&render_opts);
    let out = quiet_command(ffmpeg_bin)
        .args(&args)
        .output()
        .map_err(|e| format!("Chyba spuštění FFmpeg: {e}"))?;
    if !out.status.success() {
        let _ = fs::remove_file(&tmp_dst);
        return Err(format!(
            "FFmpeg export selhal: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }

    let out_probe = match probe_video(Path::new(ffprobe_bin), &tmp_dst) {
        Ok(p) => p,
        Err(e) => {
            let _ = fs::remove_file(&tmp_dst);
            return Err(format!("Ověření exportu selhalo: {e}"));
        }
    };
    if (out_probe.duration_sec - probed.duration_sec).abs() > 0.5 && probed.duration_sec > 1.0 {
        let _ = fs::remove_file(&tmp_dst);
        return Err(format!(
            "Ověření délky selhalo (originál {:.1}s vs export {:.1}s).",
            probed.duration_sec, out_probe.duration_sec
        ));
    }

    if let Err(e) = fs::rename(&tmp_dst, &final_dst) {
        let _ = fs::remove_file(&tmp_dst);
        return Err(format!("Nelze dokončit uložení exportu: {e}"));
    }

    let meta = fs::metadata(&final_dst).map_err(|e| format!("Výstupní soubor nevznikl: {e}"))?;
    let verified_dur = out_probe.duration_sec;

    let encoder_used = if opts.video_mode == "hw_h264" {
        opts.hw_encoder.clone()
    } else {
        opts.video_mode.clone()
    };

    Ok(VideoMixResult {
        output_path: opts.output_path,
        output_bytes: meta.len(),
        duration_sec: verified_dur,
        encoder_used,
        elapsed_ms: start.elapsed().as_millis(),
    })
}

pub fn reveal_in_finder(path: &str) -> Result<(), String> {
    let raw = Path::new(path);
    if !raw.exists() {
        return Err("File does not exist.".to_string());
    }
    let target = fs::canonicalize(raw).unwrap_or_else(|_| raw.to_path_buf());
    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg("-R")
            .arg(&target)
            .spawn()
            .map_err(|e| format!("Cannot open Finder: {e}"))?;
        Ok(())
    }
    #[cfg(target_os = "windows")]
    {
        Command::new("explorer")
            .arg(format!("/select,{}", target.to_string_lossy()))
            .spawn()
            .map_err(|e| format!("Cannot open Explorer: {e}"))?;
        return Ok(());
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        let parent = target.parent().unwrap_or(&target);
        Command::new("xdg-open")
            .arg(parent)
            .spawn()
            .map_err(|e| format!("Cannot open file manager: {e}"))?;
        return Ok(());
    }
}

pub fn pick_local_video_file() -> Result<Option<String>, String> {
    #[cfg(target_os = "macos")]
    {
        let out = Command::new("osascript")
            .args([
                "-e",
                "try",
                "-e",
                "POSIX path of (choose file with prompt \"Vyberte video pro offline mix\" of type {\"public.movie\"})",
                "-e",
                "on error number -128",
                "-e",
                "return \"\"",
                "-e",
                "end try",
            ])
            .output()
            .map_err(|e| format!("Cannot open file picker: {e}"))?;
        let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if path.is_empty() {
            return Ok(None);
        }
        Ok(Some(path))
    }
    #[cfg(target_os = "windows")]
    {
        let script = "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.OpenFileDialog; $d.Title = 'Select video for offline mix'; $d.Filter = 'Video files (*.mp4;*.mov;*.mkv;*.webm;*.m4v)|*.mp4;*.mov;*.mkv;*.webm;*.m4v|All files (*.*)|*.*'; if ($d.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) { Write-Output $d.FileName }";
        let out = quiet_command("powershell")
            .args(["-NoProfile", "-STA", "-Command", script])
            .output()
            .map_err(|e| format!("Cannot open file picker: {e}"))?;
        let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if path.is_empty() {
            return Ok(None);
        }
        Ok(Some(path))
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        let zenity_res = Command::new("zenity")
            .args([
                "--file-selection",
                "--title=Select video for offline mix",
                "--file-filter=Video files | *.mp4 *.mov *.mkv *.webm *.m4v",
            ])
            .output();
        match zenity_res {
            Ok(out) => {
                if !out.status.success() {
                    return Ok(None);
                }
                let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
                return Ok(if path.is_empty() { None } else { Some(path) });
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let kdialog_res = Command::new("kdialog")
                    .args([
                        "--getopenfilename",
                        ".",
                        "*.mp4 *.mov *.mkv *.webm *.m4v|Video files",
                    ])
                    .output();
                match kdialog_res {
                    Ok(out) => {
                        if !out.status.success() {
                            return Ok(None);
                        }
                        let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
                        return Ok(if path.is_empty() { None } else { Some(path) });
                    }
                    Err(_) => {
                        return Err(
                            "No native file dialog found (install zenity or kdialog, or paste the video file path manually)."
                                .to_string(),
                        );
                    }
                }
            }
            Err(e) => return Err(format!("Cannot open file picker: {e}")),
        }
    }
}

fn write_unique_file(dir: &Path, stem: &str, ext: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    for idx in 1..=1000u32 {
        let name = if idx == 1 {
            format!("{stem}.{ext}")
        } else {
            format!("{stem}-{idx}.{ext}")
        };
        let candidate = dir.join(name);
        match fs::OpenOptions::new().write(true).create_new(true).open(&candidate) {
            Ok(mut file) => {
                file.write_all(bytes)
                    .map_err(|e| format!("Nelze uložit export: {e}"))?;
                return Ok(candidate);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Nelze vytvořit exportní soubor: {e}")),
        }
    }
    Err("Too many files with the same export name in destination directory.".to_string())
}

pub fn export_take_copy_to_dir(
    dir: &Path,
    source_path: &str,
    target_filename: &str,
    model_revision: &str,
    take_id: &str,
) -> Result<(String, String), String> {
    let src = Path::new(source_path);
    if !src.exists() {
        return Err("Lokální audio soubor nebyl nalezen.".to_string());
    }
    fs::create_dir_all(dir).map_err(|e| format!("Nelze vytvořit exportní složku: {e}"))?;

    let raw = fs::read(src).map_err(|e| format!("Nelze přečíst zdrojový soubor: {e}"))?;
    let detected_ext = sniff_audio_format(&raw);

    let safe_name = target_filename
        .replace("..", "-")
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' { c } else { '-' })
        .collect::<String>()
        .trim_matches(|c| c == '.' || c == '-')
        .to_string();
    let (stem, req_ext) = match safe_name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() && !e.is_empty() => (s.to_string(), e.to_ascii_lowercase()),
        _ => (
            if safe_name.is_empty() { take_id.to_string() } else { safe_name },
            "wav".to_string(),
        ),
    };
    let final_ext = detected_ext.unwrap_or(&req_ext);
    let out_bytes = if final_ext == "wav" {
        ensure_wav_ai_act_metadata(&raw, model_revision, take_id)
    } else {
        raw
    };
    let dst = write_unique_file(dir, &stem, final_ext, &out_bytes)?;
    let sha = compute_file_sha256(&dst)?;
    Ok((dst.to_string_lossy().to_string(), sha))
}

pub fn export_take_copy(
    source_path: &str,
    target_filename: &str,
    model_revision: &str,
    take_id: &str,
) -> Result<(String, String), String> {
    let dir = dirs::download_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("LocalioSound");
    export_take_copy_to_dir(&dir, source_path, target_filename, model_revision, take_id)
}

pub fn decode_audio_to_pcm_wav_with_ffmpeg(
    ffmpeg_path: &Path,
    source_path: &Path,
    target_wav: &Path,
) -> Result<(), String> {
    if let Some(parent) = target_wav.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Cannot create decode dir: {e}"))?;
    }
    let out = quiet_command(ffmpeg_path)
        .args(["-y", "-nostdin", "-loglevel", "error", "-i"])
        .arg(source_path)
        .args(["-ar", "48000", "-ac", "2", "-c:a", "pcm_s16le"])
        .arg(target_wav)
        .output()
        .map_err(|e| format!("Failed running ffmpeg decode: {e}"))?;
    if !out.status.success() {
        return Err(format!("FFmpeg decode failed: {}", String::from_utf8_lossy(&out.stderr)));
    }
    Ok(())
}

#[allow(dead_code, clippy::too_many_arguments)]
pub fn trim_audio_with_ffmpeg(
    ffmpeg_path: &Path,
    source_path: &Path,
    target_path: &Path,
    start_sec: f64,
    duration_sec: i32,
    fade_in_sec: f64,
    fade_out_sec: f64,
    model_revision: &str,
    cut_id: &str,
) -> Result<(), String> {
    trim_audio_with_ffmpeg_with_provenance(
        ffmpeg_path,
        source_path,
        target_path,
        start_sec,
        duration_sec,
        fade_in_sec,
        fade_out_sec,
        model_revision,
        cut_id,
        true,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn trim_audio_with_ffmpeg_with_provenance(
    ffmpeg_path: &Path,
    source_path: &Path,
    target_path: &Path,
    start_sec: f64,
    duration_sec: i32,
    fade_in_sec: f64,
    fade_out_sec: f64,
    model_revision: &str,
    cut_id: &str,
    embed_ai_act: bool,
) -> Result<(), String> {
    if let Some(parent) = target_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Cannot create cut dir: {e}"))?;
    }
    let dur = duration_sec.max(5) as f64;
    let fade_out_start = (dur - fade_out_sec.clamp(0.0, dur * 0.5)).max(0.0);
    let filter = format!(
        "atrim=start={start:.2}:duration={dur:.2},asetpts=PTS-STARTPTS,afade=t=in:st=0:d={fi:.2},afade=t=out:st={fos:.2}:d={fo:.2}",
        start = start_sec.max(0.0),
        fi = fade_in_sec.clamp(0.0, 2.0),
        fos = fade_out_start,
        fo = fade_out_sec.clamp(0.0, dur * 0.5)
    );
    let mut cmd = quiet_command(ffmpeg_path);
    cmd.args(["-y", "-nostdin", "-loglevel", "error", "-i"])
        .arg(source_path)
        .args(["-af", &filter, "-ar", "48000", "-ac", "2", "-c:a", "pcm_s16le"]);
    if embed_ai_act {
        let comment = format!("ai_generated_audio=true;model={model_revision};standard=eu-ai-act-art50;cut={cut_id}");
        cmd.args(["-metadata", &format!("comment={comment}")]);
    }
    let out = cmd
        .arg(target_path)
        .output()
        .map_err(|e| format!("Failed running ffmpeg trim: {e}"))?;
    if !out.status.success() {
        return Err(format!("FFmpeg cut failed: {}", String::from_utf8_lossy(&out.stderr)));
    }
    Ok(())
}

pub fn transcode_for_library_upload(
    ffmpeg_path: &Path,
    source_path: &Path,
    out_flac: &Path,
    out_opus: &Path,
    model_revision: &str,
    take_id: &str,
) -> Result<(), String> {
    let comment = format!("ai_generated_audio=true;model={model_revision};standard=eu-ai-act-art50;take={take_id}");
    let flac_out = quiet_command(ffmpeg_path)
        .args(["-y", "-nostdin", "-loglevel", "error", "-i"])
        .arg(source_path)
        .args([
            "-ar", "48000", "-ac", "2", "-sample_fmt", "s16",
            "-c:a", "flac", "-metadata", &format!("comment={comment}"),
        ])
        .arg(out_flac)
        .output()
        .map_err(|e| format!("FFmpeg FLAC transcode failed: {e}"))?;
    if !flac_out.status.success() {
        return Err(format!("FFmpeg FLAC error: {}", String::from_utf8_lossy(&flac_out.stderr)));
    }

    let opus_out = quiet_command(ffmpeg_path)
        .args(["-y", "-nostdin", "-loglevel", "error", "-i"])
        .arg(source_path)
        .args(["-ar", "48000", "-ac", "2", "-c:a", "libopus", "-b:a", "128k"])
        .arg(out_opus)
        .output()
        .map_err(|e| format!("FFmpeg Opus transcode failed: {e}"))?;
    if !opus_out.status.success() {
        return Err(format!("FFmpeg Opus error: {}", String::from_utf8_lossy(&opus_out.stderr)));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_opts() -> VideoMixCommandOptions {
        VideoMixCommandOptions {
            video_path: "/tmp/in.mp4".into(),
            music_path: "/tmp/music.wav".into(),
            output_path: "/tmp/out.mp4".into(),
            video_duration_sec: 45.0,
            music_duration_sec: 20.0,
            source_has_audio: true,
            music_offset_sec: 2.0,
            fade_in_sec: 0.3,
            fade_out_sec: 1.5,
            short_music_mode: "seamless_loop".into(),
            ducking_mode: "adaptive_sidechain".into(),
            ducking_db: -14.0,
            loudness_preset: "social".into(),
            video_mode: "hw_h264".into(),
            hw_encoder: "h264_videotoolbox".into(),
            embed_ai_act: true,
            model_revision: "ace-step-1.5-xl-turbo".into(),
            take_id: "take_abc".into(),
        }
    }

    #[test]
    fn loop_covers_offset_and_import_has_no_ai_label() {
        let mut opts = sample_opts();
        opts.music_duration_sec = 40.0;
        opts.video_duration_sec = 30.0;
        opts.music_offset_sec = 20.0;
        opts.embed_ai_act = false;
        opts.model_revision = "local-import".into();
        for mode in ["copy", "audio_only_wav"] {
            opts.video_mode = mode.into();
            let args = build_video_mix_args(&opts).join(" ");
            assert!(args.contains("-stream_loop -1"));
            assert!(args.contains("atrim=start=20.00:duration=30.00"));
            assert!(!args.contains("ai_generated_audio"));
        }
        opts.music_offset_sec = 10.0;
        assert!(!build_video_mix_args(&opts).contains(&"-stream_loop".to_string()));
    }

    #[test]
    fn ffmpeg_offset_loop_keeps_last_seconds_audible_and_respects_provenance() {
        let tools = check_media_tools(None, None);
        let (Some(ff), Some(fp)) = (&tools.ffmpeg_path, &tools.ffprobe_path) else { return; };
        let dir = std::env::temp_dir().join(format!("video-test-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let mut opts = sample_opts();
        opts.video_path = dir.join("video.mp4").to_string_lossy().into();
        opts.music_path = dir.join("tone.wav").to_string_lossy().into();
        opts.video_duration_sec = 0.0;
        opts.music_duration_sec = 40.0;
        opts.music_offset_sec = 20.0;
        assert!(quiet_command(ff).args(["-v", "error", "-f", "lavfi", "-i",
            "color=black:s=64x64:r=10:d=30", "-c:v", "mpeg4", &opts.video_path]).status().unwrap().success());
        assert!(quiet_command(ff).args(["-v", "error", "-f", "lavfi", "-i",
            "sine=frequency=350:duration=40:sample_rate=48000", &opts.music_path]).status().unwrap().success());
        for (mode, filename, ai) in [("audio_only_wav", "out.wav", false), ("copy", "out.mp4", true)] {
            opts.video_mode = mode.into();
            opts.embed_ai_act = ai;
            opts.output_path = dir.join(filename).to_string_lossy().into();
            let out = execute_offline_video_mix(&tools, opts.clone()).unwrap();
            assert!((out.duration_sec - 30.0).abs() < 0.1);
            let audio = quiet_command(ff).args(["-v", "error", "-ss", "27", "-i", &out.output_path,
                "-t", "1", "-f", "s16le", "-ac", "1", "-ar", "8000", "-"]).output().unwrap();
            assert!(audio.status.success());
            let peak = audio.stdout.chunks_exact(2)
                .map(|w| i16::from_le_bytes([w[0], w[1]]).unsigned_abs()).max().unwrap();
            assert!(peak > 1000, "{filename} silent near the end");
            let info = quiet_command(fp).args(["-v", "error", "-show_entries", "format_tags=comment",
                &out.output_path]).output().unwrap();
            assert!(info.status.success());
            assert_eq!(String::from_utf8_lossy(&info.stdout).contains("ai_generated_audio=true"), ai);
        }
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn builds_adaptive_sidechain_and_loop_args() {
        let args = build_video_mix_args(&sample_opts());
        let joined = args.join(" ");
        assert!(joined.contains("-stream_loop -1"));
        assert!(joined.contains("sidechaincompress="));
        assert!(joined.contains("loudnorm=I=-16.0"));
        assert!(joined.contains("-c:v h264_videotoolbox"));
        assert!(joined.contains("eu-ai-act-art50"));
        assert!(joined.contains("-movflags +faststart"));
    }

    #[test]
    fn builds_constant_ducking_copy_and_no_audio_variants() {
        let mut opts = sample_opts();
        opts.short_music_mode = "once_fade".into();
        opts.ducking_mode = "constant".into();
        opts.ducking_db = -18.0;
        opts.loudness_preset = "youtube".into();
        opts.video_mode = "copy".into();
        let joined = build_video_mix_args(&opts).join(" ");
        assert!(!joined.contains("-stream_loop"));
        assert!(joined.contains("volume=-18.0dB"));
        assert!(joined.contains("loudnorm=I=-14.0"));
        assert!(joined.contains("-c:v copy"));

        opts.source_has_audio = false;
        opts.video_mode = "audio_only_wav".into();
        let wav_joined = build_video_mix_args(&opts).join(" ");
        assert!(!wav_joined.contains("[0:a]"));
        assert!(wav_joined.contains("-vn -c:a pcm_s16le"));
        // Short music (20s - 2s offset = 18s) on 45s silent video pads to 45s and fades out at 16.5s
        assert!(wav_joined.contains("atrim=start=2.00:duration=18.00"));
        assert!(wav_joined.contains("afade=t=out:st=16.50:d=1.50"));
        assert!(wav_joined.contains("apad=whole_dur=45.00"));
    }

    #[test]
    fn once_fade_with_video_audio_fades_at_music_end_and_pads_both_streams() {
        let mut opts = sample_opts();
        opts.short_music_mode = "once_fade".into();
        opts.music_offset_sec = 0.0;
        opts.music_duration_sec = 15.0;
        opts.video_duration_sec = 60.0;
        opts.fade_out_sec = 2.0;
        opts.source_has_audio = true;
        let joined = build_video_mix_args(&opts).join(" ");
        assert!(joined.contains("afade=t=out:st=13.00:d=2.00"));
        assert!(joined.contains("[0:a]apad=whole_dur=60.00,atrim=0:60.00"));
        assert!(joined.contains("apad=whole_dur=60.00"));
    }

    #[test]
    fn export_take_copy_never_overwrites_and_preserves_detected_extension() {
        let dir = std::env::temp_dir().join(format!("ls_exp_test_{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let src_mp3 = dir.join("source.bin");
        fs::write(&src_mp3, b"ID3\x04\x00test-mp3-payload-1").unwrap();
        let src_mp3_2 = dir.join("source2.bin");
        fs::write(&src_mp3_2, b"ID3\x04\x00test-mp3-payload-222").unwrap();

        let (p1, sha1) = export_take_copy_to_dir(&dir, &src_mp3.to_string_lossy(), "same-title.wav", "m", "t1").unwrap();
        let (p2, sha2) = export_take_copy_to_dir(&dir, &src_mp3_2.to_string_lossy(), "same-title.wav", "m", "t2").unwrap();
        assert_ne!(p1, p2);
        assert_ne!(sha1, sha2);
        assert!(p1.ends_with(".mp3"));
        assert!(p2.ends_with("-2.mp3"));
        assert_eq!(compute_file_sha256(Path::new(&p1)).unwrap(), sha1);
        let _ = fs::remove_dir_all(&dir);
    }
}
