#!/usr/bin/env python3
"""
LocalioSound Local Voice & Whisper Worker (127.0.0.1:8880)

Provides a unified, 100% local HTTP API for LocalioSound Studio:
  - GET  /health           -> reports installed local backends (chatterbox, kokoro, mlx_audio, faster_whisper, mlx_whisper)
  - POST /v1/tts           -> Chatterbox (zero-shot clone + emotion) / Kokoro / mlx-audio
  - POST /v1/audio/speech  -> OpenAI-compatible TTS endpoint (Kokoro-82M / Chatterbox)
  - POST /v1/stt           -> Local Whisper transcription + timed cues (mlx-whisper / faster-whisper)

Set VOICE_DRY_RUN=1 for deterministic PCM WAV synthesis without GPU weights (used by automated tests).
"""

from __future__ import annotations

import base64
import hashlib
import json
import math
import os
import struct
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from typing import Any, Dict, List, Optional

HOST = os.environ.get("VOICE_WORKER_HOST", "127.0.0.1")
PORT = int(os.environ.get("VOICE_WORKER_PORT", "8880"))
DRY_RUN = os.environ.get("VOICE_DRY_RUN", "0").strip() in ("1", "true", "yes")

_CHATTERBOX_MODEL: Any = None
_CHATTERBOX_LOCK = threading.Lock()
_KOKORO_PIPELINE: Any = None
_WHISPER_MODEL: Any = None


def _has_module(name: str) -> bool:
    try:
        __import__(name)
        return True
    except Exception:
        return False


def detect_backends() -> Dict[str, bool]:
    return {
        "chatterbox": _has_module("chatterbox"),
        "chatterbox_multilingual": _has_module("chatterbox.mtl_tts"),
        "kokoro": _has_module("kokoro"),
        "mlx_audio": _has_module("mlx_audio"),
        "faster_whisper": _has_module("faster_whisper"),
        "mlx_whisper": _has_module("mlx_whisper"),
        "pyannote": _has_module("pyannote.audio"),
        "dry_run": DRY_RUN,
    }


def _pcm_f32_to_wav_bytes(samples: List[float], sample_rate: int = 24000) -> bytes:
    n = len(samples)
    pcm = bytearray(n * 2)
    pack_into = struct.pack_into
    for i, s in enumerate(samples):
        clamped = max(-1.0, min(1.0, float(s)))
        pack_into("<h", pcm, i * 2, int(round(clamped * 32767.0)))
    data_len = len(pcm)
    header = struct.pack(
        "<4sI4s4sIHHIIHH4sI",
        b"RIFF",
        36 + data_len,
        b"WAVE",
        b"fmt ",
        16,
        1,
        1,
        sample_rate,
        sample_rate * 2,
        2,
        16,
        b"data",
        data_len,
    )
    return header + bytes(pcm)


def synthesize_dry_run_wav(text: str, voice_id: str = "en", speed: float = 1.0) -> bytes:
    """Deterministic gentle speech-cadence WAV for local CI & UI verification without GPU weights."""
    sr = 24000
    words = max(1, len(text.split()))
    dur = max(1.2, min(12.0, (words / 2.6) / max(0.75, min(1.35, speed))))
    total = int(sr * dur)
    digest = hashlib.sha256(f"{voice_id}:{text}".encode("utf-8")).digest()
    f0 = 135.0 + (digest[0] % 85)
    samples = [0.0] * total
    for i in range(total):
        t = i / sr
        syllable = 0.5 + 0.5 * math.sin(2.0 * math.pi * 4.2 * t)
        env = min(1.0, t / 0.05, (dur - t) / 0.08) * (0.35 + 0.65 * syllable)
        sig = (
            0.30 * math.sin(2.0 * math.pi * f0 * t)
            + 0.16 * math.sin(2.0 * math.pi * (f0 * 2.0) * t)
            + 0.08 * math.sin(2.0 * math.pi * (f0 * 3.0) * t)
        )
        samples[i] = math.tanh(sig * env) * 0.72
    return _pcm_f32_to_wav_bytes(samples, sr)


def _speaker_tensor(raw: Any, template: Any) -> Any:
    if (not isinstance(raw, list) or not 1 <= len(raw) <= 4096
            or len(raw) != template.numel()
            or any(type(v) not in (int, float) or not math.isfinite(v) for v in raw)):
        raise ValueError("Invalid speaker embedding for the loaded model")
    tensor = template.new_tensor(raw).reshape_as(template)
    if not tensor.isfinite().all().item():
        raise ValueError("Speaker embedding overflows the model precision")
    return tensor


