import React, { useEffect, useState } from 'react';
import {
  CheckCircle2,
  Coins,
  Cpu,
  Download,
  ExternalLink,
  KeyRound,
  Mic,
  Pencil,
  Plus,
  RefreshCw,
  Sparkles,
  Terminal,
  Trash2,
  Upload,
  X,
  XCircle,
} from 'lucide-react';
import { desktopApi } from '../lib/ipc';
import type { ConnectionTestResult, DetectedCliAgent, LlmView, ProviderCreditsInfo, ProviderKind, ProviderView, VoiceEngineView } from '../types';
import type { Lang } from '../i18n/strings';

interface ProvidersViewProps {
  lang: Lang;
  providers: ProviderView[];
  llms: LlmView[];
  onSaveProvider: (input: {
    id?: string;
    kind: ProviderKind;
    name: string;
    base_url?: string | null;
    model_id?: string | null;
    endpoint_id?: string | null;
    config_json?: string;
    api_key?: string;
    is_default?: boolean;
  }) => Promise<void>;
  onDeleteProvider: (id: string) => Promise<void>;
  onDeleteProviderSecret: (id: string) => Promise<void>;
  onTestProvider: (id: string) => Promise<ConnectionTestResult>;
  creditsByProvider?: Record<string, ProviderCreditsInfo>;
  loadingCreditsId?: string | null;
  onFetchCredits?: (id: string) => Promise<void>;
  onOpenExternalUrl?: (url: string) => void;
  onExportBlueprint: (id: string) => Promise<string>;
  onImportBlueprint: (json: string) => Promise<void>;
  onSaveLlm: (input: {
    id?: string;
    kind: string;
    name: string;
    base_url?: string | null;
    model_id?: string | null;
    api_key?: string;
    is_default?: boolean;
  }) => Promise<void>;
  onDeleteLlm: (id: string) => Promise<void>;
  onTestLlm: (id: string) => Promise<ConnectionTestResult>;
  voiceEngines?: VoiceEngineView[];
  onSaveVoiceEngine?: (input: {
    id?: string;
    kind: string;
    domain: string;
    name: string;
    base_url?: string | null;
    model_id?: string | null;
    is_default?: boolean;
    supports_cloning?: boolean;
    api_key?: string;
  }) => Promise<void>;
  onDeleteVoiceEngine?: (id: string) => Promise<void>;
  onTestVoiceEngine?: (id: string) => Promise<ConnectionTestResult>;
  initialDomainTab?: 'music' | 'llm' | 'voice_preview';
}

const PROVIDER_TEMPLATES: {
  kind: ProviderKind;
  label: { cs: string; en: string };
  group: { cs: string; en: string };
  defaultUrl: string;
  defaultModel: string;
}[] = [
  { kind: 'runpod_serverless', label: { cs: 'Vlastní RunPod Serverless', en: 'Custom RunPod Serverless' }, group: { cs: 'BYOK Cloud', en: 'BYOK Cloud' }, defaultUrl: 'https://api.runpod.ai', defaultModel: 'ace-step-1.5-xl-turbo' },
  { kind: 'fal_ai', label: { cs: 'fal.ai', en: 'fal.ai' }, group: { cs: 'BYOK Cloud', en: 'BYOK Cloud' }, defaultUrl: 'https://queue.fal.run', defaultModel: 'fal-ai/ace-step' },
  { kind: 'replicate', label: { cs: 'Replicate', en: 'Replicate' }, group: { cs: 'BYOK Cloud', en: 'BYOK Cloud' }, defaultUrl: 'https://api.replicate.com', defaultModel: 'lucataco/ace-step' },
  { kind: 'google_lyria', label: { cs: 'Google Lyria 4 / 3.5 (Gemini API)', en: 'Google Lyria 4 / 3.5 (Gemini API)' }, group: { cs: 'BYOK Cloud', en: 'BYOK Cloud' }, defaultUrl: 'https://generativelanguage.googleapis.com', defaultModel: 'lyria-4' },
  { kind: 'elevenlabs_music', label: { cs: 'ElevenLabs Music', en: 'ElevenLabs Music' }, group: { cs: 'BYOK Cloud', en: 'BYOK Cloud' }, defaultUrl: 'https://api.elevenlabs.io/v1/music', defaultModel: 'eleven-music-v1' },
  { kind: 'suno_gateway', label: { cs: 'Suno / Udio Gateway', en: 'Suno / Udio Gateway' }, group: { cs: 'BYOK Cloud', en: 'BYOK Cloud' }, defaultUrl: 'https://api.example.com', defaultModel: 'suno-v4' },
  { kind: 'local_acestep', label: { cs: 'Lokální ACE-Step (MPS/MLX/CUDA)', en: 'Local ACE-Step (MPS/MLX/CUDA)' }, group: { cs: 'Lokální AI', en: 'Local AI' }, defaultUrl: 'http://127.0.0.1:8000', defaultModel: 'ace-step-1.5-xl-turbo' },
  { kind: 'comfyui_local', label: { cs: 'Lokální ComfyUI (WebSocket)', en: 'Local ComfyUI (WebSocket)' }, group: { cs: 'Lokální AI', en: 'Local AI' }, defaultUrl: 'http://127.0.0.1:8188', defaultModel: 'comfyui-workflow' },
  { kind: 'local_cli', label: { cs: 'Lokální CLI / Skript', en: 'Local CLI / Script' }, group: { cs: 'Lokální AI', en: 'Local AI' }, defaultUrl: '', defaultModel: 'local-script' },
  { kind: 'custom_http', label: { cs: 'Univerzální Custom HTTP Adapter', en: 'Universal Custom HTTP Adapter' }, group: { cs: 'Custom', en: 'Custom' }, defaultUrl: 'https://api.example.com/generate', defaultModel: 'custom-model' },
];

const LYRIA_MODEL_PRESETS: {
  id: string;
  label: { cs: string; en: string };
  url: string;
  hint: { cs: string; en: string };
}[] = [
  {
    id: 'lyria-4',
    label: { cs: 'Lyria 4 (45–300 s · vokály + audio reference)', en: 'Lyria 4 (45–300s · vocals + audio ref)' },
    url: 'https://generativelanguage.googleapis.com',
    hint: {
      cs: 'Gemini API v1beta (placený tarif). 48 kHz stereo, celé písně 45 s – 5 min, zpěv/texty i přímá audio reference.',
      en: 'Gemini API v1beta (paid tier). 48 kHz stereo, full songs 45s–5 min, vocals/lyrics & direct audio reference.',
    },
  },
  {
    id: 'lyria-3.5',
    label: { cs: 'Lyria 3.5 (15–180 s · celé skladby)', en: 'Lyria 3.5 (15–180s · full songs)' },
    url: 'https://generativelanguage.googleapis.com',
    hint: {
      cs: 'Gemini API v1beta (placený tarif). 44,1 kHz stereo, skladby do 3 min se zpěvem i texty (bez audio reference).',
      en: 'Gemini API v1beta (paid tier). 44.1 kHz stereo, songs up to 3 min with vocals/lyrics (text prompt only).',
    },
  },
  {
    id: 'lyria-3-pro-preview',
    label: { cs: 'Lyria 3 Pro Preview (15–180 s)', en: 'Lyria 3 Pro Preview (15–180s)' },
    url: 'https://generativelanguage.googleapis.com',
    hint: {
      cs: 'Gemini API v1beta. Předchozí generace pro celé skladby do 3 min.',
      en: 'Gemini API v1beta. Previous generation for full songs up to 3 min.',
    },
  },
  {
    id: 'lyria-3-clip-preview',
    label: { cs: 'Lyria 3 Clip Preview (30 s smyčky)', en: 'Lyria 3 Clip Preview (30s clips)' },
    url: 'https://generativelanguage.googleapis.com',
    hint: {
      cs: 'Gemini API v1beta. Rychlé 30s smyčky a koncepty se zpěvem i texty.',
      en: 'Gemini API v1beta. Fast 30s clips and loops with vocals and lyrics.',
    },
  },
  {
    id: 'lyria-002',
    label: { cs: 'Lyria 002 (Legacy Vertex AI · 30 s)', en: 'Lyria 002 (Legacy Vertex AI · 30s)' },
    url: 'https://us-central1-aiplatform.googleapis.com/v1/projects/PROJECT_ID/locations/us-central1/publishers/google/models/lyria-002:predict',
    hint: {
      cs: 'Starší Vertex AI endpoint (:predict) vyžaduje OAuth token. Pevná délka 30 s, pouze instrumentální.',
      en: 'Legacy Vertex AI endpoint (:predict) requiring OAuth token. Fixed 30s, instrumental only.',
    },
  },
];

