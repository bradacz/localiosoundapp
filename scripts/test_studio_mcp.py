"""Offline stdio smoke test for the native Studio executable.

Run cargo build --locked --manifest-path src-tauri/Cargo.toml, then
python3 scripts/test_studio_mcp.py. STUDIO_MCP_BIN can select a different build.
"""

import json
import os
from pathlib import Path
import select
import shutil
import subprocess
import sys
import tempfile
import unittest
from contextlib import contextmanager


ROOT = Path(__file__).resolve().parents[1]
BINARY = Path(os.environ.get("STUDIO_MCP_BIN", ROOT / "src-tauri/target/debug/localiosound-desktop")).resolve()


@unittest.skipUnless(sys.platform in ("darwin", "linux"), "Requires HOME-isolated app data")
@unittest.skipUnless(__name__ == "__main__" or BINARY.is_file(), "Build the native executable first")
class StudioMcpSmokeTest(unittest.TestCase):
    def setUp(self):
        self.assertTrue(BINARY.is_file(), f"Build the native executable first: {BINARY}")
        folder = tempfile.TemporaryDirectory(prefix="studio-mcp-smoke-")
        self.addCleanup(folder.cleanup)
        self.home = Path(folder.name).resolve()
        bin_dir = self.home / "bin"
        bin_dir.mkdir()
        for name in ("ffmpeg", "ffprobe"):
            source = shutil.which(name)
            self.assertIsNotNone(source, f"{name} must be on PATH")
            (bin_dir / name).symlink_to(Path(source).resolve())
        # Exclude Demucs, external workers and credentials from the environment.
        self.env = {
            "HOME": str(self.home),
            "XDG_DATA_HOME": str(self.home / "data"),
            "PATH": str(bin_dir),
            "TMPDIR": str(self.home),
        }
        self.source = self.home / "tone.wav"
        subprocess.run(
            ["ffmpeg", "-v", "error", "-nostdin", "-f", "lavfi", "-i",
             "sine=frequency=440:sample_rate=48000:duration=40", "-ac", "2",
             "-c:a", "pcm_s16le", str(self.source)],
            check=True, env=self.env, cwd=self.home, timeout=30,
        )

    @contextmanager
    def studio(self):
        with subprocess.Popen(
            [str(BINARY), "--mcp"], cwd=self.home, env=self.env, text=True, encoding="utf-8",
            stdin=subprocess.PIPE, stdout=subprocess.PIPE,
        ) as process:
            self.process = process
            self.request_id = 0
            try:
                self.rpc("initialize", protocolVersion="2025-03-26", capabilities={},
                         clientInfo={"name": "studio-smoke", "version": "1"})
                # Check the data root before any command that modifies a project.
                data = self.home / ("Library/Application Support" if sys.platform == "darwin" else "data")
                self.assertTrue((data / "LocalioSound/studio.db").is_file())
                yield
            finally:
                process.stdin.close()
                try:
                    process.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    process.kill()
                    raise
            self.assertEqual(process.returncode, 0)

    def rpc(self, method, **params):
        self.request_id += 1
        message = {"jsonrpc": "2.0", "id": self.request_id, "method": method, "params": params}
        print(json.dumps(message), file=self.process.stdin, flush=True)
        self.assertTrue(select.select([self.process.stdout], [], [], 90)[0], f"Timeout in {method}")
        line = self.process.stdout.readline()
        self.assertTrue(line, f"Unexpected EOF in {method}")
        response = json.loads(line)
        self.assertEqual(response["id"], self.request_id)
        self.assertNotIn("error", response)
        return response["result"]

    def tool(self, name, **arguments):
        result = self.rpc("tools/call", name=name, arguments=arguments)
        text = result["content"][0]["text"]
        self.assertFalse(result["isError"], f"{name} failed: {text}")
        return json.loads(text)

    def check_audio(self, item, seconds):
        path = Path(item["file_path"]).resolve(strict=True)
        self.assertIn(self.home, path.parents)
        probe = subprocess.check_output(
            ["ffprobe", "-v", "error", "-select_streams", "a:0", "-show_entries",
             "stream=codec_type,duration", "-of", "json", str(path)],
            env=self.env, cwd=self.home, timeout=20,
        )
        audio = json.loads(probe)["streams"][0]
        self.assertEqual(audio["codec_type"], "audio")
        self.assertAlmostEqual(float(audio["duration"]), seconds, delta=0.05)

    def test_audio_workflow_and_reopen(self):
        with self.studio():
            tools = self.rpc("tools/list")["tools"]
            self.assertEqual(len({t["name"] for t in tools}), 24)
            resources = self.rpc("resources/list")["resources"]
            self.assertEqual({r["uri"] for r in resources}, {
                "localiosound://sessions", "localiosound://providers", "localiosound://status",
            })
            session = self.tool("create_session", title="Regression test")["session"]
            sid = session["id"]
            settings = dict(enabled=True, genre="ambient", bpm_min=88, bpm_max=94)
            self.tool("set_style_dna", session_id=sid, **settings)
            dna = self.tool("get_style_dna", session_id=sid)["style_dna"]
            self.assertEqual({key: dna[key] for key in settings}, settings)
            take = self.tool("import_audio", session_id=sid, file_path=str(self.source))["take"]
            tid = take["id"]
            self.check_audio(take, 40)
            self.assertEqual(take["source_origin_kind"], "imported")
            analysis = self.tool("analyze_track", take_id=tid)["analysis"]
            self.assertAlmostEqual(analysis["duration_sec"], 40, delta=0.05)
            proposals = self.tool("propose_smart_cuts", take_id=tid, target_sec=15)["proposals"]
            self.assertEqual(len(proposals), 3)
            cut = self.tool("create_cut", parent_take_id=tid, start_sec=proposals[0]["start_sec"],
                            duration_sec=15)["cut"]
            self.check_audio(cut, 15)
            master = self.tool("master_track", take_id=tid, target_lufs=-14)["take"]
            self.check_audio(master, 40)
            self.assertEqual(master["source_origin_kind"], "imported")
            stems = self.tool("split_stems", take_id=tid)["stems"]
            self.assertEqual(len({s["file_path"] for s in stems}), 4)
            for stem in stems:
                self.assertEqual(stem["engine"], "dsp_fallback")
                self.check_audio(stem, 40)
            speech = self.tool("create_speech_project", title="Test book", kind="audiobook",
                               source_language="cs", target_language="cs")["project"]

        with self.studio():
            sessions = self.tool("list_sessions")["sessions"]
            self.assertIn(sid, [s["id"] for s in sessions])
            self.assertEqual(self.tool("get_style_dna", session_id=sid)["style_dna"], dna)
            saved = self.tool("list_takes", session_id=sid)["takes"]
            self.assertEqual({t["id"] for t in saved}, {tid, master["id"]})
            details = self.tool("get_take_details", take_id=tid)
            self.assertEqual(details["cuts"][0]["id"], cut["id"])
            self.check_audio(details["cuts"][0], 15)
            self.assertEqual(details["analysis"]["method"], analysis["method"])
            projects = self.tool("list_speech_projects")["speech_projects"]
            self.assertIn(speech["id"], [p["id"] for p in projects])


if __name__ == "__main__":
    unittest.main(verbosity=2)