def _generate_conditioned(model: Any, text: str, kwargs: Dict[str, Any],
                          adapter: Any, multilingual: bool) -> Any:
    # Chatterbox stores conditioning on the model. Never reuse another
    # request's reference voice or adapter, including after a failure.
    original = model.conds
    try:
        if adapter is not None:
            if (not isinstance(adapter, dict) or adapter.get("schema_version") != 1
                    or adapter.get("multilingual") is not multilingual
                    or not kwargs.get("audio_prompt_path")):
                raise ValueError("Speaker adapter requires a matching Chatterbox model and reference WAV")
            model.prepare_conditionals(kwargs.pop("audio_prompt_path"), exaggeration=kwargs["exaggeration"])
            conds = model.conds
            conds.t3.speaker_emb = _speaker_tensor(adapter.get("speaker_embedding"), conds.t3.speaker_emb)
            conds.gen["embedding"] = _speaker_tensor(adapter.get("generator_embedding"), conds.gen["embedding"])
        return model.generate(text, **kwargs)
    finally:
        model.conds = original


def _run_chatterbox(
    text: str,
    ref_wav_bytes: Optional[bytes],
    expressiveness: float,
    language: str = "en",
    adapter: Any = None,
) -> bytes:
    global _CHATTERBOX_MODEL
    import torch  # type: ignore
    import torchaudio  # type: ignore

    device = "cuda" if torch.cuda.is_available() else ("mps" if torch.backends.mps.is_available() else "cpu")
    use_mtl = language.lower().split("-")[0] != "en" and _has_module("chatterbox.mtl_tts")

    if use_mtl:
        from chatterbox.mtl_tts import ChatterboxMultilingualTTS  # type: ignore

        model = ChatterboxMultilingualTTS.from_pretrained(device=device)
    else:
        from chatterbox.tts import ChatterboxTTS  # type: ignore

        if _CHATTERBOX_MODEL is None:
            _CHATTERBOX_MODEL = ChatterboxTTS.from_pretrained(device=device)
        model = _CHATTERBOX_MODEL

    with tempfile.TemporaryDirectory() as tmp:
        ref_path = None
        if ref_wav_bytes:
            ref_path = os.path.join(tmp, "ref.wav")
            with open(ref_path, "wb") as fh:
                fh.write(ref_wav_bytes)
        kwargs: Dict[str, Any] = {
            "audio_prompt_path": ref_path,
            "exaggeration": max(0.1, min(1.0, expressiveness)),
        }
        if use_mtl:
            kwargs["language_id"] = language.lower().split("-")[0]
        wav_tensor = _generate_conditioned(model, text, kwargs, adapter, use_mtl)
        out_path = os.path.join(tmp, "out.wav")
        torchaudio.save(out_path, wav_tensor, model.sr)
        with open(out_path, "rb") as fh:
            return fh.read()


def _run_kokoro(text: str, voice_id: str, speed: float) -> bytes:
    global _KOKORO_PIPELINE
    import numpy as np  # type: ignore
    from kokoro import KPipeline  # type: ignore

    if _KOKORO_PIPELINE is None:
        _KOKORO_PIPELINE = KPipeline(lang_code="a")  # American English

    voice = voice_id if voice_id.startswith(("af_", "am_", "bf_", "bm_")) else "af_bella"
    chunks = []
    for _gs, _ps, audio in _KOKORO_PIPELINE(text, voice=voice, speed=max(0.75, min(1.35, speed))):
        chunks.append(audio)
    if not chunks:
        raise RuntimeError("Kokoro returned empty audio.")
    merged = np.concatenate(chunks).tolist()
    return _pcm_f32_to_wav_bytes(merged, 24000)


def synthesize_tts(payload: Dict[str, Any]) -> bytes:
    text = str(payload.get("text") or payload.get("input") or "").strip()
    if not text:
        raise ValueError("Missing 'text' or 'input'")
    model = str(payload.get("model") or "chatterbox").lower()
    voice_id = str(payload.get("voice_id") or payload.get("voice") or "af_bella")
    speed = float(payload.get("speed") or 1.0)
    expressiveness = float(payload.get("expressiveness") or 0.55)
    language = str(payload.get("language") or "en")
    ref_b64 = payload.get("reference_audio_base64")
    ref_bytes = base64.b64decode(ref_b64) if isinstance(ref_b64, str) and ref_b64.strip() else None

    adapter = payload.get("speaker_adapter")
    if DRY_RUN:
        if adapter is not None:
            raise ValueError("Dry run cannot apply a speaker adapter")
        return synthesize_dry_run_wav(text, voice_id=voice_id, speed=speed)

    backends = detect_backends()
    if adapter is not None and not backends["chatterbox"]:
        raise ValueError("Chatterbox is required for this speaker adapter")
    if backends["chatterbox"] and (adapter is not None or "chatterbox" in model
            or ref_bytes is not None or language.lower() != "en" or not backends["kokoro"]):
        with _CHATTERBOX_LOCK:
            return _run_chatterbox(text, ref_bytes, expressiveness, language=language, adapter=adapter)
    if backends["kokoro"]:
        return _run_kokoro(text, voice_id, speed)

    raise RuntimeError(
        "No local TTS model installed. Install chatterbox-tts or kokoro (see services/voice-worker/README.md), "
        "or start with VOICE_DRY_RUN=1 for testing."
    )


