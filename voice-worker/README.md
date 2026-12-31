# LocalioSound Local Voice & Whisper Worker (`127.0.0.1:8880`)

Local HTTP server powering **Voice Lab**, **Audiobook Studio**, and **Video Dubbing** in LocalioSound Studio — 100% offline, bound strictly to `127.0.0.1`.

## Quick Start

### macOS (Apple Silicon M1/M2/M3/M4)
```bash
python3 -m venv .venv && source .venv/bin/activate
pip install kokoro soundfile numpy chatterbox-tts mlx-whisper
python3 services/voice-worker/server.py
```

### Linux / Windows (NVIDIA CUDA)
```bash
python3 -m venv .venv && source .venv/bin/activate
pip install kokoro soundfile numpy chatterbox-tts faster-whisper
python3 services/voice-worker/server.py
```

### Dry-Run Mode (Zero Dependencies — Test End-to-End Pipeline Immediately)
```bash
VOICE_DRY_RUN=1 python3 services/voice-worker/server.py
```

## Endpoints
- `GET /health` — Backend readiness (`chatterbox`, `kokoro`, `mlx_whisper`, `faster_whisper`)
- `POST /v1/tts` — Zero-shot voice cloning & expressive synthesis (`audio/wav`)
- `POST /v1/audio/speech` — OpenAI-compatible TTS (`audio/wav`)
- `POST /v1/stt` — Local Whisper transcription with timed dialogue cues (`application/json`)