function isVertexLyriaConfig(modelId: string, baseUrl: string): boolean {
  const u = (baseUrl || '').toLowerCase();
  const m = (modelId || '').toLowerCase();
  return u.includes(':predict') || u.includes('aiplatform.googleapis.com') || m === 'lyria-002';
}

function readMaxDurationOverride(configJson: string): string {
  try {
    const parsed = JSON.parse(configJson || '{}');
    if (typeof parsed?.max_duration_sec === 'number' && parsed.max_duration_sec > 0) {
      return String(Math.round(parsed.max_duration_sec));
    }
  } catch {
    /* ignore */
  }
  return '';
}

function mergeMaxDurationIntoConfig(configJson: string, maxDurRaw: string): string {
  const trimmed = maxDurRaw.trim();
  let obj: Record<string, unknown> = {};
  try {
    const parsed = JSON.parse(configJson || '{}');
    if (parsed && typeof parsed === 'object' && !Array.isArray(parsed)) {
      obj = parsed as Record<string, unknown>;
    }
  } catch {
    return configJson;
  }
  if (!trimmed) {
    delete obj.max_duration_sec;
  } else {
    const num = Number(trimmed);
    if (Number.isFinite(num) && num >= 10) {
      obj.max_duration_sec = Math.max(10, Math.min(1800, Math.round(num)));
    }
  }
  return JSON.stringify(obj, null, 2);
}

const LLM_TEMPLATES: { kind: string; label: string; defaultUrl: string; defaultModel: string }[] = [
  { kind: 'cli_antigravity', label: 'Google Antigravity CLI (agy · AI Pro)', defaultUrl: '', defaultModel: 'gemini-4-neon' },
  { kind: 'cli_gemini', label: 'Google Gemini CLI (gemini · AI Pro)', defaultUrl: '', defaultModel: 'gemini-2.5-pro' },
  { kind: 'cli_claude', label: 'Claude Code CLI (claude · Pro/Max)', defaultUrl: '', defaultModel: 'sonnet' },
  { kind: 'cli_codex', label: 'OpenAI Codex CLI (codex · Plus/Pro)', defaultUrl: '', defaultModel: 'gpt-5.4' },
  { kind: 'ollama', label: 'Ollama (Local)', defaultUrl: 'http://127.0.0.1:11434', defaultModel: 'qwen2.5:7b' },
  { kind: 'lm_studio', label: 'LM Studio (Local)', defaultUrl: 'http://127.0.0.1:1234', defaultModel: 'local-model' },
  { kind: 'openai', label: 'OpenAI API', defaultUrl: 'https://api.openai.com', defaultModel: 'gpt-4.1-mini' },
  { kind: 'anthropic', label: 'Anthropic API', defaultUrl: 'https://api.anthropic.com', defaultModel: 'claude-3-5-sonnet-latest' },
  { kind: 'google_gemini', label: 'Google Gemini API', defaultUrl: 'https://generativelanguage.googleapis.com', defaultModel: 'gemini-2.5-flash' },
  { kind: 'openai_compatible', label: 'OpenAI-compatible', defaultUrl: 'https://api.openai.com', defaultModel: 'gpt-4.1-mini' },
];

type ProviderDomainTab = 'music' | 'llm' | 'voice_preview';