def assign_heuristic_speakers(cues: List[Dict[str, Any]], gap_threshold_sec: float = 0.85) -> List[Dict[str, Any]]:
    """Lightweight pause-based turn alternation when neural pyannote diarization is not installed."""
    if len(cues) <= 1:
        return cues
    speaker_idx = 1
    out: List[Dict[str, Any]] = []
    prev_end = float(cues[0].get("end_sec", 0.0))
    first = dict(cues[0])
    first["speaker"] = f"Speaker {speaker_idx}"
    out.append(first)
    for cue in cues[1:]:
        start = float(cue.get("start_sec", prev_end))
        if start - prev_end >= gap_threshold_sec:
            speaker_idx = 2 if speaker_idx == 1 else 1
        item = dict(cue)
        item["speaker"] = f"Speaker {speaker_idx}"
        out.append(item)
        prev_end = float(cue.get("end_sec", start))
    return out


def _apply_pyannote_diarization(wav_path: str, cues: List[Dict[str, Any]]) -> Optional[List[Dict[str, Any]]]:
    token = os.environ.get("PYANNOTE_AUTH_TOKEN") or os.environ.get("HF_TOKEN")
    if not token or not _has_module("pyannote.audio"):
        return None
    from pyannote.audio import Pipeline  # type: ignore

    pipeline = Pipeline.from_pretrained("pyannote/speaker-diarization-3.1", use_auth_token=token)
    diarization = pipeline(wav_path)
    turns = [(turn.start, turn.end, spk) for turn, _, spk in diarization.itertracks(yield_label=True)]
    if not turns:
        return None
    label_map: Dict[str, str] = {}
    out: List[Dict[str, Any]] = []
    for cue in cues:
        mid = 0.5 * (float(cue["start_sec"]) + float(cue["end_sec"]))
        matched = next((spk for s, e, spk in turns if s <= mid <= e), turns[0][2])
        if matched not in label_map:
            label_map[matched] = f"Speaker {len(label_map) + 1}"
        item = dict(cue)
        item["speaker"] = label_map[matched]
        out.append(item)
    return out


