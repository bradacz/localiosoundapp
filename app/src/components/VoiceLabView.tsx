import React, { useEffect, useRef, useState } from 'react';
import {
  CheckCircle2,
  Cloud,
  Download,
  ExternalLink,
  Mic,
  Play,
  Plus,
  Send,
  ShieldCheck,
  Sparkles,
  Square,
  Trash2,
  Upload,
  Volume2,
  X,
} from 'lucide-react';
import { desktopApi, mediaUrlFromPath } from '../lib/ipc';
import { voiceApi } from '../lib/voiceApi';
import { WaveformCanvas, type WaveformStyle } from './WaveformCanvas';
import type {
  ColabExportResult,
  PreparedVoiceSample,
  VoiceEngineView,
  VoiceProfileRecord,
  VoiceSampleQaReport,
  VoiceSynthesizeClipResult,
  VoiceTrainingJobRecord,
} from '../types';
import type { Lang } from '../i18n/strings';

interface VoiceLabViewProps {
  lang: Lang;
  profiles: VoiceProfileRecord[];
  engines: VoiceEngineView[];
  activeEngineId: string | null;
  activeSessionId: string | null;
  waveformStyle?: WaveformStyle;
  inspectorOpen: boolean;
  onRefreshProfiles: () => Promise<void>;
  onRefreshMusicTakes?: () => Promise<void>;
  onPlayAudioUrl: (url: string, label: string) => void;
  onToast: (msg: string) => void;
}

const VOICE_COLORS = ['#14B8A6', '#38BDF8', '#A78BFA', '#F59E0B', '#EC4899', '#10B981'];

function parseQa(raw: string | null): VoiceSampleQaReport | null {
  if (!raw) return null;
  try {
    return JSON.parse(raw) as VoiceSampleQaReport;
  } catch {
    return null;
  }
}