export const ProvidersView: React.FC<ProvidersViewProps> = ({
  lang,
  providers,
  llms,
  onSaveProvider,
  onDeleteProvider,
  onDeleteProviderSecret,
  onTestProvider,
  creditsByProvider = {},
  loadingCreditsId = null,
  onFetchCredits,
  onOpenExternalUrl,
  onExportBlueprint,
  onImportBlueprint,
  onSaveLlm,
  onDeleteLlm,
  onTestLlm,
  voiceEngines = [],
  onSaveVoiceEngine,
  onDeleteVoiceEngine,
  onTestVoiceEngine,
  initialDomainTab,
}) => {
  const cs = lang === 'cs';
  const [domainTab, setDomainTab] = useState<ProviderDomainTab>(initialDomainTab ?? 'music');
  const [cliAgents, setCliAgents] = useState<DetectedCliAgent[]>([]);
  const [scanningCli, setScanningCli] = useState(false);

  useEffect(() => {
    if (initialDomainTab) {
      setDomainTab(initialDomainTab);
    }
  }, [initialDomainTab]);

  const scanCliAgents = async () => {
    setScanningCli(true);
    try {
      const list = await desktopApi.detectCliAgents();
      setCliAgents(list);
    } catch {
      /* ignore */
    } finally {
      setScanningCli(false);
    }
  };

  useEffect(() => {
    if (domainTab === 'llm' && cliAgents.length === 0) {
      void scanCliAgents();
    }
  }, [domainTab]);
  const [providerModalOpen, setProviderModalOpen] = useState(false);
  const [llmModalOpen, setLlmModalOpen] = useState(false);
  const [voiceModalOpen, setVoiceModalOpen] = useState(false);
  const [veKind, setVeKind] = useState('local_voice_http');
  const [veDomain, setVeDomain] = useState('voice_tts');
  const [veName, setVeName] = useState('Chatterbox Local');
  const [veUrl, setVeUrl] = useState('http://127.0.0.1:8880');
  const [veModel, setVeModel] = useState('chatterbox');
  const [veKey, setVeKey] = useState('');
  const [blueprintModalOpen, setBlueprintModalOpen] = useState(false);

  const [testResults, setTestResults] = useState<Record<string, ConnectionTestResult>>({});
  const [editingId, setEditingId] = useState<string | null>(null);
  const [kind, setKind] = useState<ProviderKind>('runpod_serverless');
  const [name, setName] = useState(cs ? 'Můj RunPod ACE-Step' : 'My RunPod ACE-Step');
  const [baseUrl, setBaseUrl] = useState('https://api.runpod.ai');
  const [modelId, setModelId] = useState('ace-step-1.5-xl-turbo');
  const [endpointId, setEndpointId] = useState('');
  const [apiKey, setApiKey] = useState('');
  const [configJson, setConfigJson] = useState('{}');
  const [maxDurationOverride, setMaxDurationOverride] = useState('');
  const [blueprintText, setBlueprintText] = useState('');
  const [llmKind, setLlmKind] = useState('ollama');
  const [llmName, setLlmName] = useState('Ollama Local');
  const [llmUrl, setLlmUrl] = useState('http://127.0.0.1:11434');
  const [llmModel, setLlmModel] = useState('qwen2.5:7b');
  const [llmKey, setLlmKey] = useState('');
  const [msg, setMsg] = useState<string | null>(null);
  const [msgType, setMsgType] = useState<'info' | 'error'>('info');

  const notify = (text: string, type: 'info' | 'error' = 'info') => {
    setMsg(text);
    setMsgType(type);
  };

  const selectLlmTemplate = (nextKind: string) => {
    const tpl = LLM_TEMPLATES.find((t) => t.kind === nextKind);
    setLlmKind(nextKind);
    if (tpl) {
      setLlmName(tpl.label);
      setLlmUrl(tpl.defaultUrl);
      setLlmModel(tpl.defaultModel);
    }
  };

  const selectTemplate = (tplKind: ProviderKind) => {
    const tpl = PROVIDER_TEMPLATES.find((t) => t.kind === tplKind);
    setKind(tplKind);
    setMaxDurationOverride('');
    if (tpl) {
      setName(tpl.label[lang]);
      setBaseUrl(tpl.defaultUrl);
      setModelId(tpl.defaultModel);
    }
    if (tplKind === 'custom_http') {
      setConfigJson(
        JSON.stringify(
          {
            mode: 'sync_json',
            auth_type: 'bearer',
            submit_url: 'https://api.example.com/generate',
            body_template: '{"prompt":"{{prompt}}","duration_sec":{{duration_sec}},"bpm":{{bpm}},"seed":{{seed}}}',
            audio_url_path: 'audio_url',
            balance_url: 'https://api.example.com/balance',
            balance_path: 'data.credits_remaining',
            balance_unit: 'credits',
            is_local: false,
          },
          null,
          2,
        ),
      );
    } else {
      setConfigJson('{}');
    }
  };

  const openAddProvider = () => {
    setEditingId(null);
    selectTemplate('runpod_serverless');
    setEndpointId('');
    setApiKey('');
    setProviderModalOpen(true);
  };

  const openEditProvider = (p: ProviderView) => {
    setEditingId(p.id);
    setKind(p.kind);
    setName(p.name);
    setBaseUrl(p.base_url || '');
    setModelId(p.model_id || '');
    setEndpointId(p.endpoint_id || '');
    setConfigJson(p.config_json || '{}');
    setMaxDurationOverride(readMaxDurationOverride(p.config_json || '{}'));
    setApiKey('');
    setProviderModalOpen(true);
  };

  return (
    <div className="flex-1 overflow-y-auto p-6 space-y-5 max-w-5xl">
      {/* Clean Header + Primary Add CTA */}
      <header className="flex items-start justify-between gap-4 flex-wrap">
        <div className="min-w-0">
          <h1 className="text-[20px] font-bold text-white font-display flex items-center gap-2">
            <Cpu className="w-5 h-5 text-[#FF5A36]" />
            {cs ? 'AI Engine Hub' : 'AI Engine Hub'}
          </h1>
          <p className="text-[12.5px] text-[#9AA3B2] mt-1">
            {cs
              ? 'API klíče zůstávají v nativním OS Keychainu a nikdy se neodesílají na servery LocalioSound.'
              : 'API keys stay in your native OS keychain and are never sent to LocalioSound servers.'}
          </p>
        </div>

        <div className="flex items-center gap-2 shrink-0">
          {domainTab === 'music' && (
            <>
              <button
                type="button"
                onClick={() => setBlueprintModalOpen(true)}
                className="flex items-center gap-1.5 px-3 py-2 rounded-lg bg-[#111318] border border-white/[0.08] hover:border-white/[0.2] text-[12px] text-[#C4CBD6] hover:text-white transition"
              >
                <Upload className="w-3.5 h-3.5 text-[#FF8A3D]" />
                <span>Blueprint</span>
              </button>
              <button
                type="button"
                onClick={openAddProvider}
                className="flex items-center gap-1.5 px-3.5 py-2 rounded-lg bg-gradient-to-r from-[#FF5A36] to-[#FF8A3D] hover:opacity-95 text-[12.5px] font-semibold text-white transition"
              >
                <Plus className="w-4 h-4" />
                <span>{cs ? 'Přidat engine' : 'Add Engine'}</span>
              </button>
            </>
          )}
          {domainTab === 'llm' && (
            <button
              type="button"
              onClick={() => setLlmModalOpen(true)}
              className="flex items-center gap-1.5 px-3.5 py-2 rounded-lg bg-gradient-to-r from-[#FF5A36] to-[#FF8A3D] hover:opacity-95 text-[12.5px] font-semibold text-white transition"
            >
              <Plus className="w-4 h-4" />
              <span>{cs ? 'Přidat Co-pilot LLM' : 'Add Co-pilot LLM'}</span>
            </button>
          )}
          {domainTab === 'voice_preview' && onSaveVoiceEngine && (
            <button
              type="button"
              onClick={() => setVoiceModalOpen(true)}
              className="flex items-center gap-1.5 px-3.5 py-2 rounded-lg bg-teal-500 hover:bg-teal-400 text-[12.5px] font-semibold text-white transition"
            >
              <Plus className="w-4 h-4" />
              <span>{cs ? 'Přidat Voice / STT engine' : 'Add Voice / STT Engine'}</span>
            </button>
          )}
        </div>
      </header>

      {/* Domain Tabs */}
      <div className="flex items-center gap-1.5 border-b border-white/[0.07] pb-3 flex-wrap">
        <button
          type="button"
          onClick={() => setDomainTab('music')}
          className={`flex items-center gap-2 px-3 py-1.5 rounded-lg text-[12.5px] font-medium border transition ${
            domainTab === 'music'
              ? 'bg-[#111318] border-[#FF5A36]/45 text-white'
              : 'border-transparent text-[#9AA3B2] hover:text-white hover:bg-white/[0.04]'
          }`}
        >
          <span className="w-2 h-2 rounded-full bg-[#FF5A36]" />
          <span>{cs ? 'Hudební enginy' : 'Music Engines'}</span>
          <span className="text-[11px] font-mono text-[#687283]">{providers.length}</span>
        </button>

        <button
          type="button"
          onClick={() => setDomainTab('llm')}
          className={`flex items-center gap-2 px-3 py-1.5 rounded-lg text-[12.5px] font-medium border transition ${
            domainTab === 'llm'
              ? 'bg-[#111318] border-purple-400/45 text-white'
              : 'border-transparent text-[#9AA3B2] hover:text-white hover:bg-white/[0.04]'
          }`}
        >
          <span className="w-2 h-2 rounded-full bg-purple-400" />
          <span>{cs ? 'Co-pilot LLM' : 'Co-pilot LLMs'}</span>
          <span className="text-[11px] font-mono text-[#687283]">{llms.length}</span>
        </button>

        <button
          type="button"
          onClick={() => setDomainTab('voice_preview')}
          className={`flex items-center gap-2 px-3 py-1.5 rounded-lg text-[12.5px] font-medium border transition ${
            domainTab === 'voice_preview'
              ? 'bg-[#111318] border-teal-400/45 text-white'
              : 'border-transparent text-[#9AA3B2] hover:text-white hover:bg-white/[0.04]'
          }`}
        >
          <span className="w-2 h-2 rounded-full bg-teal-400" />
          <span>{cs ? 'Hlas & STT' : 'Voice & STT'}</span>
          <span className="text-[11px] font-mono text-teal-300">{voiceEngines.length}</span>
        </button>
      </div>

      {msg && (
        <div
          className={`px-3.5 py-2 rounded-lg border text-[12.5px] flex items-center justify-between gap-2 ${
            msgType === 'error'
              ? 'bg-rose-500/12 border-rose-500/30 text-rose-300'
              : 'bg-[#FF5A36]/12 border-[#FF5A36]/30 text-[#FF8A3D]'
          }`}
        >
          <span>{msg}</span>
          <button type="button" onClick={() => setMsg(null)} className="opacity-70 hover:opacity-100">
            <X className="w-3.5 h-3.5" />
          </button>
        </div>
      )}

      {/* TAB 1: Music Engines */}
      {domainTab === 'music' && (
        <section className="grid grid-cols-1 md:grid-cols-2 gap-3.5">
          {providers.map((p) => {
            const tr = testResults[p.id];
            const cred = creditsByProvider[p.id];
            const defaultBillingUrl: Record<string, string> = {
              localiosound_cloud: 'https://localiosound.com/cs/ucet/',
              runpod_serverless: 'https://www.runpod.io/console/user/billing',
              elevenlabs_music: 'https://elevenlabs.io/app/subscription',
              fal_ai: 'https://fal.ai/dashboard/billing',
              replicate: 'https://replicate.com/account/billing',
              google_lyria: isVertexLyriaConfig(p.model_id || '', p.base_url || '')
                ? 'https://console.cloud.google.com/billing'
                : 'https://aistudio.google.com/spend',
            };
            const billingUrl = cred?.billing_url || defaultBillingUrl[p.kind] || null;
            const loading = loadingCreditsId === p.id;

            return (
              <div
                key={p.id}
                className="bg-[#111318] border border-white/[0.08] rounded-xl p-4 flex flex-col justify-between gap-3"
              >
                <div className="space-y-2.5">
                  <div className="flex items-start justify-between gap-2">
                    <div className="min-w-0">
                      <div className="flex items-center gap-1.5 flex-wrap">
                        <span className="text-[14px] font-semibold text-white truncate">{p.name}</span>
                        {['fal_ai', 'replicate', 'elevenlabs_music', 'suno_gateway'].includes(p.kind) && (
                          <span className="text-[10px] font-mono px-1.5 py-0.5 rounded-full bg-amber-500/15 text-amber-300 whitespace-nowrap">
                            Experimental
                          </span>
                        )}
                        {p.kind === 'google_lyria' && (
                          isVertexLyriaConfig(p.model_id || '', p.base_url || '') ? (
                            <span className="text-[10px] font-mono px-1.5 py-0.5 rounded-full bg-amber-500/15 text-amber-300 whitespace-nowrap">
                              Vertex legacy
                            </span>
                          ) : (
                            <span className="text-[10px] font-mono px-1.5 py-0.5 rounded-full bg-sky-500/15 text-sky-300 whitespace-nowrap">
                              Gemini v1beta
                            </span>
                          )
                        )}
                      </div>
                      <div className="text-[11.5px] font-mono text-[#687283] mt-0.5 truncate">
                        {p.model_id || p.kind} · {p.capabilities.min_duration_sec}–{p.capabilities.max_duration_sec}s
                      </div>
                    </div>

                    <span
                      className={`text-[10.5px] font-mono px-2 py-0.5 rounded-full whitespace-nowrap shrink-0 ${
                        p.distribution_rights === 'eligible_for_public_library'
                          ? 'bg-emerald-500/15 text-emerald-300'
                          : 'bg-amber-500/15 text-amber-300'
                      }`}
                    >
                      {p.distribution_rights === 'eligible_for_public_library'
                        ? 'Public + Private'
                        : 'Private only'}
                    </span>
                  </div>

                  <div className="flex items-center justify-between gap-2 text-[11.5px] text-[#9AA3B2]">
                    <span className="flex items-center gap-1.5 font-mono truncate">
                      <KeyRound className="w-3.5 h-3.5 shrink-0" />
                      {p.secret_status.configured
                        ? `Keychain ${p.secret_status.masked_tail}`
                        : cs
                          ? 'Bez klíče'
                          : 'No key'}
                    </span>
                    <div className="flex items-center gap-1 shrink-0">
                      <button
                        type="button"
                        onClick={() => openEditProvider(p)}
                        className="p-1.5 rounded-md bg-white/[0.05] hover:bg-white/[0.1] text-[#9AA3B2] hover:text-white"
                        title={cs ? 'Upravit' : 'Edit'}
                      >
                        <Pencil className="w-3.5 h-3.5" />
                      </button>
                      {p.secret_status.configured && (
                        <button
                          type="button"
                          onClick={async () => {
                            try {
                              await onDeleteProviderSecret(p.id);
                              notify(cs ? 'API klíč smazán z Keychainu.' : 'API key deleted from Keychain.');
                            } catch (e) {
                              notify(e instanceof Error ? e.message : String(e), 'error');
                            }
                          }}
                          className="px-2 py-1 rounded-md bg-amber-500/10 hover:bg-amber-500/20 text-[11px] text-amber-300"
                          title={cs ? 'Smazat API klíč' : 'Delete API key'}
                        >
                          {cs ? 'Smazat klíč' : 'Drop key'}
                        </button>
                      )}
                      <button
                        type="button"
                        onClick={async () => {
                          try {
                            const r = await onTestProvider(p.id);
                            setTestResults((prev) => ({ ...prev, [p.id]: r }));
                          } catch (e) {
                            notify(e instanceof Error ? e.message : String(e), 'error');
                          }
                        }}
                        className="px-2.5 py-1 rounded-md bg-white/[0.07] hover:bg-white/[0.12] text-[11.5px] font-medium text-white"
                      >
                        Test
                      </button>
                      <button
                        type="button"
                        onClick={async () => {
                          try {
                            const json = await onExportBlueprint(p.id);
                            setBlueprintText(json);
                            setBlueprintModalOpen(true);
                          } catch (e) {
                            notify(e instanceof Error ? e.message : String(e), 'error');
                          }
                        }}
                        className="p-1.5 rounded-md bg-white/[0.05] hover:bg-white/[0.1] text-[#9AA3B2] hover:text-white"
                        title="Export Blueprint"
                      >
                        <Download className="w-3.5 h-3.5" />
                      </button>
                      {p.id !== 'prov_localiosound_cloud' && (
                        <button
                          type="button"
                          onClick={async () => {
                            try {
                              await onDeleteProvider(p.id);
                              notify(cs ? `Poskytovatel '${p.name}' odstraněn.` : `Provider '${p.name}' removed.`);
                            } catch (e) {
                              notify(e instanceof Error ? e.message : String(e), 'error');
                            }
                          }}
                          className="p-1.5 rounded-md bg-rose-500/10 hover:bg-rose-500/20 text-rose-300"
                          title={cs ? 'Odstranit' : 'Remove'}
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      )}
                    </div>
                  </div>

                  {tr && (
                    <div className={`text-[11.5px] font-mono flex items-center gap-1.5 ${tr.ok ? 'text-emerald-400' : 'text-rose-400'}`}>
                      {tr.ok ? <CheckCircle2 className="w-3.5 h-3.5 shrink-0" /> : <XCircle className="w-3.5 h-3.5 shrink-0" />}
                      <span className="truncate">
                        {tr.message} ({tr.latency_ms} ms)
                      </span>
                    </div>
                  )}
                </div>

                {/* Credits Footer */}
                <div className="pt-2.5 border-t border-white/[0.06] flex items-center justify-between gap-2 flex-wrap">
                  <div className="text-[11.5px] text-[#9AA3B2] min-w-0 flex-1">
                    {cred ? (
                      <span className="flex items-center gap-1.5 flex-wrap">
                        <Coins
                          className={`w-3.5 h-3.5 shrink-0 ${
                            cred.status === 'error'
                              ? 'text-rose-400'
                              : cred.badge_text
                                ? 'text-emerald-400'
                                : 'text-[#687283]'
                          }`}
                        />
                        <span className={cred.status === 'error' ? 'text-rose-300' : cred.badge_text ? 'text-emerald-300 font-mono' : ''}>
                          {cred.badge_text ||
                            (cred.status === 'not_configured'
                              ? cs
                                ? 'Připojte klíč pro zobrazení kreditů.'
                                : 'Connect key to view credits.'
                              : cred.status === 'unsupported'
                                ? cs
                                  ? 'Zůstatek v Billing.'
                                  : 'Check balance in Billing.'
                                : cred.status === 'ok'
                                  ? cs
                                    ? 'Lokální běh zdarma.'
                                    : 'Local free run.'
                                  : cred.message)}
                        </span>
                        <span className="text-[11px] font-mono text-[#687283]">
                          · {cred.local_take_count} takes
                        </span>
                      </span>
                    ) : (
                      <span className="text-[11px] text-[#687283]">
                        {cs ? 'Kredity a lokální využití' : 'Credits & local usage'}
                      </span>
                    )}
                  </div>
                  <div className="flex items-center gap-1.5 shrink-0">
                    {onFetchCredits && (
                      <button
                        type="button"
                        disabled={loading}
                        onClick={() => void onFetchCredits(p.id)}
                        className="flex items-center gap-1 px-2 py-1 rounded-md bg-white/[0.05] hover:bg-white/[0.1] disabled:opacity-40 text-[11px] text-white"
                      >
                        <RefreshCw className={`w-3 h-3 ${loading ? 'animate-spin' : ''}`} />
                        {cs ? 'Kredity' : 'Credits'}
                      </button>
                    )}
                    {billingUrl && onOpenExternalUrl && (
                      <button
                        type="button"
                        onClick={() => onOpenExternalUrl(billingUrl)}
                        className="flex items-center gap-1 px-2 py-1 rounded-md bg-white/[0.05] hover:bg-white/[0.1] text-[11px] text-[#9AA3B2] hover:text-white"
                      >
                        Billing
                        <ExternalLink className="w-2.5 h-2.5" />
                      </button>
                    )}
                  </div>
                </div>
              </div>
            );
          })}
        </section>
      )}

      {/* TAB 2: Co-pilot LLMs */}
      {domainTab === 'llm' && (
        <section className="space-y-4">
          {/* Local Subscription CLI Agents (Antigravity / Gemini / Claude Code / Codex) */}
          <div className="rounded-xl bg-[#111318] border border-teal-500/25 p-4 space-y-3">
            <div className="flex items-center justify-between gap-3 flex-wrap">
              <div className="flex items-center gap-2 min-w-0">
                <Terminal className="w-4 h-4 text-teal-400 shrink-0" />
                <div>
                  <div className="text-[13.5px] font-semibold text-white">
                    {cs
                      ? 'Lokální CLI Agenti (využití vašich předplatných bez API klíčů)'
                      : 'Local Subscription CLI Agents (Zero API Keys)'}
                  </div>
                  <div className="text-[11.5px] text-[#9AA3B2]">
                    {cs
                      ? 'Připojte lokálně přihlášené Antigravity (Google AI Pro), Gemini CLI, Claude Code nebo Codex pro Auto-Cast, dabing Isochrony, prompty a AI Producenta.'
                      : 'Connect locally signed-in Antigravity (Google AI Pro), Gemini CLI, Claude Code, or Codex for Auto-Cast, Dubbing Isochrony, prompts & Producer Agent.'}
                  </div>
                </div>
              </div>
              <button
                type="button"
                disabled={scanningCli}
                onClick={() => void scanCliAgents()}
                className="flex items-center gap-1.5 px-2.5 py-1.5 rounded-lg bg-white/[0.06] hover:bg-white/[0.12] text-[11.5px] text-[#D1D6E0] disabled:opacity-45"
              >
                <RefreshCw className={`w-3.5 h-3.5 ${scanningCli ? 'animate-spin' : ''}`} />
                <span>{cs ? 'Znovu skenovat' : 'Rescan CLIs'}</span>
              </button>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 gap-2.5">
              {cliAgents.map((agent) => {
                const alreadyAdded = llms.find((l) => l.kind === agent.kind);
                return (
                  <div
                    key={agent.kind}
                    className="rounded-lg bg-[#090A0D] border border-white/[0.08] p-3 flex flex-col justify-between gap-2"
                  >
                    <div className="flex items-start justify-between gap-2">
                      <div className="min-w-0">
                        <div className="text-[12.5px] font-semibold text-white truncate">
                          {agent.label}
                        </div>
                        <div className="text-[11px] text-[#9AA3B2] mt-0.5">
                          {cs ? agent.subscription_hint_cs : agent.subscription_hint_en}
                        </div>
                      </div>
                      <span
                        className={`text-[10px] font-mono px-2 py-0.5 rounded-full shrink-0 ${
                          agent.found
                            ? 'bg-emerald-500/15 text-emerald-300'
                            : 'bg-white/[0.05] text-[#687283]'
                        }`}
                      >
                        {agent.found ? (cs ? 'Nalezeno' : 'Installed') : cs ? 'Nenalezeno' : 'Not found'}
                      </span>
                    </div>

                    <div className="flex items-center justify-between gap-2 pt-1.5 border-t border-white/[0.06] text-[11px]">
                      <span className="font-mono text-[#687283] truncate" title={agent.resolved_path ?? agent.install_hint}>
                        {agent.found
                          ? agent.version || agent.resolved_path
                          : agent.install_hint}
                      </span>
                      {alreadyAdded ? (
                        <span className="text-teal-300 font-medium shrink-0">
                          {alreadyAdded.is_default ? (cs ? '✓ Výchozí' : '✓ Default') : cs ? '✓ Připojeno' : '✓ Connected'}
                        </span>
                      ) : agent.found ? (
                        <button
                          type="button"
                          onClick={async () => {
                            try {
                              await onSaveLlm({
                                kind: agent.kind,
                                name: agent.label,
                                base_url: agent.resolved_path,
                                model_id: agent.recommended_model,
                                is_default: true,
                              });
                              notify(
                                cs
                                  ? `CLI Agent '${agent.label}' připojen jako výchozí Co-pilot.`
                                  : `CLI Agent '${agent.label}' connected as default Co-pilot.`,
                              );
                            } catch (e) {
                              notify(e instanceof Error ? e.message : String(e), 'error');
                            }
                          }}
                          className="shrink-0 px-2.5 py-1 rounded-md bg-teal-500 hover:bg-teal-400 text-white font-semibold"
                        >
                          {cs ? 'Připojit' : 'Connect'}
                        </button>
                      ) : null}
                    </div>
                  </div>
                );
              })}
            </div>
          </div>

          {llms.length === 0 ? (
            <div className="rounded-xl bg-[#111318] border border-white/[0.08] p-8 text-center space-y-2">
              <Sparkles className="w-6 h-6 text-purple-400 mx-auto" />
              <div className="text-[14px] font-semibold text-white">
                {cs ? 'Zatím žádné Co-pilot LLM' : 'No Co-pilot LLMs configured yet'}
              </div>
              <p className="text-[12.5px] text-[#9AA3B2]">
                {cs
                  ? 'Připojte lokální Ollama / LM Studio nebo OpenAI / Anthropic / Gemini pro vylepšení promptů a psaní textů.'
                  : 'Connect local Ollama / LM Studio or OpenAI / Anthropic / Gemini for prompt refinement and lyrics drafting.'}
              </p>
            </div>
          ) : (
            <div className="grid grid-cols-1 md:grid-cols-2 gap-3.5">
              {llms.map((l) => (
                <div
                  key={l.id}
                  className="bg-[#111318] border border-white/[0.08] rounded-xl p-4 flex flex-col justify-between gap-3"
                >
                  <div className="flex items-start justify-between gap-2">
                    <div className="min-w-0">
                      <div className="text-[14px] font-semibold text-white flex items-center gap-2">
                        <span className="truncate">{l.name}</span>
                        {l.is_default && (
                          <span className="text-[10px] font-mono px-2 py-0.5 rounded-full bg-emerald-500/15 text-emerald-300 shrink-0">
                            {cs ? 'Výchozí' : 'Default'}
                          </span>
                        )}
                      </div>
                      <div className="text-[11.5px] font-mono text-[#687283] mt-0.5 truncate">
                        {l.kind} · {l.model_id}
                      </div>
                      {l.base_url && (
                        <div className="text-[11px] font-mono text-[#687283] truncate mt-0.5">{l.base_url}</div>
                      )}
                    </div>
                  </div>

                  {testResults[l.id] && (
                    <div className={`text-[11.5px] font-mono ${testResults[l.id].ok ? 'text-emerald-400' : 'text-rose-400'}`}>
                      {testResults[l.id].message}
                    </div>
                  )}

                  <div className="pt-2.5 border-t border-white/[0.06] flex items-center justify-end gap-1.5">
                    {!l.is_default && (
                      <button
                        type="button"
                        onClick={async () => {
                          try {
                            await onSaveLlm({
                              id: l.id,
                              kind: l.kind,
                              name: l.name,
                              base_url: l.base_url,
                              model_id: l.model_id,
                              is_default: true,
                            });
                            notify(cs ? `Výchozí LLM: ${l.name}` : `Default LLM: ${l.name}`);
                          } catch (e) {
                            notify(e instanceof Error ? e.message : String(e), 'error');
                          }
                        }}
                        className="px-2.5 py-1 rounded-md bg-white/[0.06] hover:bg-white/[0.12] text-[11.5px] text-[#C4CBD6]"
                      >
                        {cs ? 'Nastavit výchozí' : 'Set default'}
                      </button>
                    )}
                    <button
                      type="button"
                      onClick={async () => {
                        try {
                          const r = await onTestLlm(l.id);
                          setTestResults((prev) => ({ ...prev, [l.id]: r }));
                        } catch (e) {
                          notify(e instanceof Error ? e.message : String(e), 'error');
                        }
                      }}
                      className="px-2.5 py-1 rounded-md bg-white/[0.07] hover:bg-white/[0.12] text-[11.5px] font-medium text-white"
                    >
                      Test
                    </button>
                    <button
                      type="button"
                      onClick={async () => {
                        try {
                          await onDeleteLlm(l.id);
                          notify(cs ? `LLM '${l.name}' odstraněno.` : `LLM '${l.name}' removed.`);
                        } catch (e) {
                          notify(e instanceof Error ? e.message : String(e), 'error');
                        }
                      }}
                      className="p-1.5 rounded-md bg-rose-500/10 hover:bg-rose-500/20 text-rose-300"
                    >
                      <Trash2 className="w-3.5 h-3.5" />
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </section>
      )}

      {/* TAB 3: Live Voice & STT Engines */}
      {domainTab === 'voice_preview' && (
        <section className="space-y-4">
          <div className="rounded-xl bg-[#111318] border border-teal-500/25 p-4 flex items-center justify-between gap-3 flex-wrap text-[12px]">
            <div className="flex items-center gap-2.5">
              <Mic className="w-4 h-4 text-teal-400 shrink-0" />
              <span className="text-[#D1D6E0]">
                {cs
                  ? 'Lokální Voice Worker (Chatterbox / Kokoro / Whisper): spusťte `python3 voice-worker/server.py` na portu 8880.'
                  : 'Local Voice Worker (Chatterbox / Kokoro / Whisper): run `python3 voice-worker/server.py` on port 8880.'}
              </span>
            </div>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 gap-3.5">
            {voiceEngines.map((ve) => {
              const tr = testResults[ve.id];
              return (
                <div
                  key={ve.id}
                  className="bg-[#111318] border border-white/[0.08] rounded-xl p-4 flex flex-col justify-between gap-3"
                >
                  <div className="flex items-start justify-between gap-2">
                    <div className="min-w-0">
                      <div className="text-[14px] font-semibold text-white flex items-center gap-1.5 flex-wrap">
                        <span className="truncate">{ve.name}</span>
                        {ve.is_default && (
                          <span className="text-[10px] font-mono px-1.5 py-0.5 rounded-full bg-teal-500/15 text-teal-300">
                            {cs ? 'Výchozí' : 'Default'}
                          </span>
                        )}
                      </div>
                      <div className="text-[11.5px] font-mono text-[#687283] mt-0.5 truncate">
                        {ve.model_id || ve.kind} · {ve.base_url || 'local'}
                      </div>
                    </div>
                    <span className="text-[10.5px] font-mono px-2 py-0.5 rounded-full bg-white/[0.06] text-[#9AA3B2] whitespace-nowrap shrink-0">
                      {ve.domain === 'stt' ? 'STT' : ve.supports_cloning ? 'TTS + Clone' : 'TTS'}
                    </span>
                  </div>

                  {tr && (
                    <div className={`text-[11.5px] font-mono flex items-center gap-1.5 ${tr.ok ? 'text-emerald-400' : 'text-rose-400'}`}>
                      {tr.ok ? <CheckCircle2 className="w-3.5 h-3.5 shrink-0" /> : <XCircle className="w-3.5 h-3.5 shrink-0" />}
                      <span className="truncate">
                        {tr.message} ({tr.latency_ms} ms)
                      </span>
                    </div>
                  )}

                  <div className="pt-2.5 border-t border-white/[0.06] flex items-center justify-between gap-2 text-[11.5px]">
                    <span className="font-mono text-[#9AA3B2] flex items-center gap-1">
                      <KeyRound className="w-3.5 h-3.5" />
                      {ve.secret_status.configured
                        ? `Keychain ${ve.secret_status.masked_tail}`
                        : cs
                          ? 'Lokální / bez klíče'
                          : 'Local / No key'}
                    </span>
                    <div className="flex items-center gap-1.5">
                      {!ve.is_default && onSaveVoiceEngine && (
                        <button
                          type="button"
                          onClick={async () => {
                            await onSaveVoiceEngine({
                              id: ve.id,
                              kind: ve.kind,
                              domain: ve.domain,
                              name: ve.name,
                              base_url: ve.base_url,
                              model_id: ve.model_id,
                              is_default: true,
                              supports_cloning: ve.supports_cloning,
                            });
                            notify(cs ? `Výchozí engine: ${ve.name}` : `Default engine: ${ve.name}`);
                          }}
                          className="px-2 py-1 rounded-md bg-white/[0.06] hover:bg-white/[0.12] text-[#D1D6E0]"
                        >
                          {cs ? 'Výchozí' : 'Default'}
                        </button>
                      )}
                      {onTestVoiceEngine && (
                        <button
                          type="button"
                          onClick={async () => {
                            const r = await onTestVoiceEngine(ve.id);
                            setTestResults((prev) => ({ ...prev, [ve.id]: r }));
                          }}
                          className="px-2.5 py-1 rounded-md bg-white/[0.08] hover:bg-white/[0.14] text-white font-medium"
                        >
                          Test
                        </button>
                      )}
                      {onDeleteVoiceEngine && (
                        <button
                          type="button"
                          onClick={() => void onDeleteVoiceEngine(ve.id)}
                          className="p-1.5 rounded-md bg-rose-500/10 hover:bg-rose-500/20 text-rose-300"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      )}
                    </div>
                  </div>
                </div>
              );
            })}
          </div>

          {voiceModalOpen && onSaveVoiceEngine && (
            <div className="fixed inset-0 bg-black/65 backdrop-blur-[2px] flex items-center justify-center p-4 z-50" onClick={() => setVoiceModalOpen(false)}>
              <div className="w-full max-w-lg rounded-2xl bg-[#111318] border border-white/[0.14] shadow-2xl p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
                <div className="flex items-center justify-between">
                  <h2 className="text-[15px] font-semibold text-white">{cs ? 'Přidat Voice / STT Engine' : 'Add Voice / STT Engine'}</h2>
                  <button type="button" onClick={() => setVoiceModalOpen(false)} className="text-[#9AA3B2] hover:text-white"><X className="w-4 h-4" /></button>
                </div>
                <div className="grid grid-cols-1 sm:grid-cols-2 gap-3 text-[12px]">
                  <label className="block">
                    <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Typ' : 'Type'}</span>
                    <select
                      value={veKind}
                      onChange={(e) => {
                        const k = e.target.value;
                        setVeKind(k);
                        if (k === 'local_whisper' || k === 'openai_whisper_api') {
                          setVeDomain('stt');
                          setVeModel('large-v3-turbo');
                          setVeUrl(k === 'local_whisper' ? 'http://127.0.0.1:8880' : 'https://api.openai.com');
                          setVeName(k === 'local_whisper' ? 'Local Whisper STT' : 'OpenAI Whisper API');
                        } else {
                          setVeDomain('voice_tts');
                          setVeUrl(k === 'elevenlabs_voice' ? 'https://api.elevenlabs.io' : 'http://127.0.0.1:8880');
                          setVeModel(k === 'elevenlabs_voice' ? 'eleven_multilingual_v2' : k === 'openai_compatible_tts' ? 'kokoro-82m' : 'chatterbox');
                          setVeName(k === 'elevenlabs_voice' ? 'ElevenLabs Voice' : k === 'openai_compatible_tts' ? 'Kokoro / OpenAI TTS' : 'Chatterbox Local');
                        }
                      }}
                      className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2.5 py-2 text-white"
                    >
                      <option value="local_voice_http">Local Voice HTTP (Chatterbox / MLX)</option>
                      <option value="openai_compatible_tts">OpenAI-compatible TTS (Kokoro / OpenAI)</option>
                      <option value="elevenlabs_voice">ElevenLabs Voice &amp; Clone (BYOK)</option>
                      <option value="local_whisper">Local Whisper STT</option>
                      <option value="openai_whisper_api">OpenAI Whisper API (BYOK)</option>
                    </select>
                  </label>
                  <label className="block">
                    <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Název' : 'Name'}</span>
                    <input value={veName} onChange={(e) => setVeName(e.target.value)} className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2.5 py-2 text-white" />
                  </label>
                  <label className="block sm:col-span-2">
                    <span className="text-[11px] text-[#9AA3B2]">Base URL</span>
                    <input value={veUrl} onChange={(e) => setVeUrl(e.target.value)} className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2.5 py-2 font-mono text-white" />
                  </label>
                  <label className="block">
                    <span className="text-[11px] text-[#9AA3B2]">Model ID</span>
                    <input value={veModel} onChange={(e) => setVeModel(e.target.value)} className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2.5 py-2 font-mono text-white" />
                  </label>
                  <label className="block">
                    <span className="text-[11px] text-[#9AA3B2]">{cs ? 'API klíč (OS Keychain)' : 'API Key (OS Keychain)'}</span>
                    <input type="password" value={veKey} onChange={(e) => setVeKey(e.target.value)} placeholder="••••••••" className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2.5 py-2 font-mono text-white" />
                  </label>
                </div>
                <div className="flex justify-end gap-2 pt-2 border-t border-white/[0.07]">
                  <button type="button" onClick={() => setVoiceModalOpen(false)} className="px-3.5 py-2 rounded-lg bg-white/[0.06] text-[12px] text-[#9AA3B2]">
                    {cs ? 'Zrušit' : 'Cancel'}
                  </button>
                  <button
                    type="button"
                    onClick={async () => {
                      await onSaveVoiceEngine({
                        kind: veKind,
                        domain: veDomain,
                        name: veName,
                        base_url: veUrl,
                        model_id: veModel,
                        is_default: true,
                        supports_cloning: veKind === 'local_voice_http' || veKind === 'elevenlabs_voice',
                        api_key: veKey || undefined,
                      });
                      setVeKey('');
                      setVoiceModalOpen(false);
                      notify(cs ? `Voice engine '${veName}' uložen.` : `Voice engine '${veName}' saved.`);
                    }}
                    className="px-4 py-2 rounded-lg bg-teal-500 hover:bg-teal-400 text-[12.5px] font-semibold text-white"
                  >
                    {cs ? 'Uložit engine' : 'Save Engine'}
                  </button>
                </div>
              </div>
            </div>
          )}
        </section>
      )}

      {/* MODAL: Add / Edit Music Provider */}
      {providerModalOpen && (
        <div
          className="fixed inset-0 bg-black/65 backdrop-blur-[2px] flex items-center justify-center p-4 z-50"
          onClick={() => setProviderModalOpen(false)}
        >
          <div
            className="w-full max-w-2xl max-h-[88vh] overflow-y-auto rounded-2xl bg-[#111318] border border-white/[0.14] shadow-2xl p-5 space-y-4"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between">
              <h2 className="text-[15px] font-semibold text-white flex items-center gap-2">
                <Plus className="w-4 h-4 text-[#FF5A36]" />
                {editingId
                  ? cs ? 'Upravit hudební engine' : 'Edit Music Engine'
                  : cs ? 'Přidat hudební engine' : 'Add Music Engine'}
              </h2>
              <button
                type="button"
                onClick={() => setProviderModalOpen(false)}
                className="p-1 rounded-md text-[#9AA3B2] hover:text-white hover:bg-white/[0.06]"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
              <label className="block">
                <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Typ poskytovatele' : 'Provider type'}</span>
                <select
                  value={kind}
                  onChange={(e) => selectTemplate(e.target.value as ProviderKind)}
                  className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2.5 py-2 text-[12.5px] text-white"
                >
                  {PROVIDER_TEMPLATES.map((tpl) => (
                    <option key={tpl.kind} value={tpl.kind}>
                      [{tpl.group[lang]}] {tpl.label[lang]}
                    </option>
                  ))}
                </select>
              </label>
              <label className="block">
                <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Název' : 'Name'}</span>
                <input
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2.5 py-2 text-[12.5px] text-white"
                />
              </label>
              <label className="block">
                <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Base URL / Cesta ke skriptu' : 'Base URL / Script path'}</span>
                <input
                  value={baseUrl}
                  onChange={(e) => setBaseUrl(e.target.value)}
                  className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2.5 py-2 text-[12.5px] font-mono text-white"
                />
              </label>
              <label className="block">
                <span className="text-[11px] text-[#9AA3B2]">Model ID</span>
                <input
                  value={modelId}
                  onChange={(e) => setModelId(e.target.value)}
                  className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2.5 py-2 text-[12.5px] font-mono text-white"
                />
              </label>

              {kind === 'google_lyria' && (
                <div className="md:col-span-2 rounded-lg bg-sky-500/8 border border-sky-500/25 p-3 space-y-2">
                  <label className="block">
                    <span className="text-[11px] text-sky-200 font-medium">
                      {cs ? 'Předvolba modelu Google Lyria' : 'Google Lyria Model Preset'}
                    </span>
                    <select
                      value={LYRIA_MODEL_PRESETS.some((m) => m.id === modelId) ? modelId : 'custom'}
                      onChange={(e) => {
                        const preset = LYRIA_MODEL_PRESETS.find((m) => m.id === e.target.value);
                        if (preset) {
                          setModelId(preset.id);
                          setBaseUrl(preset.url);
                          if (preset.id === 'lyria-002' || preset.id === 'lyria-3-clip-preview') {
                            setMaxDurationOverride('');
                          }
                        }
                      }}
                      className="mt-1 w-full bg-[#090A0D] border border-white/[0.1] rounded-md px-2.5 py-1.5 text-[12px] text-white"
                    >
                      {LYRIA_MODEL_PRESETS.map((m) => (
                        <option key={m.id} value={m.id}>
                          {m.label[lang]}
                        </option>
                      ))}
                      {!LYRIA_MODEL_PRESETS.some((m) => m.id === modelId) && (
                        <option value="custom">{modelId || (cs ? 'Vlastní model' : 'Custom model')}</option>
                      )}
                    </select>
                  </label>
                  <p className="text-[11px] text-[#9AA3B2]">
                    {LYRIA_MODEL_PRESETS.find((m) => m.id === modelId)?.hint[lang] ||
                      (cs
                        ? 'Použijte svůj Gemini API klíč (placený tarif, v1beta).'
                        : 'Use your Gemini API key (paid tier, v1beta).')}
                  </p>
                </div>
              )}

              {kind !== 'localiosound_cloud' &&
                !(kind === 'google_lyria' && (isVertexLyriaConfig(modelId, baseUrl) || modelId.toLowerCase().includes('clip'))) && (
                  <label className="block">
                    <span className="text-[11px] text-[#9AA3B2]">
                      {cs
                        ? 'Max. délka skladby (s, volitelné 10–1800)'
                        : 'Max track duration (s, optional 10–1800)'}
                    </span>
                    <input
                      type="number"
                      min={10}
                      max={1800}
                      value={maxDurationOverride}
                      onChange={(e) => setMaxDurationOverride(e.target.value)}
                      placeholder={
                        kind === 'google_lyria'
                          ? modelId.toLowerCase().startsWith('lyria-3')
                            ? '180'
                            : '300'
                          : kind === 'local_cli' || kind === 'custom_http'
                            ? '1200'
                            : kind === 'fal_ai' || kind === 'replicate' || kind === 'suno_gateway'
                              ? '480'
                              : '600'
                      }
                      className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2.5 py-2 text-[12.5px] font-mono text-white"
                    />
                  </label>
                )}

              {kind === 'runpod_serverless' && (
                <label className="block">
                  <span className="text-[11px] text-[#9AA3B2]">RunPod Endpoint ID</span>
                  <input
                    value={endpointId}
                    onChange={(e) => setEndpointId(e.target.value)}
                    placeholder="abc123def456"
                    className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2.5 py-2 text-[12.5px] font-mono text-white"
                  />
                </label>
              )}

              <label className="block">
                <span className="text-[11px] text-[#9AA3B2]">
                  {kind === 'google_lyria' && !isVertexLyriaConfig(modelId, baseUrl)
                    ? cs
                      ? 'Gemini API Klíč (OS Keychain)'
                      : 'Gemini API Key (OS Keychain)'
                    : cs
                      ? 'API Klíč (OS Keychain)'
                      : 'API Key (OS Keychain)'}
                </span>
                <input
                  type="password"
                  value={apiKey}
                  onChange={(e) => setApiKey(e.target.value)}
                  placeholder="••••••••"
                  className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2.5 py-2 text-[12.5px] font-mono text-white"
                />
              </label>
            </div>

            {(kind === 'custom_http' || kind === 'comfyui_local' || kind === 'suno_gateway') && (
              <label className="block">
                <span className="text-[11px] text-[#9AA3B2]">
                  {kind === 'comfyui_local'
                    ? 'ComfyUI API Workflow JSON ({{prompt}}, {{bpm}}, {{duration_sec}}, {{seed}})'
                    : 'Custom HTTP Config JSON'}
                </span>
                <textarea
                  rows={5}
                  value={configJson}
                  onChange={(e) => setConfigJson(e.target.value)}
                  className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md p-2.5 text-[11.5px] font-mono text-[#D1D6E0]"
                />
              </label>
            )}

            <div className="flex items-center justify-end gap-2 pt-2 border-t border-white/[0.07]">
              <button
                type="button"
                onClick={() => setProviderModalOpen(false)}
                className="px-3.5 py-2 rounded-lg bg-white/[0.06] text-[12px] text-[#9AA3B2] hover:text-white"
              >
                {cs ? 'Zrušit' : 'Cancel'}
              </button>
              <button
                type="button"
                onClick={async () => {
                  try {
                    const mergedConfig =
                      kind !== 'localiosound_cloud' &&
                      !(kind === 'google_lyria' && (isVertexLyriaConfig(modelId, baseUrl) || modelId.toLowerCase().includes('clip')))
                        ? mergeMaxDurationIntoConfig(configJson, maxDurationOverride)
                        : configJson;
                    await onSaveProvider({
                      id: editingId ?? undefined,
                      kind,
                      name,
                      base_url: baseUrl || null,
                      model_id: modelId || null,
                      endpoint_id: endpointId || null,
                      config_json: mergedConfig,
                      api_key: apiKey || undefined,
                    });
                    setApiKey('');
                    setMaxDurationOverride('');
                    setEditingId(null);
                    setProviderModalOpen(false);
                    notify(cs ? `Poskytovatel '${name}' byl uložen.` : `Provider '${name}' saved.`);
                  } catch (e) {
                    notify(e instanceof Error ? e.message : String(e), 'error');
                  }
                }}
                className="px-4 py-2 rounded-lg bg-gradient-to-r from-[#FF5A36] to-[#FF8A3D] text-[12.5px] font-semibold text-white"
              >
                {editingId
                  ? cs ? 'Uložit změny' : 'Save changes'
                  : cs ? 'Uložit poskytovatele' : 'Save provider'}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* MODAL: Add Co-pilot LLM */}
      {llmModalOpen && (
        <div
          className="fixed inset-0 bg-black/65 backdrop-blur-[2px] flex items-center justify-center p-4 z-50"
          onClick={() => setLlmModalOpen(false)}
        >
          <div
            className="w-full max-w-lg rounded-2xl bg-[#111318] border border-white/[0.14] shadow-2xl p-5 space-y-4"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between">
              <h2 className="text-[15px] font-semibold text-white">
                {cs ? 'Přidat Co-pilot LLM' : 'Add Co-pilot LLM'}
              </h2>
              <button
                type="button"
                onClick={() => setLlmModalOpen(false)}
                className="p-1 rounded-md text-[#9AA3B2] hover:text-white hover:bg-white/[0.06]"
              >
                <X className="w-4 h-4" />
              </button>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <label className="block">
                <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Poskytovatel' : 'Provider'}</span>
                <select
                  value={llmKind}
                  onChange={(e) => selectLlmTemplate(e.target.value)}
                  className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2.5 py-2 text-[12px] text-white"
                >
                  {LLM_TEMPLATES.map((tpl) => (
                    <option key={tpl.kind} value={tpl.kind}>
                      {tpl.label}
                    </option>
                  ))}
                </select>
              </label>
              <label className="block">
                <span className="text-[11px] text-[#9AA3B2]">{cs ? 'Název' : 'Name'}</span>
                <input
                  value={llmName}
                  onChange={(e) => setLlmName(e.target.value)}
                  className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2.5 py-2 text-[12px] text-white"
                />
              </label>
              <label className="block sm:col-span-2">
                <span className="text-[11px] text-[#9AA3B2]">
                  {llmKind.startsWith('cli_')
                    ? cs
                      ? 'Vlastní cesta k binárce CLI (volitelné — detekuje se automaticky)'
                      : 'Custom CLI binary path (optional — auto-detected)'
                    : 'Base URL'}
                </span>
                <input
                  value={llmUrl}
                  onChange={(e) => setLlmUrl(e.target.value)}
                  placeholder={llmKind.startsWith('cli_') ? '/opt/homebrew/bin/claude' : 'https://...'}
                  className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2.5 py-2 text-[12px] font-mono text-white"
                />
              </label>
              <label className="block">
                <span className="text-[11px] text-[#9AA3B2]">Model</span>
                <input
                  value={llmModel}
                  onChange={(e) => setLlmModel(e.target.value)}
                  className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2.5 py-2 text-[12px] font-mono text-white"
                />
              </label>
              {!llmKind.startsWith('cli_') && (
                <label className="block">
                  <span className="text-[11px] text-[#9AA3B2]">
                    {cs ? 'API klíč (volitelné pro lokální)' : 'API key (optional for local)'}
                  </span>
                  <input
                    type="password"
                    value={llmKey}
                    onChange={(e) => setLlmKey(e.target.value)}
                    placeholder="••••••••"
                    className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2.5 py-2 text-[12px] font-mono text-white"
                  />
                </label>
              )}
            </div>

            <div className="flex justify-end gap-2 pt-2 border-t border-white/[0.07]">
              <button
                type="button"
                onClick={() => setLlmModalOpen(false)}
                className="px-3.5 py-2 rounded-lg bg-white/[0.06] text-[12px] text-[#9AA3B2] hover:text-white"
              >
                {cs ? 'Zrušit' : 'Cancel'}
              </button>
              <button
                type="button"
                onClick={async () => {
                  try {
                    await onSaveLlm({
                      kind: llmKind,
                      name: llmName,
                      base_url: llmUrl,
                      model_id: llmModel,
                      api_key: llmKey || undefined,
                      is_default: true,
                    });
                    setLlmKey('');
                    setLlmModalOpen(false);
                    notify(cs ? `LLM '${llmName}' uloženo.` : `LLM '${llmName}' saved.`);
                  } catch (e) {
                    notify(e instanceof Error ? e.message : String(e), 'error');
                  }
                }}
                className="px-4 py-2 rounded-lg bg-gradient-to-r from-[#FF5A36] to-[#FF8A3D] text-[12.5px] font-semibold text-white"
              >
                {cs ? 'Uložit LLM' : 'Save LLM'}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* MODAL: Blueprint JSON Import / Export */}
      {blueprintModalOpen && (
        <div
          className="fixed inset-0 bg-black/65 backdrop-blur-[2px] flex items-center justify-center p-4 z-50"
          onClick={() => setBlueprintModalOpen(false)}
        >
          <div
            className="w-full max-w-lg rounded-2xl bg-[#111318] border border-white/[0.14] shadow-2xl p-5 space-y-3"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between">
              <h2 className="text-[14px] font-semibold text-white flex items-center gap-2">
                <Upload className="w-4 h-4 text-[#FF8A3D]" />
                {cs
                  ? 'Provider Blueprint JSON (bez tajných klíčů)'
                  : 'Provider Blueprint JSON (secret-free)'}
              </h2>
              <button
                type="button"
                onClick={() => setBlueprintModalOpen(false)}
                className="p-1 rounded-md text-[#9AA3B2] hover:text-white"
              >
                <X className="w-4 h-4" />
              </button>
            </div>
            <textarea
              rows={7}
              value={blueprintText}
              onChange={(e) => setBlueprintText(e.target.value)}
              placeholder='{"schema_version":1,"kind":"custom_http",...}'
              className="w-full bg-[#090A0D] border border-white/[0.08] rounded-lg p-3 text-[11.5px] font-mono text-[#D1D6E0]"
            />
            <div className="flex justify-end gap-2">
              <button
                type="button"
                onClick={() => setBlueprintModalOpen(false)}
                className="px-3 py-1.5 rounded-lg bg-white/[0.06] text-[12px] text-[#9AA3B2] hover:text-white"
              >
                {cs ? 'Zavřít' : 'Close'}
              </button>
              <button
                type="button"
                disabled={!blueprintText.trim()}
                onClick={async () => {
                  try {
                    await onImportBlueprint(blueprintText);
                    setBlueprintModalOpen(false);
                    notify(
                      cs
                        ? 'Blueprint byl úspěšně naimportován (v režimu private_library_only).'
                        : 'Blueprint imported successfully (private_library_only mode).',
                    );
                  } catch (e) {
                    notify(e instanceof Error ? e.message : String(e), 'error');
                  }
                }}
                className="px-3.5 py-1.5 rounded-lg bg-gradient-to-r from-[#FF5A36] to-[#FF8A3D] disabled:opacity-40 text-[12px] font-semibold text-white"
              >
                {cs ? 'Importovat Blueprint' : 'Import Blueprint'}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
