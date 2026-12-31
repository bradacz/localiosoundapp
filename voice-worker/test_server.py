import base64
import os
import unittest

os.environ["VOICE_DRY_RUN"] = "1"
import server  # noqa: E402


class VoiceWorkerTests(unittest.TestCase):
    def test_dry_run_tts_produces_valid_pcm_wav(self) -> None:
        wav = server.synthesize_tts({"text": "Welcome to LocalioSound Studio.", "voice_id": "af_bella", "speed": 1.0})
        self.assertGreater(len(wav), 44)
        self.assertEqual(wav[:4], b"RIFF")
        self.assertEqual(wav[8:12], b"WAVE")

    def test_dry_run_stt_returns_timed_cues(self) -> None:
        wav = server.synthesize_dry_run_wav("Hello world.")
        res = server.transcribe_stt({"audio_base64": base64.b64encode(wav).decode("ascii"), "language": "en"})
        self.assertIn("text", res)
        self.assertGreaterEqual(len(res["cues"]), 1)
        self.assertIn("start_sec", res["cues"][0])
        self.assertIn("end_sec", res["cues"][0])

    def test_origin_guard_blocks_external_web_origins(self) -> None:
        self.assertTrue(server.is_allowed_origin(None))
        self.assertTrue(server.is_allowed_origin("http://127.0.0.1:5173"))
        self.assertTrue(server.is_allowed_origin("tauri://localhost"))
        self.assertFalse(server.is_allowed_origin("https://evil.example.com"))
        self.assertFalse(server.is_allowed_origin("http://192.168.1.50:8080"))

    def test_heuristic_diarization_alternates_on_turn_pauses(self) -> None:
        cues = [
            {"start_sec": 0.0, "end_sec": 2.0, "text": "Hello"},
            {"start_sec": 2.2, "end_sec": 4.0, "text": "Still speaker one"},
            {"start_sec": 5.2, "end_sec": 7.0, "text": "Now speaker two"},
        ]
        out = server.assign_heuristic_speakers(cues, gap_threshold_sec=0.85)
        self.assertEqual(out[0]["speaker"], "Speaker 1")
        self.assertEqual(out[1]["speaker"], "Speaker 1")
        self.assertEqual(out[2]["speaker"], "Speaker 2")


if __name__ == "__main__":
    unittest.main()