export const VoiceLabView: React.FC<VoiceLabViewProps> = ({
  lang,
  profiles,
  engines,
  activeEngineId,
  activeSessionId,
  waveformStyle = 'ribbon',
  inspectorOpen,
  onRefreshProfiles,
  onRefreshMusicTakes,
  onPlayAudioUrl,
  onToast,
}) => {
  const cs = lang === 'cs';
  const [selectedId, setSelectedId] = useState<string | null>(profiles[0]?.id ?? null);
  const [testText, setTestText] = useState(
    'The fog lifted over the harbor just before dawn, revealing the silhouette of the old lighthouse.',
  );
  const [expressiveness, setExpressiveness] = useState(60);
  const [speedPct, setSpeedPct] = useState(100);
  const [synthesizing, setSynthesizing] = useState(false);
  const [lastClip, setLastClip] = useState<VoiceSynthesizeClipResult | null>(null);
  const [editName, setEditName] = useState('');
  const [editNotes, setEditNotes] = useState('');
  const [editRemoteId, setEditRemoteId] = useState('');
  const [editEngineId, setEditEngineId] = useState('');
  const [savingEdit, setSavingEdit] = useState(false);
  const [cloningCloud, setCloningCloud] = useState(false);
  const [trainingJobs, setTrainingJobs] = useState<VoiceTrainingJobRecord[]>([]);
  const [buildingDataset, setBuildingDataset] = useState(false);
  const [colabExporting, setColabExporting] = useState(false);
  const [colabImporting, setColabImporting] = useState(false);
  const [lastColabExport, setLastColabExport] = useState<ColabExportResult | null>(null);

  // 3-Step Add / Clone Voice Modal state
  const [wizardOpen, setWizardOpen] = useState(false);
  const [wizardStep, setWizardStep] = useState<1 | 2 | 3>(1);
  const [preparingSample, setPreparingSample] = useState(false);
  const [prepared, setPrepared] = useState<PreparedVoiceSample | null>(null);
  const [voiceName, setVoiceName] = useState('');
  const [voiceLang, setVoiceLang] = useState('en');
  const [voiceColor, setVoiceColor] = useState('#14B8A6');
  const [voiceNotes, setVoiceNotes] = useState('');
  const [consentChecked, setConsentChecked] = useState(false);
  const [savingProfile, setSavingProfile] = useState(false);

  // Live microphone recording state
  const [recording, setRecording] = useState(false);
  const [recSec, setRecSec] = useState(0);
  const [vuLevel, setVuLevel] = useState(0);
  const recorderRef = useRef<MediaRecorder | null>(null);
  const chunksRef = useRef<Blob[]>([]);
  const streamRef = useRef<MediaStream | null>(null);
  const recTimerRef = useRef<number | null>(null);
  const rafRef = useRef<number | null>(null);

  useEffect(() => {
    if (!selectedId && profiles.length > 0) {
      setSelectedId(profiles[0].id);
    } else if (selectedId && !profiles.some((p) => p.id === selectedId)) {
      setSelectedId(profiles[0]?.id ?? null);
    }
  }, [profiles, selectedId]);

  useEffect(() => {
    return () => {
      stopMicCleanup();
    };
  }, []);

  const stopMicCleanup = () => {
    if (recTimerRef.current) window.clearInterval(recTimerRef.current);
    if (rafRef.current) window.cancelAnimationFrame(rafRef.current);
    recTimerRef.current = null;
    rafRef.current = null;
    if (streamRef.current) {
      streamRef.current.getTracks().forEach((tr) => tr.stop());
      streamRef.current = null;
    }
    setRecording(false);
    setVuLevel(0);
  };

  const selectedProfile = profiles.find((p) => p.id === selectedId) ?? profiles[0] ?? null;
  const selectedQa = parseQa(selectedProfile?.qa_json ?? null);
  const ttsEngines = engines.filter((e) => e.domain === 'voice_tts');

  useEffect(() => {
    if (!selectedProfile) return;
    setEditName(selectedProfile.name);
    setEditNotes(selectedProfile.notes || '');
    setEditRemoteId(selectedProfile.remote_voice_id || '');
    setEditEngineId(selectedProfile.default_engine_id || '');
    void voiceApi.listTrainingJobs(selectedProfile.id).then(setTrainingJobs).catch(() => setTrainingJobs([]));
  }, [selectedProfile?.id]);

  const handleSyncToElevenlabs = async () => {
    if (!selectedProfile || cloningCloud) return;
    setCloningCloud(true);
    try {
      const updated = await voiceApi.cloneVoiceToElevenlabs(selectedProfile.id);
      await onRefreshProfiles();
      setEditRemoteId(updated.remote_voice_id || '');
      onToast(
        cs
          ? `Hlas nahrán do ElevenLabs (ID: ${updated.remote_voice_id}).`
          : `Voice synced to ElevenLabs (ID: ${updated.remote_voice_id}).`,
      );
    } catch (e) {
      onToast(e instanceof Error ? e.message : String(e));
    } finally {
      setCloningCloud(false);
    }
  };

  const handleBuildLoraDataset = async () => {
    if (!selectedProfile || buildingDataset) return;
    try {
      const picked = await desktopApi.pickLocalAudio();
      if (!picked) return;
      setBuildingDataset(true);
      const job = await voiceApi.buildTrainingDataset(selectedProfile.id, [picked]);
      setTrainingJobs((prev) => [job, ...prev]);
      onToast(
        cs
          ? `Hlasový dataset připraven (${job.clip_count} klipů · ${job.total_audio_sec}s).`
          : `Voice dataset ready (${job.clip_count} clips · ${job.total_audio_sec}s).`,
      );
      void desktopApi.revealInFinder(job.dataset_dir);
    } catch (e) {
      onToast(e instanceof Error ? e.message : String(e));
    } finally {
      setBuildingDataset(false);
    }
  };

  const handleSaveProfileEdit = async () => {
    if (!selectedProfile || !editName.trim()) return;
    setSavingEdit(true);
    try {
      await voiceApi.saveProfile({
        id: selectedProfile.id,
        name: editName.trim(),
        language: selectedProfile.language,
        kind: selectedProfile.kind,
        color: selectedProfile.color,
        prepared_ref_wav_path: selectedProfile.prepared_ref_wav_path,
        sample_duration_sec: selectedProfile.sample_duration_sec,
        default_engine_id: editEngineId || null,
        remote_voice_id: editRemoteId.trim() || null,
        consent_confirmed: selectedProfile.consent_confirmed,
        consent_note: selectedProfile.consent_note,
        qa_json: selectedProfile.qa_json,
        peaks_hex: selectedProfile.peaks_hex,
        notes: editNotes.trim(),
      });
      await onRefreshProfiles();
      onToast(cs ? 'Změny hlasového profilu uloženy.' : 'Voice profile updated.');
    } catch (e) {
      onToast(e instanceof Error ? e.message : String(e));
    } finally {
      setSavingEdit(false);
    }
  };

  const openWizard = () => {
    stopMicCleanup();
    setWizardStep(1);
    setPrepared(null);
    setVoiceName('');
    setVoiceLang('en');
    setVoiceColor(VOICE_COLORS[profiles.length % VOICE_COLORS.length]);
    setVoiceNotes('');
    setConsentChecked(false);
    setWizardOpen(true);
  };

  const handlePickSampleFile = async () => {
    try {
      const picked = await desktopApi.pickLocalAudio();
      if (!picked) return;
      setPreparingSample(true);
      const res = await voiceApi.prepareSample(picked);
      setPrepared(res);
      if (!voiceName.trim()) {
        const base = picked.split(/[\\/]/).pop()?.replace(/\.[^.]+$/, '') || 'Custom Voice';
        setVoiceName(`${base} (EN)`);
      }
      setWizardStep(2);
    } catch (e) {
      onToast(e instanceof Error ? e.message : String(e));
    } finally {
      setPreparingSample(false);
    }
  };

  const handleToggleRecord = async () => {
    if (recording && recorderRef.current) {
      recorderRef.current.stop();
      return;
    }
    if (!navigator.mediaDevices?.getUserMedia) {
      onToast(cs ? 'Mikrofon není v tomto prostředí dostupný — importujte WAV/MP3.' : 'Microphone unavailable — import a WAV/MP3 file instead.');
      return;
    }
    try {
      const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      streamRef.current = stream;
      chunksRef.current = [];
      const mr = new MediaRecorder(stream);
      recorderRef.current = mr;

      // Live VU meter via Web Audio AnalyserNode
      const AudioCtx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
      const ctx = new AudioCtx();
      const src = ctx.createMediaStreamSource(stream);
      const analyser = ctx.createAnalyser();
      analyser.fftSize = 256;
      src.connect(analyser);
      const data = new Uint8Array(analyser.frequencyBinCount);
      const tickVu = () => {
        analyser.getByteTimeDomainData(data);
        let sum = 0;
        for (let i = 0; i < data.length; i++) {
          const v = (data[i] - 128) / 128;
          sum += v * v;
        }
        setVuLevel(Math.min(100, Math.round(Math.sqrt(sum / data.length) * 280)));
        rafRef.current = window.requestAnimationFrame(tickVu);
      };
      tickVu();

      mr.ondataavailable = (ev) => {
        if (ev.data.size > 0) chunksRef.current.push(ev.data);
      };
      mr.onstop = async () => {
        const blob = new Blob(chunksRef.current, { type: mr.mimeType || 'audio/webm' });
        stopMicCleanup();
        void ctx.close();
        setPreparingSample(true);
        try {
          const buf = await blob.arrayBuffer();
          const bytes = new Uint8Array(buf);
          let binary = '';
          for (let i = 0; i < bytes.length; i++) binary += String.fromCharCode(bytes[i]);
          const b64 = btoa(binary);
          const ext = (mr.mimeType || '').includes('mp4') ? 'm4a' : 'webm';
          const res = await voiceApi.saveRecordedSample(b64, ext);
          setPrepared(res);
          if (!voiceName.trim()) setVoiceName('My Cloned Voice (EN)');
          setWizardStep(2);
        } catch (e) {
          onToast(e instanceof Error ? e.message : String(e));
        } finally {
          setPreparingSample(false);
        }
      };

      setRecSec(0);
      setRecording(true);
      mr.start(250);
      const started = Date.now();
      recTimerRef.current = window.setInterval(() => {
        const elapsed = (Date.now() - started) / 1000;
        setRecSec(elapsed);
        if (elapsed >= 20) {
          mr.stop();
        }
      }, 120);
    } catch (e) {
      stopMicCleanup();
      onToast(e instanceof Error ? e.message : String(e));
    }
  };

  const handleSaveProfile = async () => {
    if (!voiceName.trim()) {
      onToast(cs ? 'Zadejte název hlasu.' : 'Enter a voice profile name.');
      return;
    }
    if (!consentChecked) {
      onToast(cs ? 'Potvrďte souhlas vlastníka hlasu.' : 'Please confirm voice owner consent first.');
      return;
    }
    setSavingProfile(true);
    try {
      const saved = await voiceApi.saveProfile({
        name: voiceName.trim(),
        language: voiceLang,
        kind: 'zero_shot_clone',
        color: voiceColor,
        prepared_ref_wav_path: prepared?.wav_path ?? null,
        sample_duration_sec: prepared?.qa.duration_sec ?? 0,
        default_engine_id: activeEngineId ?? ttsEngines[0]?.id ?? null,
        consent_confirmed: true,
        consent_note: 'Confirmed in LocalioSound Voice Lab',
        qa_json: prepared ? JSON.stringify(prepared.qa) : null,
        peaks_hex: prepared?.peaks_hex ?? null,
        notes: voiceNotes.trim(),
      });
      await onRefreshProfiles();
      setSelectedId(saved.id);
      setWizardOpen(false);
      onToast(cs ? `Hlas „${saved.name}“ uložen lokálně.` : `Saved "${saved.name}" to local Voice Lab.`);
    } catch (e) {
      onToast(e instanceof Error ? e.message : String(e));
    } finally {
      setSavingProfile(false);
    }
  };

  useEffect(() => { setLastClip(null); }, [selectedId, selectedProfile?.checkpoint_path]);

  const handleSpeakTest = async () => {
    if (!selectedProfile || !testText.trim() || synthesizing) return;
    setSynthesizing(true);
    try {
      const res = await voiceApi.synthesizeClip({
        voice_profile_id: selectedProfile.id,
        text: testText.trim(),
        engine_id: activeEngineId ?? selectedProfile.default_engine_id,
        language: selectedProfile.language,
        speed: speedPct / 100,
        expressiveness: expressiveness / 100,
        emotion_hint: expressiveness > 65 ? 'warm' : 'calm',
      });
      setLastClip(res);
      const url = mediaUrlFromPath(res.audio_path);
      if (url) {
        onPlayAudioUrl(url, `${selectedProfile.name} · Test`);
      }
      onToast(
        cs
          ? `Syntetizováno (${res.duration_sec}s · ${res.engine_name}) · EU AI Act Art.50`
          : `Synthesized (${res.duration_sec}s · ${res.engine_name}) · EU AI Act Art.50`,
      );
    } catch (e) {
      onToast(e instanceof Error ? e.message : String(e));
    } finally {
      setSynthesizing(false);
    }
  };

  const handleSendToSession = async () => {
    if (!lastClip?.audio_path || !activeSessionId || !selectedProfile) return;
    try {
      await voiceApi.sendClipToSession({
        session_id: activeSessionId,
        audio_path: lastClip.audio_path,
        title: `${selectedProfile.name} · Voiceover`,
        prompt_text: testText.trim(),
        language: selectedProfile.language,
      });
      if (onRefreshMusicTakes) await onRefreshMusicTakes();
      onToast(
        cs
          ? 'Hlasová stopa vložena do aktivního hudebního projektu (soukromá, připravená do Mixeru).'
          : 'Voice clip added to active Music Session (private, ready for Multitrack Mixer).',
      );
    } catch (e) {
      onToast(e instanceof Error ? e.message : String(e));
    }
  };

  return (
    <div className="flex-1 flex min-h-0 overflow-hidden bg-[#090A0D]">
      {/* Center Voice Cards Stage */}
      <div className="flex-1 overflow-y-auto p-5 space-y-4 min-w-0">
        <div className="flex items-center justify-between gap-3 flex-wrap">
          <div>
            <h2 className="text-[16px] font-semibold text-white font-display">
              {cs ? 'Voice Lab · Hlasové profily' : 'Voice Lab · Voice Profiles'}
            </h2>
            <p className="text-[12px] text-[#9AA3B2] mt-0.5">
              {cs
                ? 'Všechny klonované hlasy zůstávají 100 % lokální a soukromé. Klikněte na kartu pro okamžitý test vpravo.'
                : 'All cloned voices remain 100% private and local. Select any card to test it live in the Inspector.'}
            </p>
          </div>
          <button
            type="button"
            onClick={openWizard}
            className="flex items-center gap-1.5 px-3.5 py-2 rounded-lg bg-teal-500 hover:bg-teal-400 text-[12.5px] font-semibold text-white transition"
          >
            <Plus className="w-4 h-4" />
            <span>{cs ? 'Přidat / Klonovat hlas' : 'Add / Clone Voice'}</span>
          </button>
        </div>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-3.5">
          {profiles.map((vp) => {
            const active = vp.id === selectedProfile?.id;
            const qa = parseQa(vp.qa_json);
            const initials = vp.name
              .split(/\s+/)
              .slice(0, 2)
              .map((w) => w[0]?.toUpperCase() || '')
              .join('');
            return (
              <div
                key={vp.id}
                onClick={() => setSelectedId(vp.id)}
                className={`rounded-xl p-4 bg-[#111318] border transition cursor-pointer space-y-3 ${
                  active
                    ? 'border-teal-400/70 shadow-[0_0_24px_-12px_rgba(20,184,166,0.45)]'
                    : 'border-white/[0.07] hover:border-white/[0.16]'
                }`}
              >
                <div className="flex items-start justify-between gap-2">
                  <div className="flex items-center gap-2.5 min-w-0">
                    <div
                      className="w-9 h-9 rounded-lg flex items-center justify-center text-[12px] font-bold text-white shrink-0"
                      style={{ backgroundColor: vp.color || '#14B8A6' }}
                    >
                      {initials || 'VO'}
                    </div>
                    <div className="min-w-0">
                      <div className="text-[13.5px] font-semibold text-white truncate">{vp.name}</div>
                      <div className="text-[11.5px] text-[#9AA3B2] flex items-center gap-1.5 flex-wrap">
                        <span>{vp.kind === 'preset' ? 'Preset' : cs ? 'Klon' : 'Cloned'}</span>
                        <span>·</span>
                        <span className="uppercase font-mono">{vp.language}</span>
                        <span>·</span>
                        <span
                          className={
                            qa?.noise_level === 'high'
                              ? 'text-rose-400'
                              : qa?.noise_level === 'medium'
                                ? 'text-amber-300'
                                : 'text-emerald-400'
                          }
                        >
                          {vp.kind === 'preset'
                            ? cs
                              ? 'Vestavěný'
                              : 'Built-in'
                            : qa
                              ? `${qa.duration_sec}s · ${qa.noise_level}`
                              : `${vp.sample_duration_sec.toFixed(1)}s`}
                        </span>
                      </div>
                    </div>
                  </div>

                  <div className="flex items-center gap-1 shrink-0" onClick={(e) => e.stopPropagation()}>
                    {vp.prepared_ref_wav_path && (
                      <button
                        type="button"
                        onClick={() => {
                          const url = mediaUrlFromPath(vp.prepared_ref_wav_path);
                          if (url) onPlayAudioUrl(url, `${vp.name} · Reference`);
                        }}
                        className="w-7 h-7 rounded-full bg-teal-500 hover:bg-teal-400 text-white flex items-center justify-center transition"
                        title={cs ? 'Přehrát referenční vzorek' : 'Play reference sample'}
                      >
                        <Play className="w-3.5 h-3.5 ml-0.5 fill-white" />
                      </button>
                    )}
                    {vp.kind !== 'preset' && (
                      <button
                        type="button"
                        onClick={async () => {
                          await voiceApi.deleteProfile(vp.id);
                          await onRefreshProfiles();
                          onToast(cs ? 'Hlasový profil odstraněn.' : 'Voice profile removed.');
                        }}
                        className="p-1.5 rounded-md bg-rose-500/10 hover:bg-rose-500/20 text-rose-300"
                        title={cs ? 'Odstranit hlas' : 'Delete voice'}
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    )}
                  </div>
                </div>

                <div className="bg-[#090A0D] border border-white/[0.05] rounded-lg px-2 py-1">
                  <WaveformCanvas
                    peaksHex={vp.peaks_hex}
                    height={36}
                    variant="voice"
                    styleMode={waveformStyle}
                  />
                </div>

                <div className="flex items-center justify-between text-[11px] text-[#687283]">
                  <span className="truncate">{vp.notes || (cs ? 'Soukromý profil · AI Act Art.50' : 'Private profile · AI Act Art.50')}</span>
                  {vp.consent_confirmed && (
                    <span className="text-emerald-400 flex items-center gap-1 shrink-0 ml-2">
                      <ShieldCheck className="w-3 h-3" /> {cs ? 'Souhlas' : 'Consent'}
                    </span>
                  )}
                </div>
              </div>
            );
          })}

          {/* Clean Add / Clone Drop Card */}
          <button
            type="button"
            onClick={openWizard}
            className="rounded-xl p-5 border border-dashed border-white/[0.15] hover:border-teal-400/70 bg-transparent hover:bg-[#111318] transition flex flex-col items-center justify-center text-center gap-2 min-h-[168px]"
          >
            <div className="w-10 h-10 rounded-full bg-teal-500/15 text-teal-400 flex items-center justify-center">
              <Mic className="w-5 h-5" />
            </div>
            <div className="text-[13px] font-semibold text-white">
              {cs ? 'Klonovat nový hlas (10–20 s)' : 'Clone a New Voice (10–20s)'}
            </div>
            <div className="text-[12px] text-[#9AA3B2]">
              {cs ? 'Importujte čistý WAV/MP3 nebo nahrajte mikrofonem' : 'Import a clean WAV/MP3 or record via microphone'}
            </div>
          </button>
        </div>
      </div>

      {/* Contextual Right Inspector: Quick Test Playground */}
      {inspectorOpen && selectedProfile && (
        <aside className="w-[330px] shrink-0 bg-[#0D0F14] border-l border-white/[0.07] p-4 overflow-y-auto space-y-4">
          <div className="flex items-start justify-between gap-2">
            <div>
              <div className="text-[11px] font-semibold uppercase tracking-wider text-[#687283]">
                {cs ? 'Vybraný hlas' : 'Selected Voice'}
              </div>
              <div className="text-[14.5px] font-semibold text-white mt-0.5">{selectedProfile.name}</div>
            </div>
            <span className="text-[11px] px-2 py-0.5 rounded-full bg-emerald-500/15 text-emerald-300 font-medium">
              {cs ? 'Pouze soukromé' : 'Private only'}
            </span>
          </div>

          <div className="rounded-xl p-3.5 bg-[#111318] border border-white/[0.08] space-y-3">
            <div className="text-[11px] font-semibold uppercase tracking-wider text-[#687283] flex items-center gap-1.5">
              <Volume2 className="w-3.5 h-3.5 text-teal-400" />
              {cs ? 'Rychlý test hlasu' : 'Quick Test Playground'}
            </div>

            <textarea
              value={testText}
              onChange={(e) => setTestText(e.target.value)}
              rows={4}
              placeholder={cs ? 'Napište větu pro otestování tohoto hlasu…' : 'Type a sentence to test this voice…'}
              className="w-full rounded-lg bg-[#090A0D] border border-white/[0.08] p-2.5 text-[12.5px] text-white placeholder-[#687283] focus:outline-none focus:border-teal-400/70 resize-none leading-relaxed"
            />

            <div className="space-y-2.5 text-[12px]">
              <label className="block">
                <div className="flex justify-between text-[#9AA3B2] mb-1">
                  <span>{cs ? 'Expresivita' : 'Expressiveness'}</span>
                  <span className="font-mono text-white">{expressiveness}%</span>
                </div>
                <input
                  type="range"
                  min={0}
                  max={100}
                  value={expressiveness}
                  onChange={(e) => setExpressiveness(Number(e.target.value))}
                  className="w-full accent-teal-500"
                />
              </label>

              <label className="block">
                <div className="flex justify-between text-[#9AA3B2] mb-1">
                  <span>{cs ? 'Rychlost řeči' : 'Speaking Speed'}</span>
                  <span className="font-mono text-white">{(speedPct / 100).toFixed(2)}×</span>
                </div>
                <input
                  type="range"
                  min={80}
                  max={125}
                  value={speedPct}
                  onChange={(e) => setSpeedPct(Number(e.target.value))}
                  className="w-full accent-teal-500"
                />
              </label>
            </div>

            <button
              type="button"
              disabled={synthesizing || !testText.trim()}
              onClick={handleSpeakTest}
              className="w-full py-2 rounded-lg bg-teal-500 hover:bg-teal-400 disabled:opacity-45 text-[12.5px] font-semibold text-white flex items-center justify-center gap-1.5 transition"
            >
              <Sparkles className="w-3.5 h-3.5" />
              <span>
                {synthesizing
                  ? cs
                    ? 'Generuji řeč…'
                    : 'Synthesizing…'
                  : cs
                    ? 'Přečíst zkušební větu'
                    : 'Speak Test Line'}
              </span>
            </button>

            {lastClip && (
              <div className="pt-2 border-t border-white/[0.07] space-y-2">
                <div className="flex items-center justify-between text-[11px] font-mono text-[#9AA3B2]">
                  <span>
                    {lastClip.duration_sec}s · {lastClip.engine_name}
                    {lastClip.adapter_applied
                      ? (cs ? ' · Adaptér použit' : ' · Adapter applied')
                      : (cs ? ' · Bez adaptéru' : ' · No adapter')}
                  </span>
                  {lastClip.audio_path && (
                    <button
                      type="button"
                      onClick={() => {
                        const url = mediaUrlFromPath(lastClip.audio_path);
                        if (url) onPlayAudioUrl(url, `${selectedProfile.name} · Test`);
                      }}
                      className="text-teal-300 hover:text-white"
                    >
                      {cs ? '▶ Přehrát znovu' : '▶ Replay'}
                    </button>
                  )}
                </div>
                <WaveformCanvas peaksHex={lastClip.peaks_hex} height={32} variant="voice" styleMode={waveformStyle} />
                {activeSessionId && lastClip.audio_path && (
                  <button
                    type="button"
                    onClick={handleSendToSession}
                    className="w-full py-1.5 rounded-lg bg-white/[0.06] hover:bg-white/[0.11] border border-white/[0.1] text-[12px] text-white flex items-center justify-center gap-1.5 transition"
                  >
                    <Send className="w-3.5 h-3.5 text-[#FF8A3D]" />
                    <span>{cs ? 'Vložit do hudebního Mixeru' : 'Send to Music Session / Mixer'}</span>
                  </button>
                )}
              </div>
            )}
          </div>

          {/* Profile Settings & Cloud Voice ID Binding */}
          <div className="rounded-xl p-3.5 bg-[#111318] border border-white/[0.08] space-y-2.5 text-[12px]">
            <div className="text-[11px] font-semibold uppercase tracking-wider text-[#687283]">
              {cs ? 'Nastavení profilu & Engine ID' : 'Profile Settings & Engine Binding'}
            </div>
            <label className="block">
              <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Název' : 'Name'}</span>
              <input
                value={editName}
                onChange={(e) => setEditName(e.target.value)}
                className="mt-1 w-full rounded-md bg-[#090A0D] border border-white/[0.08] px-2.5 py-1.5 text-white"
              />
            </label>
            <label className="block">
              <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Výchozí engine' : 'Default Engine'}</span>
              <select
                value={editEngineId}
                onChange={(e) => setEditEngineId(e.target.value)}
                className="mt-1 w-full rounded-md bg-[#090A0D] border border-white/[0.08] px-2.5 py-1.5 text-white"
              >
                <option value="">{cs ? 'Aktivní engine z TopBar' : 'Follow active TopBar engine'}</option>
                {ttsEngines.map((e) => (
                  <option key={e.id} value={e.id}>
                    {e.name}
                  </option>
                ))}
              </select>
            </label>
            <label className="block">
              <span className="text-[11px] text-[#9AA3B2]">
                {cs ? 'Remote / Preset Voice ID (ElevenLabs / Kokoro)' : 'Remote / Preset Voice ID (ElevenLabs / Kokoro)'}
              </span>
              <input
                value={editRemoteId}
                onChange={(e) => setEditRemoteId(e.target.value)}
                placeholder="af_bella / 21m00Tcm4TlvDq8ikWAM"
                className="mt-1 w-full rounded-md bg-[#090A0D] border border-white/[0.08] px-2.5 py-1.5 font-mono text-white"
              />
            </label>
            <label className="block">
              <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Poznámka' : 'Notes'}</span>
              <input
                value={editNotes}
                onChange={(e) => setEditNotes(e.target.value)}
                className="mt-1 w-full rounded-md bg-[#090A0D] border border-white/[0.08] px-2.5 py-1.5 text-white"
              />
            </label>
            <button
              type="button"
              disabled={savingEdit || !editName.trim()}
              onClick={handleSaveProfileEdit}
              className="w-full py-1.5 rounded-lg bg-white/[0.07] hover:bg-white/[0.13] disabled:opacity-40 text-white font-medium"
            >
              {savingEdit ? (cs ? 'Ukládám…' : 'Saving…') : cs ? 'Uložit nastavení' : 'Save Profile Changes'}
            </button>

            {selectedProfile.prepared_ref_wav_path && selectedProfile.consent_confirmed && (
              <button
                type="button"
                disabled={cloningCloud}
                onClick={handleSyncToElevenlabs}
                className="w-full py-1.5 rounded-lg bg-teal-500/15 hover:bg-teal-500/25 border border-teal-400/35 disabled:opacity-40 text-teal-300 font-medium"
              >
                {cloningCloud
                  ? cs
                    ? 'Nahrávám klon do ElevenLabs…'
                    : 'Syncing clone to ElevenLabs…'
                  : cs
                    ? '↑ 1-klik klon do ElevenLabs (BYOK)'
                    : '↑ 1-Click Sync Clone to ElevenLabs'}
              </button>
            )}
          </div>

          {/* Speaker Adapter Dataset Builder + Google Colab GPU */}
          {selectedProfile.kind !== 'preset' && (
            <div className="rounded-xl p-3.5 bg-[#111318] border border-white/[0.08] space-y-2 text-[12px]">
              <div className="flex items-center justify-between gap-2">
                <div className="text-[11px] font-semibold uppercase tracking-wider text-[#687283]">
                  {cs ? 'Hlasový adaptér a Google Colab' : 'Speaker adapter and Google Colab'}
                </div>
                {selectedProfile.checkpoint_path && (
                  <span className="text-[10px] font-mono px-1.5 py-0.5 rounded bg-emerald-500/15 text-emerald-300">
                    {cs ? 'Adaptér uložen' : 'Adapter stored'}
                  </span>
                )}
              </div>
              <p className="text-[11.5px] text-[#9AA3B2] leading-relaxed">
                {cs
                  ? 'Notebook zprůměruje hlasové charakteristiky z více klipů. Nový adaptér z balíčku ZIP používá místní Chatterbox s referenčním WAV. Starší soubory PT se jen ukládají.'
                  : 'The notebook averages speaker embeddings across clips. Local Chatterbox uses the new ZIP adapter with a reference WAV. Legacy PT files are stored only.'}
              </p>
              <button
                type="button"
                disabled={buildingDataset}
                onClick={handleBuildLoraDataset}
                className="w-full py-1.5 rounded-lg bg-white/[0.06] hover:bg-white/[0.12] disabled:opacity-40 text-white font-medium"
              >
                {buildingDataset
                  ? cs
                    ? 'Připravuji dataset…'
                    : 'Building dataset…'
                  : cs
                    ? '+ Vytvořit hlasový dataset z nahrávky'
                    : '+ Build Voice Dataset from Audio'}
              </button>

              <div className="grid grid-cols-1 gap-1.5 pt-1">
                <button
                  type="button"
                  disabled={colabExporting}
                  onClick={async () => {
                    if (!selectedProfile) return;
                    setColabExporting(true);
                    try {
                      const res = await desktopApi.exportVoiceLoraColab(selectedProfile.id);
                      setLastColabExport(res);
                      void desktopApi.revealInFinder(res.export_dir);
                      onToast(
                        cs
                          ? `Colab notebook vytvořen (${res.item_count} klipů, ~${res.estimated_gpu_minutes} min na L4 GPU).`
                          : `Colab notebook exported (${res.item_count} clips, ~${res.estimated_gpu_minutes} min on L4 GPU).`,
                      );
                    } catch (e) {
                      onToast(e instanceof Error ? e.message : String(e));
                    } finally {
                      setColabExporting(false);
                    }
                  }}
                  className="w-full py-1.5 px-2.5 rounded-lg bg-teal-500/15 hover:bg-teal-500/25 border border-teal-400/35 disabled:opacity-40 text-teal-300 font-medium flex items-center justify-center gap-1.5"
                >
                  <Cloud className="w-3.5 h-3.5" />
                  <span>
                    {colabExporting
                      ? cs
                        ? 'Balím Colab notebook…'
                        : 'Packaging Colab notebook…'
                      : cs
                        ? 'Export Google Colab Notebook (AI Pro GPU)'
                        : 'Export Google Colab Notebook (AI Pro GPU)'}
                  </span>
                </button>
                <button
                  type="button"
                  disabled={colabImporting}
                  onClick={async () => {
                    if (!selectedProfile) return;
                    try {
                      const picked = await desktopApi.pickColabFile('checkpoint');
                      if (!picked) return;
                      setColabImporting(true);
                      await desktopApi.importVoiceColabCheckpoint(selectedProfile.id, picked);
                      await onRefreshProfiles();
                      const jobs = await voiceApi.listTrainingJobs(selectedProfile.id);
                      setTrainingJobs(jobs);
                      onToast(
                        cs
                          ? 'Adaptér z Colabu byl uložen k profilu. Použití ověříte u testovací nahrávky.'
                          : 'Colab adapter saved. Check the test clip to verify use.',
                      );
                    } catch (e) {
                      onToast(e instanceof Error ? e.message : String(e));
                    } finally {
                      setColabImporting(false);
                    }
                  }}
                  className="w-full py-1.5 px-2.5 rounded-lg bg-white/[0.05] hover:bg-white/[0.11] disabled:opacity-40 text-[#D1D6E0] font-medium flex items-center justify-center gap-1.5"
                >
                  <Download className="w-3.5 h-3.5" />
                  <span>
                    {colabImporting
                      ? cs
                        ? 'Importuji checkpoint…'
                        : 'Importing checkpoint…'
                      : cs
                        ? 'Importovat Colab Checkpoint (.zip / .pt)'
                        : 'Import Colab Checkpoint (.zip / .pt)'}
                  </span>
                </button>
              </div>

              {lastColabExport && (
                <div className="rounded-lg bg-[#090A0D] border border-teal-500/25 p-2.5 space-y-1.5 text-[11px]">
                  <div className="text-teal-300 font-medium">
                    {cs ? 'Colab balíček připraven' : 'Colab bundle ready'} ({lastColabExport.item_count} clips)
                  </div>
                  <div className="flex items-center gap-1.5">
                    <button
                      type="button"
                      onClick={() => void desktopApi.openExternalUrl(lastColabExport.colab_url)}
                      className="flex-1 py-1 px-2 rounded bg-teal-500 hover:bg-teal-400 text-white font-semibold flex items-center justify-center gap-1"
                    >
                      <ExternalLink className="w-3 h-3" />
                      <span>{cs ? 'Otevřít Google Colab' : 'Open Google Colab'}</span>
                    </button>
                    <button
                      type="button"
                      onClick={() => void desktopApi.revealInFinder(lastColabExport.export_dir)}
                      className="py-1 px-2 rounded bg-white/[0.08] hover:bg-white/[0.14] text-[#D1D6E0]"
                    >
                      Finder
                    </button>
                  </div>
                </div>
              )}

              {trainingJobs.length > 0 && (
                <div className="space-y-1 pt-1 border-t border-white/[0.06]">
                  {trainingJobs.slice(0, 3).map((j) => (
                    <button
                      key={j.id}
                      type="button"
                      onClick={() => void desktopApi.revealInFinder(j.output_checkpoint_path || j.dataset_dir)}
                      className="w-full flex items-center justify-between px-2 py-1 rounded bg-[#090A0D] hover:bg-white/[0.05] text-[11px] font-mono text-[#D1D6E0]"
                    >
                      <span>{j.clip_count} clips · {j.total_audio_sec}s</span>
                      <span className="text-emerald-300">{j.status}</span>
                    </button>
                  ))}
                </div>
              )}
            </div>
          )}

          {/* Sample QA Details */}
          <div className="rounded-xl p-3.5 bg-[#111318] border border-white/[0.08] space-y-2 text-[12px]">
            <div className="text-[11px] font-semibold uppercase tracking-wider text-[#687283]">
              {cs ? 'Detail vzorku a soukromí' : 'Sample Quality & Privacy'}
            </div>
            <div className="flex justify-between">
              <span className="text-[#9AA3B2]">{cs ? 'Jazyk' : 'Language'}</span>
              <span className="font-mono text-white uppercase">{selectedProfile.language}</span>
            </div>
            {selectedQa && (
              <>
                <div className="flex justify-between">
                  <span className="text-[#9AA3B2]">SNR</span>
                  <span className="font-mono text-white">{selectedQa.estimated_snr_db} dB</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-[#9AA3B2]">{cs ? 'Špička (Peak)' : 'Peak'}</span>
                  <span className="font-mono text-white">{selectedQa.peak_dbfs} dBFS</span>
                </div>
              </>
            )}
            <div className="flex justify-between">
              <span className="text-[#9AA3B2]">{cs ? 'Knihovna' : 'Catalog upload'}</span>
              <span className="text-teal-300 font-medium">{cs ? 'Blokováno (lokální)' : 'Blocked (local only)'}</span>
            </div>
          </div>
        </aside>
      )}

      {/* 3-Step Add / Clone Voice Wizard Modal */}
      {wizardOpen && (
        <div
          className="fixed inset-0 bg-black/65 backdrop-blur-[2px] flex items-center justify-center p-4 z-50"
          onClick={() => {
            stopMicCleanup();
            setWizardOpen(false);
          }}
        >
          <div
            className="w-full max-w-lg rounded-2xl bg-[#111318] border border-white/[0.14] shadow-2xl p-5 space-y-4"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between">
              <div>
                <h3 className="text-[15px] font-semibold text-white">
                  {cs ? 'Přidat / Klonovat lidský hlas' : 'Add / Clone Human Voice'}
                </h3>
                <div className="text-[11.5px] text-[#9AA3B2] mt-0.5">
                  {cs ? `Krok ${wizardStep} ze 3 · Soukromý lokální profil` : `Step ${wizardStep} of 3 · Private local profile`}
                </div>
              </div>
              <button
                type="button"
                onClick={() => {
                  stopMicCleanup();
                  setWizardOpen(false);
                }}
                className="p-1 rounded-md text-[#9AA3B2] hover:text-white"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <div className="grid grid-cols-3 gap-1.5">
              {[1, 2, 3].map((s) => (
                <div
                  key={s}
                  className={`h-1.5 rounded-full transition ${s <= wizardStep ? 'bg-teal-400' : 'bg-white/[0.1]'}`}
                />
              ))}
            </div>

            {wizardStep === 1 && (
              <div className="space-y-3">
                <button
                  type="button"
                  disabled={preparingSample || recording}
                  onClick={handlePickSampleFile}
                  className="w-full rounded-xl border border-dashed border-teal-400/60 hover:border-teal-400 bg-[#090A0D] p-5 text-center space-y-1.5 transition disabled:opacity-50"
                >
                  <Upload className="w-5 h-5 text-teal-400 mx-auto" />
                  <div className="text-[13px] font-semibold text-white">
                    {preparingSample
                      ? cs
                        ? 'Čistím a analyzuji vzorek…'
                        : 'Cleaning & analyzing sample…'
                      : cs
                        ? 'Vybrat čistý vzorek hlasu (10–20 s)'
                        : 'Pick a clean 10–20s voice sample'}
                  </div>
                  <div className="text-[11.5px] text-[#9AA3B2]">WAV, MP3, FLAC, M4A</div>
                </button>

                <div className="text-center text-[11.5px] text-[#687283]">
                  {cs ? 'nebo nahrajte hlas přímo mikrofonem' : 'or record directly via microphone'}
                </div>

                <div className="rounded-xl p-3.5 bg-[#090A0D] border border-white/[0.08] space-y-2.5">
                  <div className="text-[11px] text-[#9AA3B2]">
                    {cs ? 'Přečtěte přirozeným hlasem (EN):' : 'Read aloud naturally:'}
                  </div>
                  <p className="text-[12px] italic text-[#D1D6E0] leading-relaxed">
                    "Every morning before sunrise, the coastal train crossed the steel bridge while the harbor slowly came to life."
                  </p>
                  {recording && (
                    <div className="space-y-1">
                      <div className="h-2 rounded-full bg-white/[0.08] overflow-hidden">
                        <div className="h-full bg-teal-400 transition-all" style={{ width: `${vuLevel}%` }} />
                      </div>
                      <div className="text-[11px] font-mono text-rose-300 text-right">
                        ● {recSec.toFixed(1)}s / 20.0s
                      </div>
                    </div>
                  )}
                  <button
                    type="button"
                    disabled={preparingSample}
                    onClick={handleToggleRecord}
                    className={`w-full py-2 rounded-lg text-[12.5px] font-semibold text-white flex items-center justify-center gap-1.5 transition ${
                      recording ? 'bg-rose-500 hover:bg-rose-400' : 'bg-teal-500 hover:bg-teal-400'
                    }`}
                  >
                    {recording ? <Square className="w-3.5 h-3.5 fill-white" /> : <Mic className="w-3.5 h-3.5" />}
                    <span>
                      {recording
                        ? cs
                          ? 'Zastavit nahrávání'
                          : 'Stop Recording'
                        : cs
                          ? 'Nahrát 15s vzorek mikrofonem'
                          : 'Record 15s Mic Sample'}
                    </span>
                  </button>
                </div>
              </div>
            )}

            {wizardStep === 2 && prepared && (
              <div className="space-y-3 text-[12px]">
                <div className="rounded-xl p-3.5 bg-[#090A0D] border border-emerald-500/35 space-y-2.5">
                  <div className="flex items-center gap-1.5 text-emerald-300 font-semibold">
                    <CheckCircle2 className="w-4 h-4" />
                    <span>{cs ? 'Vzorek automaticky vyčištěn (24 kHz mono WAV)' : 'Sample cleaned & prepared (24 kHz mono WAV)'}</span>
                  </div>
                  <div className="grid grid-cols-3 gap-2">
                    <div className="p-2 rounded-lg bg-[#111318] border border-white/[0.07]">
                      <div className="text-[11px] text-[#9AA3B2]">{cs ? 'Délka' : 'Length'}</div>
                      <div className="font-mono font-semibold text-white mt-0.5">{prepared.qa.duration_sec}s</div>
                    </div>
                    <div className="p-2 rounded-lg bg-[#111318] border border-white/[0.07]">
                      <div className="text-[11px] text-[#9AA3B2]">{cs ? 'Šum' : 'Noise'}</div>
                      <div className="font-mono font-semibold text-emerald-300 mt-0.5 capitalize">{prepared.qa.noise_level}</div>
                    </div>
                    <div className="p-2 rounded-lg bg-[#111318] border border-white/[0.07]">
                      <div className="text-[11px] text-[#9AA3B2]">SNR</div>
                      <div className="font-mono font-semibold text-white mt-0.5">{prepared.qa.estimated_snr_db} dB</div>
                    </div>
                  </div>
                  {prepared.qa.issues.length > 0 && (
                    <div className="text-[11.5px] text-amber-300 space-y-1 pt-1">
                      {prepared.qa.issues.map((iss) => (
                        <div key={iss}>⚠ {iss}</div>
                      ))}
                    </div>
                  )}
                  <WaveformCanvas peaksHex={prepared.peaks_hex} height={38} variant="voice" styleMode={waveformStyle} />
                </div>

                <div className="flex justify-between gap-2">
                  <button
                    type="button"
                    onClick={() => setWizardStep(1)}
                    className="px-3 py-2 rounded-lg bg-white/[0.06] text-[#9AA3B2] hover:text-white"
                  >
                    ← {cs ? 'Zpět' : 'Back'}
                  </button>
                  <button
                    type="button"
                    onClick={() => {
                      const url = mediaUrlFromPath(prepared.wav_path);
                      if (url) onPlayAudioUrl(url, 'Cleaned Reference Sample');
                    }}
                    className="px-3 py-2 rounded-lg bg-white/[0.06] hover:bg-white/[0.12] text-white"
                  >
                    ▶ {cs ? 'Poslechnout vyčištěný' : 'Play Cleaned'}
                  </button>
                  <button
                    type="button"
                    onClick={() => setWizardStep(3)}
                    className="px-4 py-2 rounded-lg bg-teal-500 hover:bg-teal-400 text-white font-semibold"
                  >
                    {cs ? 'Pokračovat →' : 'Continue →'}
                  </button>
                </div>
              </div>
            )}

            {wizardStep === 3 && (
              <div className="space-y-3 text-[12px]">
                <div className="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
                  <label className="sm:col-span-2 block">
                    <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Název hlasu' : 'Voice Name'}</span>
                    <input
                      value={voiceName}
                      onChange={(e) => setVoiceName(e.target.value)}
                      placeholder="Elena (Warm Narrator)"
                      className="mt-1 w-full rounded-lg bg-[#090A0D] border border-white/[0.1] px-3 py-2 text-white focus:outline-none focus:border-teal-400"
                    />
                  </label>
                  <label className="block">
                    <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Jazyk' : 'Language'}</span>
                    <select
                      value={voiceLang}
                      onChange={(e) => setVoiceLang(e.target.value)}
                      className="mt-1 w-full rounded-lg bg-[#090A0D] border border-white/[0.1] px-2.5 py-2 text-white"
                    >
                      <option value="en">English (EN)</option>
                      <option value="cs">Čeština (CS · Beta)</option>
                      <option value="de">Deutsch (DE)</option>
                      <option value="es">Español (ES)</option>
                    </select>
                  </label>
                </div>

                <div>
                  <span className="text-[11px] text-[#9AA3B2] block mb-1.5">{cs ? 'Barva štítku mluvčího' : 'Speaker color'}</span>
                  <div className="flex gap-2">
                    {VOICE_COLORS.map((c) => (
                      <button
                        key={c}
                        type="button"
                        onClick={() => setVoiceColor(c)}
                        className={`w-6 h-6 rounded-full transition ${voiceColor === c ? 'ring-2 ring-white scale-110' : 'opacity-70 hover:opacity-100'}`}
                        style={{ backgroundColor: c }}
                      />
                    ))}
                  </div>
                </div>

                <label className="block">
                  <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Poznámka (volitelné)' : 'Notes (optional)'}</span>
                  <input
                    value={voiceNotes}
                    onChange={(e) => setVoiceNotes(e.target.value)}
                    placeholder="Warm storytelling tone for sci-fi chapters"
                    className="mt-1 w-full rounded-lg bg-[#090A0D] border border-white/[0.1] px-3 py-1.5 text-white focus:outline-none focus:border-teal-400"
                  />
                </label>

                <label
                  className={`flex items-start gap-2.5 p-3 rounded-xl bg-[#090A0D] border cursor-pointer ${
                    consentChecked ? 'border-emerald-500/45' : 'border-amber-500/45'
                  }`}
                >
                  <input
                    type="checkbox"
                    checked={consentChecked}
                    onChange={(e) => setConsentChecked(e.target.checked)}
                    className="mt-0.5 accent-teal-500"
                  />
                  <span className="text-[11.5px] text-[#D1D6E0] leading-relaxed">
                    {cs
                      ? 'Potvrzuji, že mám výslovný souhlas vlastníka hlasu s jeho soukromým klonováním. Vygenerovaný zvuk zůstane lokální a ponese metadata EU AI Act čl. 50.'
                      : 'I confirm I have explicit permission from the voice owner to clone and use this voice privately. Outputs stay local and carry EU AI Act Art. 50 metadata.'}
                  </span>
                </label>

                <div className="flex justify-between gap-2 pt-1">
                  <button
                    type="button"
                    onClick={() => setWizardStep(2)}
                    className="px-3 py-2 rounded-lg bg-white/[0.06] text-[#9AA3B2] hover:text-white"
                  >
                    ← {cs ? 'Zpět' : 'Back'}
                  </button>
                  <button
                    type="button"
                    disabled={savingProfile || !consentChecked || !voiceName.trim()}
                    onClick={handleSaveProfile}
                    className="px-4 py-2 rounded-lg bg-teal-500 hover:bg-teal-400 disabled:opacity-45 text-white font-semibold"
                  >
                    {savingProfile
                      ? cs
                        ? 'Ukládám…'
                        : 'Saving…'
                      : cs
                        ? 'Uložit hlasový profil ✓'
                        : 'Save Voice Profile ✓'}
                  </button>
                </div>
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
};
