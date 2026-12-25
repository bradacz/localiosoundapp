import React, { useEffect, useRef, useState } from 'react';
import { CheckCircle2, Film, FolderOpen, Loader2, Volume2, VolumeX, AlertTriangle } from 'lucide-react';
import type { MediaToolsStatus, TakeRecord, VideoMixResult, VideoProbeResult } from '../types';
import { desktopApi, isTauriRuntime, mediaUrlFromPath } from '../lib/ipc';
import { WaveformCanvas } from './WaveformCanvas';
import type { Lang } from '../i18n/strings';

interface VideoMixPanelProps {
  lang: Lang;
  take: TakeRecord | null;
  pinnedVideoDuration: number | null;
  onPinVideoDuration: (dur: number | null) => void;
}

export const VideoMixPanel: React.FC<VideoMixPanelProps> = ({
  lang,
  take,
  pinnedVideoDuration,
  onPinVideoDuration,
}) => {
  const [tools, setTools] = useState<MediaToolsStatus | null>(null);
  const [videoPath, setVideoPath] = useState<string | null>(null);
  const [videoUrl, setVideoUrl] = useState<string | null>(null);
  const [videoName, setVideoName] = useState<string | null>(null);
  const [probe, setProbe] = useState<VideoProbeResult | null>(null);

  const [previewMode, setPreviewMode] = useState<'mix' | 'original'>('mix');
  const [offsetSec, setOffsetSec] = useState(0);
  const [duckingMode, setDuckingMode] = useState<'adaptive_sidechain' | 'constant' | 'none'>('adaptive_sidechain');
  const [duckingDb, setDuckingDb] = useState(-14);
  const [shortMusicMode, setShortMusicMode] = useState<'seamless_loop' | 'once_fade'>('seamless_loop');
  const [loudnessPreset, setLoudnessPreset] = useState<'social' | 'youtube'>('social');
  const [videoMode, setVideoMode] = useState<'copy' | 'hw_h264' | 'audio_only_wav'>('copy');

  const [rendering, setRendering] = useState(false);
  const [result, setResult] = useState<VideoMixResult | null>(null);
  const [error, setError] = useState<string | null>(null);

  const videoRef = useRef<HTMLVideoElement | null>(null);
  const musicRef = useRef<HTMLAudioElement | null>(null);
  const blobUrlRef = useRef<string | null>(null);

  useEffect(() => {
    void desktopApi.checkMediaTools().then(setTools).catch(() => setTools(null));
    return () => {
      if (blobUrlRef.current) {
        URL.revokeObjectURL(blobUrlRef.current);
        blobUrlRef.current = null;
      }
    };
  }, []);

  const musicUrl = take ? mediaUrlFromPath(take.file_path) : null;

  // Live volume sync for A/B preview (Original vs Mix)
  useEffect(() => {
    const audio = musicRef.current;
    if (!audio) return;
    if (previewMode === 'original') {
      audio.volume = 0;
    } else if (duckingMode === 'none') {
      audio.volume = 0.85;
    } else {
      const linear = Math.pow(10, duckingDb / 20);
      audio.volume = Math.max(0.08, Math.min(0.95, linear * 1.8));
    }
  }, [previewMode, duckingMode, duckingDb]);

  const syncMusicToVideo = (playToo: boolean) => {
    const vid = videoRef.current;
    const aud = musicRef.current;
    if (!vid || !aud || !musicUrl || !take) return;
    const targetTime = Math.max(0, vid.currentTime + offsetSec);
    if (shortMusicMode === 'seamless_loop' && take.duration_sec > 0) {
      aud.currentTime = targetTime % take.duration_sec;
    } else {
      aud.currentTime = Math.min(targetTime, Math.max(0, take.duration_sec - 0.1));
    }
    if (playToo) void aud.play().catch(() => {});
  };

  const handleNativePick = async () => {
    setError(null);
    setResult(null);
    try {
      const path = await desktopApi.pickLocalVideo();
      if (!path) return;
      setVideoPath(path);
      setVideoName(path.split(/[\\/]/).pop() || path);
      const url = mediaUrlFromPath(path);
      setVideoUrl(url);
      if (tools?.ffprobe_found) {
        try {
          const p = await desktopApi.probeLocalVideo(path);
          setProbe(p);
          if (p.duration_sec > 0) onPinVideoDuration(p.duration_sec);
        } catch {
          setProbe(null);
        }
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const handleFileInput = (file: File | undefined) => {
    if (!file) return;
    if (blobUrlRef.current) {
      URL.revokeObjectURL(blobUrlRef.current);
    }
    const nextUrl = URL.createObjectURL(file);
    blobUrlRef.current = nextUrl;
    setResult(null);
    setError(null);
    setVideoName(file.name);
    setVideoUrl(nextUrl);
    const maybePath = (file as File & { path?: string }).path;
    if (maybePath) {
      setVideoPath(maybePath);
    } else {
      setVideoPath(null);
    }
  };

  const handleExport = async () => {
    if (!videoPath || !take) return;
    setRendering(true);
    setError(null);
    setResult(null);
    try {
      const res = await desktopApi.renderOfflineVideoMix({
        video_path: videoPath,
        take_id: take.id,
        music_offset_sec: offsetSec,
        short_music_mode: shortMusicMode,
        ducking_mode: duckingMode,
        ducking_db: duckingDb,
        loudness_preset: loudnessPreset,
        video_mode: videoMode,
      });
      setResult(res);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setRendering(false);
    }
  };

  return (
    <div className="space-y-3.5">
      {/* FFmpeg status pill */}
      <div
        className={`p-2.5 rounded-lg border text-[11px] font-mono flex items-center gap-2 ${
          tools?.ffmpeg_found
            ? 'bg-emerald-500/10 border-emerald-500/25 text-emerald-300'
            : 'bg-amber-500/10 border-amber-500/25 text-amber-300'
        }`}
      >
        {tools?.ffmpeg_found ? (
          <>
            <CheckCircle2 className="w-3.5 h-3.5 shrink-0" />
            <span className="truncate">FFmpeg OK · {tools.recommended_video_encoder}</span>
          </>
        ) : (
          <>
            <AlertTriangle className="w-3.5 h-3.5 shrink-0" />
            <span>
              {(() => {
                const cmd =
                  tools?.platform === 'windows'
                    ? 'winget install Gyan.FFmpeg'
                    : tools?.platform === 'linux'
                      ? 'sudo apt install ffmpeg'
                      : 'brew install ffmpeg';
                return lang === 'cs'
                  ? `FFmpeg nenalezen (pro export: ${cmd})`
                  : `FFmpeg not found (run: ${cmd})`;
              })()}
            </span>
          </>
        )}
      </div>

      {/* Video selector */}
      <div className="bg-[#111318] border border-dashed border-white/[0.16] rounded-xl p-3.5 text-center space-y-2">
        <Film className="w-5 h-5 mx-auto text-[#FF5A36]" />
        <div className="text-[12px] font-medium text-white truncate">
          {videoName || (lang === 'cs' ? 'Vyberte lokální video (MP4/MOV)' : 'Select local video (MP4/MOV)')}
        </div>
        <div className="flex items-center justify-center gap-2">
          {isTauriRuntime() && (
            <button
              type="button"
              onClick={() => void handleNativePick()}
              className="px-2.5 py-1 rounded-md bg-[#FF5A36]/20 hover:bg-[#FF5A36]/30 border border-[#FF5A36]/40 text-[11px] font-medium text-[#FF8A3D]"
            >
              {lang === 'cs' ? 'Vybrat video…' : 'Choose video…'}
            </button>
          )}
          <label className="px-2.5 py-1 rounded-md bg-white/[0.06] hover:bg-white/[0.1] border border-white/[0.08] text-[11px] text-[#C4CBD6] cursor-pointer">
            <input
              type="file"
              accept="video/mp4,video/quicktime,video/webm"
              className="hidden"
              onChange={(e) => handleFileInput(e.target.files?.[0])}
            />
            {lang === 'cs' ? 'Náhled souboru' : 'Load preview'}
          </label>
        </div>
        <div className="text-[10.5px] text-[#687283]">
          {lang === 'cs' ? 'Video nikdy neopustí váš počítač.' : 'Video never leaves your computer.'}
        </div>
      </div>

      {/* Live Video + Synced Music Preview */}
      {videoUrl && (
        <div className="space-y-2">
          <div className="rounded-lg overflow-hidden bg-black border border-white/[0.08]">
            <video
              ref={videoRef}
              src={videoUrl}
              controls
              className="w-full max-h-[200px]"
              onLoadedMetadata={(e) => {
                const dur = e.currentTarget.duration;
                if (Number.isFinite(dur) && dur > 0) onPinVideoDuration(dur);
              }}
              onPlay={() => syncMusicToVideo(true)}
              onPause={() => musicRef.current?.pause()}
              onSeeked={() => syncMusicToVideo(!videoRef.current?.paused)}
              onEnded={() => musicRef.current?.pause()}
            />
          </div>

          {musicUrl && (
            <audio
              ref={musicRef}
              src={musicUrl}
              loop={shortMusicMode === 'seamless_loop'}
              preload="auto"
              className="hidden"
            />
          )}

          {/* Live A/B Switch */}
          <div className="flex items-center gap-1 bg-[#111318] border border-white/[0.08] rounded-lg p-0.5 text-[11.5px]">
            <button
              type="button"
              onClick={() => setPreviewMode('original')}
              className={`flex-1 py-1 rounded flex items-center justify-center gap-1 transition ${
                previewMode === 'original' ? 'bg-white/[0.12] text-white' : 'text-[#687283] hover:text-white'
              }`}
            >
              <VolumeX className="w-3.5 h-3.5" /> {lang === 'cs' ? 'Originál' : 'Original'}
            </button>
            <button
              type="button"
              onClick={() => setPreviewMode('mix')}
              className={`flex-1 py-1 rounded flex items-center justify-center gap-1 transition ${
                previewMode === 'mix' ? 'bg-[#FF5A36] text-white' : 'text-[#687283] hover:text-white'
              }`}
            >
              <Volume2 className="w-3.5 h-3.5" /> {lang === 'cs' ? 'Mix s hudbou' : 'With music'}
            </button>
          </div>
        </div>
      )}

      {(probe || pinnedVideoDuration) && (
        <div className="text-[11px] font-mono text-[#9AA3B2] bg-[#111318] border border-white/[0.06] rounded-md px-2.5 py-1.5 flex justify-between">
          <span>
            {probe?.width && probe?.height ? `${probe.width}×${probe.height}` : 'Video'} ·{' '}
            {(probe?.duration_sec ?? pinnedVideoDuration ?? 0).toFixed(1)}s
          </span>
          {probe && <span>{probe.has_audio ? 'Audio ✓' : 'Mute'}</span>}
        </div>
      )}

      {/* Music offset */}
      {take && (
        <div className="space-y-1.5">
          <div className="flex justify-between text-[11px] text-[#9AA3B2]">
            <span>{lang === 'cs' ? 'Začátek hudby (offset)' : 'Music offset'}</span>
            <span className="font-mono text-white">{offsetSec.toFixed(1)}s</span>
          </div>
          <div className="bg-[#090A0D] border border-white/[0.05] rounded p-1">
            <WaveformCanvas
              peaksHex={take.peaks_hex}
              height={28}
              onSeek={(ratio) => setOffsetSec(Math.round(ratio * take.duration_sec * 10) / 10)}
            />
          </div>
          <input
            type="range"
            min={0}
            max={Math.max(0, take.duration_sec - 1)}
            step={0.5}
            value={offsetSec}
            onChange={(e) => setOffsetSec(Number(e.target.value))}
            className="w-full accent-[#FF5A36] h-1"
          />
        </div>
      )}

      {/* Mix controls */}
      <div className="space-y-2 text-[11.5px]">
        <label className="block">
          <span className="text-[#9AA3B2]">{lang === 'cs' ? 'Ztišení pod řečí (Ducking)' : 'Speech ducking'}</span>
          <select
            value={duckingMode}
            onChange={(e) => setDuckingMode(e.target.value as typeof duckingMode)}
            className="mt-1 w-full bg-[#111318] border border-white/[0.08] rounded-md px-2 py-1.5 text-white"
          >
            <option value="adaptive_sidechain">{lang === 'cs' ? 'Adaptivní (Sidechain)' : 'Adaptive (Sidechain)'}</option>
            <option value="constant">{lang === 'cs' ? `Konstantní (${duckingDb} dB)` : `Constant (${duckingDb} dB)`}</option>
            <option value="none">{lang === 'cs' ? 'Bez ztišení' : 'No ducking'}</option>
          </select>
        </label>

        {duckingMode === 'constant' && (
          <div className="flex items-center gap-2">
            <input
              type="range"
              min={-24}
              max={-4}
              step={1}
              value={duckingDb}
              onChange={(e) => setDuckingDb(Number(e.target.value))}
              className="flex-1 accent-[#FF5A36] h-1"
            />
            <span className="font-mono text-white w-12 text-right">{duckingDb} dB</span>
          </div>
        )}

        <div className="grid grid-cols-2 gap-2">
          <label className="block">
            <span className="text-[#9AA3B2]">{lang === 'cs' ? 'Kratší hudba' : 'Short music'}</span>
            <select
              value={shortMusicMode}
              onChange={(e) => setShortMusicMode(e.target.value as typeof shortMusicMode)}
              className="mt-1 w-full bg-[#111318] border border-white/[0.08] rounded-md px-2 py-1.5 text-white"
            >
              <option value="seamless_loop">Loop</option>
              <option value="once_fade">{lang === 'cs' ? 'Jednou + fade' : 'Play once + fade'}</option>
            </select>
          </label>
          <label className="block">
            <span className="text-[#9AA3B2]">Loudness</span>
            <select
              value={loudnessPreset}
              onChange={(e) => setLoudnessPreset(e.target.value as typeof loudnessPreset)}
              className="mt-1 w-full bg-[#111318] border border-white/[0.08] rounded-md px-2 py-1.5 text-white"
            >
              <option value="social">Social (-16 LUFS)</option>
              <option value="youtube">YouTube (-14 LUFS)</option>
            </select>
          </label>
        </div>

        <label className="block">
          <span className="text-[#9AA3B2]">{lang === 'cs' ? 'Režim exportu' : 'Export mode'}</span>
          <select
            value={videoMode}
            onChange={(e) => setVideoMode(e.target.value as typeof videoMode)}
            className="mt-1 w-full bg-[#111318] border border-white/[0.08] rounded-md px-2 py-1.5 text-white"
          >
            <option value="copy">{lang === 'cs' ? 'Rychlá kopie obrazu (-c:v copy)' : 'Fast stream copy (-c:v copy)'}</option>
            <option value="hw_h264">
              HW H.264 ({tools?.recommended_video_encoder || 'h264_videotoolbox'})
            </option>
            <option value="audio_only_wav">{lang === 'cs' ? 'Jen finální mix zvuku (WAV)' : 'Audio mix only (WAV)'}</option>
          </select>
        </label>
      </div>

      <button
        type="button"
        disabled={rendering || !videoPath || !take || !tools?.ffmpeg_found}
        onClick={() => void handleExport()}
        className="w-full py-2 rounded-lg bg-gradient-to-r from-[#FF5A36] to-[#FF8A3D] disabled:opacity-40 text-[12.5px] font-semibold text-white flex items-center justify-center gap-2 transition"
      >
        {rendering && <Loader2 className="w-3.5 h-3.5 animate-spin" />}
        {rendering
          ? lang === 'cs'
            ? 'Exportuji…'
            : 'Exporting…'
          : lang === 'cs'
            ? 'Exportovat offline MP4'
            : 'Export offline MP4'}
      </button>

      {error && (
        <div className="p-2.5 rounded-lg bg-rose-500/12 border border-rose-500/30 text-[11.5px] text-rose-300">
          {error}
        </div>
      )}

      {result && (
        <div className="p-3 rounded-lg bg-emerald-500/10 border border-emerald-500/25 space-y-2">
          <div className="text-[12px] font-medium text-emerald-300">
            ✓ {lang === 'cs' ? 'Export dokončen' : 'Export complete'} ({(result.elapsed_ms / 1000).toFixed(1)}s)
          </div>
          <div className="text-[10.5px] font-mono text-[#9AA3B2] break-all">{result.output_path}</div>
          <button
            type="button"
            onClick={() => void desktopApi.revealInFinder(result.output_path)}
            className="flex items-center gap-1.5 px-2.5 py-1 rounded bg-white/[0.08] hover:bg-white/[0.14] text-[11.5px] text-white"
          >
            <FolderOpen className="w-3.5 h-3.5" />
            {lang === 'cs' ? 'Zobrazit ve složce' : 'Show in folder'}
          </button>
        </div>
      )}
    </div>
  );
};
