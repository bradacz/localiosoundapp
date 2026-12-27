import React, { useEffect, useState } from 'react';
import {
  Check,
  Film,
  Plus,
  Save,
  Sparkles,
  Trash2,
  X,
} from 'lucide-react';
import type {
  MusicCueSuggestion,
  TakeRecord,
  VideoAnalysisReport,
  VideoCutMarker,
  VideoTimelineClip,
  VideoTimelineState,
} from '../types';
import { desktopApi } from '../lib/ipc';
import type { Lang } from '../i18n/strings';

interface VideoTimelineModalProps {
  open: boolean;
  lang: Lang;
  sessionId: string;
  videoPath: string | null;
  videoDurationSec: number;
  sessionTakes: TakeRecord[];
  onClose: () => void;
  onOpenHelp?: () => void;
}

export const VideoTimelineModal: React.FC<VideoTimelineModalProps> = ({
  open,
  lang,
  sessionId,
  videoPath,
  videoDurationSec,
  sessionTakes,
  onClose,
  onOpenHelp,
}) => {
  const cs = lang === 'cs';
  const [detectScenes, setDetectScenes] = useState(true);
  const [detectSpeech, setDetectSpeech] = useState(true);
  const [analysis, setAnalysis] = useState<VideoAnalysisReport | null>(null);
  const [cues, setCues] = useState<MusicCueSuggestion[]>([]);
  const [clips, setClips] = useState<VideoTimelineClip[]>([]);
  const [markers, setMarkers] = useState<VideoCutMarker[]>([]);
  const [duckingMode, setDuckingMode] = useState('adaptive_sidechain');
  const [loudnessPreset, setLoudnessPreset] = useState('social');
  const [videoMode, setVideoMode] = useState<'copy' | 'hw_h264' | 'audio_only_wav'>('copy');
  const [probedHasAudio, setProbedHasAudio] = useState<boolean | null>(null);
  const [probedFps, setProbedFps] = useState<number | null>(null);
  const [probedDuration, setProbedDuration] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open || !sessionId) return;
    let cancelled = false;
    // Immediately clear prior session state so clips/markers from Session A NEVER leak into Session B
    setClips([]);
    setMarkers([]);
    setCues([]);
    setAnalysis(null);
    setDuckingMode('adaptive_sidechain');
    setLoudnessPreset('social');
    setVideoMode('copy');
    setError(null);
    setNotice(null);
    setProbedHasAudio(null);
    setProbedFps(null);
    setProbedDuration(null);

    if (videoPath) {
      void desktopApi
        .probeLocalVideo(videoPath)
        .then((info) => {
          if (cancelled) return;
          setProbedHasAudio(info.has_audio);
          setProbedFps(info.fps ?? null);
          if (Number.isFinite(info.duration_sec) && info.duration_sec > 0.5) {
            setProbedDuration(info.duration_sec);
          }
        })
        .catch(() => {
          // Backend also probes authoritatively during export
        });
    }
    void desktopApi.getVideoTimeline(sessionId).then((raw) => {
      if (cancelled || !raw) return;
      try {
        const parsed = JSON.parse(raw) as VideoTimelineState;
        if (parsed.clips) setClips(parsed.clips);
        if (parsed.markers) setMarkers(parsed.markers);
        if (parsed.ducking_mode) setDuckingMode(parsed.ducking_mode);
        if (parsed.loudness_preset) setLoudnessPreset(String(parsed.loudness_preset));
        if (parsed.video_mode === 'copy' || parsed.video_mode === 'hw_h264' || parsed.video_mode === 'audio_only_wav') {
          setVideoMode(parsed.video_mode);
        }
      } catch {
        // ignore invalid json
      }
    });
    return () => {
      cancelled = true;
    };
  }, [open, sessionId, videoPath]);

  if (!open) return null;

  const effectiveDur = Math.max(1, probedDuration || videoDurationSec || analysis?.duration_sec || 30);

  const runAnalysis = async () => {
    if (!videoPath) {
      setError(cs ? 'Nejdříve vyberte video v panelu Video Mix.' : 'Select a video in Video Mix panel first.');
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const rep = await desktopApi.analyzeVideoLocal(videoPath, detectScenes, detectSpeech);
      setAnalysis(rep);
      setMarkers(rep.scene_cuts);
      const plan = await desktopApi.buildVideoMusicPlan(sessionId, rep);
      setCues(plan);
      const speechCount = rep.speech_segments.filter((s) => s.kind === 'speech').length;
      setNotice(
        cs
          ? `Analýza dokončena lokálně (${rep.scene_cuts.length} střihů, ${speechCount} hlasových úseků).`
          : `Local analysis complete (${rep.scene_cuts.length} cuts, ${speechCount} speech segments).`,
      );
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setError(msg);
      if (msg.includes('FFMPEG_REQUIRED')) onOpenHelp?.();
    } finally {
      setBusy(false);
    }
  };

  const addClipFromTake = (take: TakeRecord, startSec = 0, durSec?: number) => {
    if (!take.file_path) return;
    const clip: VideoTimelineClip = {
      id: `vclip_${Date.now()}_${Math.random().toString(36).slice(2, 6)}`,
      take_id: take.id,
      label: cs ? take.title_cs : take.title_en,
      file_path: take.file_path,
      video_start_sec: Number(startSec.toFixed(2)),
      duration_sec: Number(Math.min(take.duration_sec, durSec ?? Math.min(effectiveDur, take.duration_sec)).toFixed(2)),
      music_offset_sec: 0,
      fade_in_sec: 0.3,
      fade_out_sec: 1.0,
      gain_db: 0,
      ducking_db: -12,
    };
    setClips((prev) => [...prev, clip]);
  };

  const buildState = (): VideoTimelineState => ({
    video_path: videoPath ?? '',
    video_duration_sec: effectiveDur,
    fps: analysis?.fps ?? probedFps ?? null,
    has_audio: analysis?.has_audio ?? probedHasAudio ?? false,
    clips,
    markers,
    ducking_mode: duckingMode,
    loudness_preset: loudnessPreset,
    video_mode: videoMode,
  });

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4"
      role="dialog"
      aria-modal="true"
      aria-label={cs ? 'Časová osa videa' : 'Video Timeline'}
    >
      <div className="w-full max-w-5xl max-h-[90vh] flex flex-col rounded-2xl bg-[#0D0F14] border border-white/[0.1] overflow-hidden shadow-2xl">
        <header className="px-5 py-3 border-b border-white/[0.07] flex items-center justify-between">
          <div>
            <h2 className="text-[15px] font-semibold text-white flex items-center gap-2">
              <Film className="w-4 h-4 text-[#FF5A36]" />
              {cs ? 'Časová osa videa & hudební plán' : 'Video Timeline & Music Cue Plan'}
            </h2>
            <div className="text-[11px] font-mono text-[#687283] truncate max-w-xl">
              {videoPath || (cs ? 'Žádné video není připnuté' : 'No video pinned')} · {effectiveDur.toFixed(1)}s
            </div>
          </div>
          <button type="button" onClick={onClose} className="p-1.5 rounded hover:bg-white/[0.08] text-[#9AA3B2] hover:text-white">
            <X className="w-4 h-4" />
          </button>
        </header>

        <div className="flex-1 overflow-y-auto p-5 space-y-4 text-[12px]">
          {error && <div className="p-3 rounded-lg bg-rose-500/12 border border-rose-500/30 text-rose-300">{error}</div>}
          {notice && <div className="p-2.5 rounded-lg bg-emerald-500/12 border border-emerald-500/30 text-emerald-300">{notice}</div>}
          {(() => {
            const ownIds = new Set(sessionTakes.map((t) => t.id));
            const foreignClips = clips.filter((c) => c.take_id && !ownIds.has(c.take_id));
            if (foreignClips.length === 0) return null;
            return (
              <div className="p-3 rounded-lg bg-amber-500/12 border border-amber-500/35 text-amber-200 flex items-center justify-between gap-3 flex-wrap">
                <span>
                  {cs
                    ? `Časová osa obsahuje ${foreignClips.length} cizí/chybějící klip(y) z jiného projektu.`
                    : `Timeline contains ${foreignClips.length} foreign/missing clip(s) from another project.`}
                </span>
                <button
                  type="button"
                  onClick={() => setClips((prev) => prev.filter((c) => !c.take_id || ownIds.has(c.take_id)))}
                  className="px-2.5 py-1 rounded bg-amber-500/25 hover:bg-amber-500/35 text-white text-[11px] font-medium"
                >
                  {cs ? 'Odstranit cizí klipy' : 'Remove foreign clips'}
                </button>
              </div>
            );
          })()}

          {/* Local Analysis controls */}
          <div className="flex items-center gap-3 flex-wrap rounded-xl bg-[#111318] border border-white/[0.07] p-3">
            <label className="flex items-center gap-1.5 text-[#C4CBD6] cursor-pointer">
              <input type="checkbox" checked={detectScenes} onChange={(e) => setDetectScenes(e.target.checked)} className="accent-[#FF5A36]" />
              {cs ? 'Detekce střihů (lokálně)' : 'Scene cuts (local)'}
            </label>
            <label className="flex items-center gap-1.5 text-[#C4CBD6] cursor-pointer">
              <input type="checkbox" checked={detectSpeech} onChange={(e) => setDetectSpeech(e.target.checked)} className="accent-[#FF5A36]" />
              {cs ? 'Detekce řeči (lokálně)' : 'Speech activity (local)'}
            </label>
            <button
              type="button"
              disabled={busy || !videoPath}
              onClick={() => void runAnalysis()}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-[#FF5A36]/20 hover:bg-[#FF5A36]/30 border border-[#FF5A36]/40 text-[#FF8A3D] font-medium disabled:opacity-40"
            >
              <Sparkles className="w-3.5 h-3.5" />
              {busy ? (cs ? 'Analyzuji…' : 'Analyzing…') : (cs ? 'Analyzovat video & navrhnout hudbu' : 'Analyze Video & Plan Cues')}
            </button>
          </div>

          {/* Visual Timeline Strip */}
          <div className="rounded-xl bg-[#090A0D] border border-white/[0.08] p-3 space-y-2">
            <div className="text-[10.5px] font-mono text-[#687283] flex justify-between">
              <span>0.0s</span>
              <span>{cs ? 'Střihy / Řeč / Hudební klipy' : 'Cuts / Speech / Music Clips'}</span>
              <span>{effectiveDur.toFixed(1)}s</span>
            </div>
            {/* Speech lane */}
            <div className="relative h-5 rounded bg-white/[0.03] overflow-hidden">
              {analysis?.speech_segments.map((s, i) => (
                <div
                  key={i}
                  title={`${s.kind}: ${s.start_sec}s–${s.end_sec}s (${Math.round(s.confidence * 100)}%)`}
                  className={`absolute top-0 bottom-0 ${
                    s.kind === 'speech' ? 'bg-sky-500/40' : 'bg-white/15'
                  }`}
                  style={{
                    left: `${(s.start_sec / effectiveDur) * 100}%`,
                    width: `${Math.max(1, ((s.end_sec - s.start_sec) / effectiveDur) * 100)}%`,
                  }}
                />
              ))}
              {markers.map((m) => (
                <div
                  key={m.id}
                  title={`${m.label} @ ${m.time_sec}s`}
                  className="absolute top-0 bottom-0 w-0.5 bg-amber-400"
                  style={{ left: `${Math.min(100, (m.time_sec / effectiveDur) * 100)}%` }}
                />
              ))}
            </div>
            {/* Clips lane */}
            <div className="relative h-7 rounded bg-white/[0.03] overflow-hidden">
              {clips.map((c) => (
                <div
                  key={c.id}
                  className="absolute top-0.5 bottom-0.5 rounded bg-[#FF5A36]/55 border border-[#FF8A3D] px-1.5 flex items-center text-[10px] text-white truncate"
                  style={{
                    left: `${Math.min(99, (c.video_start_sec / effectiveDur) * 100)}%`,
                    width: `${Math.max(3, (c.duration_sec / effectiveDur) * 100)}%`,
                  }}
                >
                  {c.label}
                </div>
              ))}
            </div>
          </div>

          {/* Music Cue Plan */}
          {cues.length > 0 && (
            <div className="space-y-2">
              <h3 className="font-semibold text-white">
                {cs ? 'Navrhovaný plán hudby (nejprve lokální skladby)' : 'Suggested Music Plan (local-first)'}
              </h3>
              <div className="space-y-1.5">
                {cues.map((cue) => {
                  const matched = cue.matched_local_take_id
                    ? sessionTakes.find((t) => t.id === cue.matched_local_take_id)
                    : undefined;
                  return (
                    <div key={cue.id} className="flex items-center justify-between gap-3 px-3 py-2 rounded-lg bg-[#111318] border border-white/[0.07] flex-wrap">
                      <div>
                        <div className="flex items-center gap-2">
                          <span className="font-mono text-[#FF8A3D]">
                            {cue.start_sec.toFixed(1)}s–{cue.end_sec.toFixed(1)}s
                          </span>
                          <span className="text-white font-medium uppercase text-[11px]">{cue.role}</span>
                          {cue.voiceover_safe_needed && (
                            <span className="text-[10px] px-1.5 py-0.5 rounded bg-sky-500/15 text-sky-300">VO-safe</span>
                          )}
                        </div>
                        <div className="text-[11px] text-[#9AA3B2]">{cue.reason}</div>
                      </div>
                      {matched && (
                        <button
                          type="button"
                          onClick={() => addClipFromTake(matched, cue.start_sec, cue.end_sec - cue.start_sec)}
                          className="flex items-center gap-1 px-2.5 py-1 rounded bg-emerald-500/20 hover:bg-emerald-500/30 text-[11px] text-emerald-300"
                        >
                          <Check className="w-3 h-3" /> {cs ? 'Vložit' : 'Place'}: {matched.title_cs}
                        </button>
                      )}
                    </div>
                  );
                })}
              </div>
            </div>
          )}

          {/* Multi-clip list with separate video_start_sec vs music_offset_sec */}
          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <h3 className="font-semibold text-white">
                {cs ? `Hudební klipy na ose (${clips.length})` : `Music Clips (${clips.length})`}
              </h3>
              {sessionTakes.length > 0 && (
                <select
                  defaultValue=""
                  onChange={(e) => {
                    const t = sessionTakes.find((x) => x.id === e.target.value);
                    if (t) addClipFromTake(t, 0);
                    e.target.value = '';
                  }}
                  className="bg-[#111318] border border-white/[0.08] rounded px-2 py-1 text-[11.5px] text-white"
                >
                  <option value="">{cs ? '+ Přidat skladbu na osu…' : '+ Add take to timeline…'}</option>
                  {sessionTakes.filter((t) => Boolean(t.file_path)).map((t) => (
                    <option key={t.id} value={t.id}>{cs ? t.title_cs : t.title_en} ({t.duration_sec}s)</option>
                  ))}
                </select>
              )}
            </div>
            {clips.map((c) => (
              <div key={c.id} className="rounded-lg bg-[#111318] border border-white/[0.07] p-3 grid grid-cols-2 md:grid-cols-6 gap-2 items-end">
                <div className="col-span-2">
                  <div className="text-[11px] font-medium text-white truncate">{c.label}</div>
                </div>
                <label className="space-y-0.5">
                  <span className="text-[10px] text-[#9AA3B2]">{cs ? 'Start ve videu (s)' : 'Video start (s)'}</span>
                  <input
                    type="number"
                    step={0.1}
                    min={0}
                    value={c.video_start_sec}
                    onChange={(e) => setClips((prev) => prev.map((x) => (x.id === c.id ? { ...x, video_start_sec: Math.max(0, Number(e.target.value) || 0) } : x)))}
                    className="w-full bg-[#090A0D] border border-white/[0.08] rounded px-1.5 py-1 font-mono text-[11px] text-white"
                  />
                </label>
                <label className="space-y-0.5">
                  <span className="text-[10px] text-[#9AA3B2]">{cs ? 'Offset v hudbě (s)' : 'Music offset (s)'}</span>
                  <input
                    type="number"
                    step={0.1}
                    min={0}
                    value={c.music_offset_sec}
                    onChange={(e) => setClips((prev) => prev.map((x) => (x.id === c.id ? { ...x, music_offset_sec: Math.max(0, Number(e.target.value) || 0) } : x)))}
                    className="w-full bg-[#090A0D] border border-white/[0.08] rounded px-1.5 py-1 font-mono text-[11px] text-white"
                  />
                </label>
                <label className="space-y-0.5">
                  <span className="text-[10px] text-[#9AA3B2]">{cs ? 'Délka (s)' : 'Dur (s)'}</span>
                  <input
                    type="number"
                    step={0.5}
                    min={0.5}
                    value={c.duration_sec}
                    onChange={(e) => setClips((prev) => prev.map((x) => (x.id === c.id ? { ...x, duration_sec: Math.max(0.5, Number(e.target.value) || 1) } : x)))}
                    className="w-full bg-[#090A0D] border border-white/[0.08] rounded px-1.5 py-1 font-mono text-[11px] text-white"
                  />
                </label>
                <div className="flex justify-end">
                  <button
                    type="button"
                    onClick={() => setClips((prev) => prev.filter((x) => x.id !== c.id))}
                    className="p-1.5 rounded hover:bg-rose-500/20 text-[#9AA3B2] hover:text-rose-400"
                  >
                    <Trash2 className="w-3.5 h-3.5" />
                  </button>
                </div>
              </div>
            ))}
            {clips.length === 0 && (
              <div className="p-4 text-center rounded-lg bg-[#111318] border border-white/[0.06] text-[#687283] flex items-center justify-center gap-1.5">
                <Plus className="w-3.5 h-3.5" /> {cs ? 'Přidejte alespoň jeden klip na osu.' : 'Add at least one clip to the timeline.'}
              </div>
            )}
          </div>
        </div>

        <footer className="px-5 py-3 border-t border-white/[0.07] flex items-center justify-between gap-3 flex-wrap text-[12px]">
          <div className="flex items-center gap-2">
            <select value={videoMode} onChange={(e) => setVideoMode(e.target.value as 'copy' | 'hw_h264' | 'audio_only_wav')} className="bg-[#111318] border border-white/[0.08] rounded px-2 py-1 text-white">
              <option value="copy">{cs ? 'Video Copy (rychlý)' : 'Video Copy (fast)'}</option>
              <option value="hw_h264">H.264 HW</option>
              <option value="audio_only_wav">{cs ? 'Jen audio mix (WAV)' : 'Audio mix only (WAV)'}</option>
            </select>
            <select value={loudnessPreset} onChange={(e) => setLoudnessPreset(e.target.value)} className="bg-[#111318] border border-white/[0.08] rounded px-2 py-1 text-white font-mono">
              <option value="social">-16 LUFS</option>
              <option value="youtube">-14 LUFS</option>
            </select>
          </div>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={async () => {
                setError(null);
                try {
                  await desktopApi.saveVideoTimeline(sessionId, JSON.stringify(buildState()));
                  setNotice(cs ? 'Časová osa uložena.' : 'Timeline saved.');
                } catch (e) {
                  setError(e instanceof Error ? e.message : String(e));
                }
              }}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-md bg-white/[0.07] hover:bg-white/[0.12] text-white"
            >
              <Save className="w-3.5 h-3.5" /> {cs ? 'Uložit osu' : 'Save Timeline'}
            </button>
            <button
              type="button"
              disabled={busy || !videoPath || clips.length === 0}
              onClick={async () => {
                setBusy(true);
                setError(null);
                try {
                  const res = await desktopApi.renderMulticlipVideoTimeline(buildState(), null, sessionId);
                  setNotice(cs ? `Export hotov (${res.encoder_used}): ${res.output_path}` : `Export done (${res.encoder_used}): ${res.output_path}`);
                  void desktopApi.revealInFinder(res.output_path);
                } catch (e) {
                  const msg = e instanceof Error ? e.message : String(e);
                  setError(msg);
                  if (msg.includes('FFMPEG_REQUIRED')) onOpenHelp?.();
                } finally {
                  setBusy(false);
                }
              }}
              className="px-3.5 py-1.5 rounded-md bg-[#FF5A36] hover:bg-[#FF6E4E] text-white font-semibold disabled:opacity-40"
            >
              {cs ? 'Exportovat video mix' : 'Export Video Mix'}
            </button>
          </div>
        </footer>
      </div>
    </div>
  );
};