def transcribe_stt(payload: Dict[str, Any]) -> Dict[str, Any]:
    global _WHISPER_MODEL
    audio_b64 = payload.get("audio_base64")
    if not isinstance(audio_b64, str) or not audio_b64.strip():
        raise ValueError("Missing 'audio_base64'")
    language = str(payload.get("language") or "en")
    model_name = str(payload.get("model") or "large-v3-turbo")
    want_diarize = bool(payload.get("diarize", True))
    raw = base64.b64decode(audio_b64)

    if DRY_RUN:
        cues = [
            {"start_sec": 0.4, "end_sec": 3.8, "speaker": "Speaker 1", "text": "Welcome to LocalioSound Studio."},
            {"start_sec": 4.9, "end_sec": 8.1, "speaker": "Speaker 2", "text": "This is a dry-run local Whisper transcript."},
        ]
        return {
            "text": "Welcome to LocalioSound Studio. This is a dry-run local Whisper transcript.",
            "language": language,
            "diarization_method": "dry_run",
            "cues": assign_heuristic_speakers(cues) if want_diarize else cues,
        }

    backends = detect_backends()
    with tempfile.TemporaryDirectory() as tmp:
        in_path = os.path.join(tmp, "audio.wav")
        with open(in_path, "wb") as fh:
            fh.write(raw)

        if backends["mlx_whisper"]:
            import mlx_whisper  # type: ignore

            res = mlx_whisper.transcribe(
                in_path,
                path_or_hf_repo=f"mlx-community/whisper-{model_name}",
                language=None if language == "auto" else language,
            )
            cues = [
                {
                    "start_sec": round(float(s["start"]), 2),
                    "end_sec": round(float(s["end"]), 2),
                    "speaker": "Speaker 1",
                    "text": str(s["text"]).strip(),
                }
                for s in res.get("segments", [])
                if str(s.get("text", "")).strip()
            ]
            method = "none"
            if want_diarize:
                py = _apply_pyannote_diarization(in_path, cues)
                if py is not None:
                    cues, method = py, "pyannote"
                else:
                    cues, method = assign_heuristic_speakers(cues), "pause_heuristic"
            return {
                "text": str(res.get("text", "")).strip(),
                "language": res.get("language", language),
                "diarization_method": method,
                "cues": cues,
            }

        if backends["faster_whisper"]:
            from faster_whisper import WhisperModel  # type: ignore

            if _WHISPER_MODEL is None:
                _WHISPER_MODEL = WhisperModel(model_name, device="auto", compute_type="int8")
            segs, info = _WHISPER_MODEL.transcribe(in_path, language=None if language == "auto" else language, vad_filter=True)
            cues = []
            full = []
            for s in segs:
                txt = s.text.strip()
                if txt:
                    full.append(txt)
                    cues.append({
                        "start_sec": round(float(s.start), 2),
                        "end_sec": round(float(s.end), 2),
                        "speaker": "Speaker 1",
                        "text": txt,
                    })
            method = "none"
            if want_diarize:
                py = _apply_pyannote_diarization(in_path, cues)
                if py is not None:
                    cues, method = py, "pyannote"
                else:
                    cues, method = assign_heuristic_speakers(cues), "pause_heuristic"
            return {
                "text": " ".join(full),
                "language": getattr(info, "language", language),
                "diarization_method": method,
                "cues": cues,
            }

    raise RuntimeError(
        "No local Whisper backend installed. Install mlx-whisper (macOS) or faster-whisper (CUDA/CPU), "
        "or start with VOICE_DRY_RUN=1 for testing."
    )


def is_allowed_origin(origin: Optional[str]) -> bool:
    """Reject cross-site browser requests (DNS rebinding / CSRF guard)."""
    if not origin:
        return True
    low = origin.strip().lower()
    return (
        low.startswith("http://127.0.0.1")
        or low.startswith("http://localhost")
        or low.startswith("tauri://")
        or low.startswith("https://tauri.localhost")
    )


class VoiceWorkerHandler(BaseHTTPRequestHandler):
    def _send_json(self, code: int, obj: Dict[str, Any]) -> None:
        body = json.dumps(obj).encode("utf-8")
        self.send_response(code)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        if DRY_RUN:
            self.send_header("X-LocalioSound-Dry-Run", "1")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def _check_origin(self) -> bool:
        origin = self.headers.get("Origin")
        if not is_allowed_origin(origin):
            self._send_json(403, {"error": "forbidden_origin"})
            return False
        return True

    def _read_json(self) -> Dict[str, Any]:
        length = int(self.headers.get("Content-Length", "0"))
        if length <= 0 or length > 50 * 1024 * 1024:
            raise ValueError("Invalid request body size")
        raw = self.rfile.read(length)
        return json.loads(raw.decode("utf-8"))

    def do_GET(self) -> None:
        if not self._check_origin():
            return
        if self.path == "/health":
            self._send_json(200, {"ok": True, "service": "localiosound-voice-worker", "backends": detect_backends()})
            return
        self._send_json(404, {"error": "not_found"})

    def do_POST(self) -> None:
        if not self._check_origin():
            return
        try:
            payload = self._read_json()
            if self.path in ("/v1/tts", "/v1/audio/speech"):
                wav = synthesize_tts(payload)
                self.send_response(200)
                self.send_header("Content-Type", "audio/wav")
                if payload.get("speaker_adapter") is not None:
                    self.send_header("X-LocalioSound-Adapter", "speaker-v1")
                if DRY_RUN:
                    self.send_header("X-LocalioSound-Dry-Run", "1")
                self.send_header("Content-Length", str(len(wav)))
                self.end_headers()
                self.wfile.write(wav)
                return
            if self.path == "/v1/stt":
                result = transcribe_stt(payload)
                self._send_json(200, result)
                return
            self._send_json(404, {"error": "not_found"})
        except Exception as exc:
            self._send_json(400, {"error": str(exc)})


def main() -> None:
    server = ThreadingHTTPServer((HOST, PORT), VoiceWorkerHandler)
    print(f"LocalioSound Voice Worker listening on http://{HOST}:{PORT} · backends={detect_backends()}", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()


if __name__ == "__main__":
    main()
