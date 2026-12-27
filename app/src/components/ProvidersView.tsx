import React, { useState } from 'react';
import { CheckCircle2, Coins, Cpu, Download, ExternalLink, KeyRound, Pencil, Plus, RefreshCw, Trash2, Upload, XCircle } from 'lucide-react';
import type { ConnectionTestResult, LlmView, ProviderCreditsInfo, ProviderKind, ProviderView } from '../types';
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
    // ignore invalid JSON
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
  { kind: 'ollama', label: 'Ollama (Local)', defaultUrl: 'http://127.0.0.1:11434', defaultModel: 'qwen2.5:7b' },
  { kind: 'lm_studio', label: 'LM Studio (Local)', defaultUrl: 'http://127.0.0.1:1234', defaultModel: 'local-model' },
  { kind: 'openai', label: 'OpenAI', defaultUrl: 'https://api.openai.com', defaultModel: 'gpt-4.1-mini' },
  { kind: 'anthropic', label: 'Anthropic', defaultUrl: 'https://api.anthropic.com', defaultModel: 'claude-3-5-sonnet-latest' },
  { kind: 'google_gemini', label: 'Google Gemini', defaultUrl: 'https://generativelanguage.googleapis.com', defaultModel: 'gemini-2.5-flash' },
  { kind: 'openai_compatible', label: 'OpenAI-compatible', defaultUrl: 'https://api.openai.com', defaultModel: 'gpt-4.1-mini' },
];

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
}) => {
  const [testResults, setTestResults] = useState<Record<string, ConnectionTestResult>>({});
  const [editingId, setEditingId] = useState<string | null>(null);
  const [kind, setKind] = useState<ProviderKind>('runpod_serverless');
  const [name, setName] = useState(lang === 'cs' ? 'Můj RunPod ACE-Step' : 'My RunPod ACE-Step');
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

  return (
    <div className="flex-1 overflow-y-auto p-6 space-y-6 max-w-5xl">
      <header>
        <h1 className="text-[22px] font-bold text-white font-display flex items-center gap-2">
          <Cpu className="w-5 h-5 text-[#FF5A36]" />
          {lang === 'cs' ? 'AI Engine Hub — Poskytovatelé & Co-pilot' : 'AI Engine Hub — Providers & Co-pilot'}
        </h1>
        <p className="text-[13px] text-[#9AA3B2] mt-1">
          {lang === 'cs'
            ? 'Všechny API klíče se ukládají výhradně do zabezpečeného OS Keychainu (macOS Keychain / Windows Credential Manager / Linux Secret Service) a nikdy neopouští počítač směrem na LocalioSound.'
            : 'All API keys are stored exclusively in your native OS keychain (macOS Keychain / Windows Credential Manager / Linux Secret Service) and never sent to LocalioSound servers.'}
        </p>
      </header>

      {msg && (
        <div
          className={`px-3.5 py-2 rounded-lg border text-[12.5px] ${
            msgType === 'error'
              ? 'bg-rose-500/12 border-rose-500/30 text-rose-300'
              : 'bg-[#FF5A36]/12 border-[#FF5A36]/30 text-[#FF8A3D]'
          }`}
        >
          {msg}
        </div>
      )}

      {/* Configured Music Providers */}
      <section className="space-y-3">
        <h2 className="text-[12px] font-semibold uppercase tracking-wider text-[#687283]">
          {lang === 'cs' ? 'Připojené hudební enginy' : 'Connected Music Engines'}
        </h2>
        <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
          {providers.map((p) => {
            const tr = testResults[p.id];
            return (
              <div
                key={p.id}
                className="bg-[#111318] border border-white/[0.08] rounded-xl p-4 space-y-2.5"
              >
                <div className="flex items-start justify-between gap-2">
                  <div>
                    <div className="flex items-center gap-1.5 flex-wrap">
                      <span className="text-[14px] font-semibold text-white">{p.name}</span>
                      {['fal_ai', 'replicate', 'elevenlabs_music', 'suno_gateway'].includes(p.kind) && (
                        <span className="text-[9.5px] font-mono px-1.5 py-0.5 rounded bg-amber-500/15 text-amber-300 border border-amber-500/30">
                          Experimental
                        </span>
                      )}
                      {p.kind === 'google_lyria' && (
                        isVertexLyriaConfig(p.model_id || '', p.base_url || '') ? (
                          <span className="text-[9.5px] font-mono px-1.5 py-0.5 rounded bg-amber-500/15 text-amber-300 border border-amber-500/30">
                            Vertex legacy
                          </span>
                        ) : (
                          <span className="text-[9.5px] font-mono px-1.5 py-0.5 rounded bg-sky-500/15 text-sky-300 border border-sky-500/30">
                            Gemini v1beta
                          </span>
                        )
                      )}
                    </div>
                    <div className="text-[11px] font-mono text-[#687283]">
                      {p.kind} · {p.model_id || '—'} · {p.capabilities.min_duration_sec}–{p.capabilities.max_duration_sec}s
                    </div>
                  </div>
                  <span
                    className={`text-[10px] font-mono px-1.5 py-0.5 rounded ${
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

                <div className="flex items-center justify-between text-[11.5px] text-[#9AA3B2]">
                  <span className="flex items-center gap-1.5 font-mono">
                    <KeyRound className="w-3.5 h-3.5" />
                    {p.secret_status.configured
                      ? `Keychain ${p.secret_status.masked_tail}`
                      : lang === 'cs'
                        ? 'Bez klíče'
                        : 'No key'}
                  </span>
                  <div className="flex items-center gap-1.5">
                    <button
                      type="button"
                      onClick={() => {
                        setEditingId(p.id);
                        setKind(p.kind);
                        setName(p.name);
                        setBaseUrl(p.base_url || '');
                        setModelId(p.model_id || '');
                        setEndpointId(p.endpoint_id || '');
                        setConfigJson(p.config_json || '{}');
                        setMaxDurationOverride(readMaxDurationOverride(p.config_json || '{}'));
                        setApiKey('');
                        setMsg(lang === 'cs' ? `Upravujete: ${p.name}` : `Editing: ${p.name}`);
                      }}
                      className="p-1 rounded bg-white/[0.05] hover:bg-white/[0.1] text-[#9AA3B2]"
                      title={lang === 'cs' ? 'Upravit' : 'Edit'}
                    >
                      <Pencil className="w-3.5 h-3.5" />
                    </button>
                    {p.secret_status.configured && (
                      <button
                        type="button"
                        onClick={async () => {
                          try {
                            await onDeleteProviderSecret(p.id);
                            notify(lang === 'cs' ? 'API klíč byl smazán z Keychainu.' : 'API key deleted from Keychain.');
                          } catch (e) {
                            notify(e instanceof Error ? e.message : String(e), 'error');
                          }
                        }}
                        className="px-1.5 py-1 rounded bg-amber-500/10 hover:bg-amber-500/20 text-[10.5px] text-amber-300"
                        title={lang === 'cs' ? 'Smazat API klíč' : 'Delete API key'}
                      >
                        {lang === 'cs' ? 'Smazat klíč' : 'Drop key'}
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
                      className="px-2 py-1 rounded bg-white/[0.06] hover:bg-white/[0.1] text-[11px] text-white"
                    >
                      Test
                    </button>
                    <button
                      type="button"
                      onClick={async () => {
                        try {
                          const json = await onExportBlueprint(p.id);
                          setBlueprintText(json);
                          notify(lang === 'cs' ? 'Blueprint JSON zobrazen níže (bez tajných klíčů).' : 'Blueprint JSON shown below (secrets excluded).');
                        } catch (e) {
                          notify(e instanceof Error ? e.message : String(e), 'error');
                        }
                      }}
                      className="p-1 rounded bg-white/[0.05] hover:bg-white/[0.1] text-[#9AA3B2]"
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
                            notify(lang === 'cs' ? `Poskytovatel '${p.name}' odstraněn.` : `Provider '${p.name}' removed.`);
                          } catch (e) {
                            notify(e instanceof Error ? e.message : String(e), 'error');
                          }
                        }}
                        className="p-1 rounded bg-rose-500/10 hover:bg-rose-500/20 text-rose-300"
                        title="Remove"
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    )}
                  </div>
                </div>

                {tr && (
                  <div className={`text-[11px] font-mono flex items-center gap-1.5 ${tr.ok ? 'text-emerald-400' : 'text-rose-400'}`}>
                    {tr.ok ? <CheckCircle2 className="w-3.5 h-3.5" /> : <XCircle className="w-3.5 h-3.5" />}
                    <span>
                      {tr.message} ({tr.latency_ms} ms)
                    </span>
                  </div>
                )}

                {(() => {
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
                    <div className="pt-2 border-t border-white/[0.06] flex items-center justify-between gap-2 flex-wrap">
                      <div className="text-[11px] text-[#9AA3B2] min-w-0 flex-1">
                        {cred ? (
                          <span className="flex items-center gap-1.5 flex-wrap">
                            <Coins className={`w-3.5 h-3.5 shrink-0 ${cred.status === 'error' ? 'text-rose-400' : cred.badge_text ? 'text-emerald-400' : 'text-[#687283]'}`} />
                            <span className={cred.status === 'error' ? 'text-rose-300' : cred.badge_text ? 'text-emerald-300 font-mono' : ''}>
                              {cred.badge_text ||
                                (cred.status === 'not_configured'
                                  ? lang === 'cs'
                                    ? 'Pro zobrazení kreditů připojte účet / API klíč.'
                                    : 'Connect account / API key to view credits.'
                                  : cred.status === 'unsupported'
                                    ? lang === 'cs'
                                      ? 'API klíč nevrací zůstatek — použijte Billing.'
                                      : 'API key does not expose balance — see Billing.'
                                    : cred.status === 'ok'
                                      ? lang === 'cs'
                                        ? 'Lokální běh zdarma — bez kreditů.'
                                        : 'Local free run — no credits used.'
                                      : cred.message)}
                            </span>
                            <span className="text-[10.5px] font-mono text-[#687283]">
                              · {cred.local_take_count} takes ({Math.round(cred.local_total_sec / 60)}m)
                            </span>
                          </span>
                        ) : (
                          <span className="text-[10.5px] text-[#687283]">
                            {lang === 'cs' ? 'Kredity a lokální využití' : 'Credits & local usage'}
                          </span>
                        )}
                      </div>
                      <div className="flex items-center gap-1.5 shrink-0">
                        {onFetchCredits && (
                          <button
                            type="button"
                            disabled={loading}
                            onClick={() => void onFetchCredits(p.id)}
                            className="flex items-center gap-1 px-2 py-1 rounded bg-white/[0.05] hover:bg-white/[0.1] disabled:opacity-40 text-[10.5px] text-white"
                          >
                            <RefreshCw className={`w-3 h-3 ${loading ? 'animate-spin' : ''}`} />
                            {lang === 'cs' ? 'Kredity' : 'Credits'}
                          </button>
                        )}
                        {billingUrl && onOpenExternalUrl && (
                          <button
                            type="button"
                            onClick={() => onOpenExternalUrl(billingUrl)}
                            className="flex items-center gap-1 px-2 py-1 rounded bg-white/[0.05] hover:bg-white/[0.1] text-[10.5px] text-[#9AA3B2] hover:text-white"
                          >
                            Billing
                            <ExternalLink className="w-2.5 h-2.5" />
                          </button>
                        )}
                      </div>
                    </div>
                  );
                })()}
              </div>
            );
          })}
        </div>
      </section>

      {/* Add New Provider Form */}
      <section className="bg-[#111318] border border-white/[0.08] rounded-xl p-5 space-y-3">
        <h2 className="text-[14px] font-semibold text-white flex items-center gap-2">
          <Plus className="w-4 h-4 text-[#FF5A36]" />
          {lang === 'cs' ? 'Připojit externí nebo lokální AI' : 'Add External or Local AI'}
        </h2>

        <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
          <label className="block">
            <span className="text-[11px] text-[#9AA3B2]">{lang === 'cs' ? 'Typ poskytovatele' : 'Provider type'}</span>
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
            <span className="text-[11px] text-[#9AA3B2]">{lang === 'cs' ? 'Název' : 'Name'}</span>
            <input
              value={name}
              onChange={(e) => setName(e.target.value)}
              className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md px-2.5 py-2 text-[12.5px] text-white"
            />
          </label>
          <label className="block">
            <span className="text-[11px] text-[#9AA3B2]">{lang === 'cs' ? 'Base URL / Cesta ke skriptu' : 'Base URL / Script path'}</span>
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
                  {lang === 'cs' ? 'Předvolba modelu Google Lyria' : 'Google Lyria Model Preset'}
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
                    <option value="custom">{modelId || (lang === 'cs' ? 'Vlastní model' : 'Custom model')}</option>
                  )}
                </select>
              </label>
              <p className="text-[11px] text-[#9AA3B2]">
                {(LYRIA_MODEL_PRESETS.find((m) => m.id === modelId)?.hint[lang]) ||
                  (lang === 'cs'
                    ? 'Použijte svůj Gemini API klíč (placený tarif, v1beta).'
                    : 'Use your Gemini API key (paid tier, v1beta).')}
              </p>
            </div>
          )}
          {kind !== 'localiosound_cloud' &&
            !(kind === 'google_lyria' && (isVertexLyriaConfig(modelId, baseUrl) || modelId.toLowerCase().includes('clip'))) && (
              <label className="block">
                <span className="text-[11px] text-[#9AA3B2]">
                  {lang === 'cs'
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
                ? lang === 'cs'
                  ? 'Gemini API Klíč (uloží se do OS Keychainu)'
                  : 'Gemini API Key (stored in OS Keychain)'
                : lang === 'cs'
                  ? 'API Klíč (uloží se do OS Keychainu)'
                  : 'API Key (stored in OS Keychain)'}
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
              {kind === 'comfyui_local' ? 'ComfyUI API Workflow JSON ({{prompt}}, {{bpm}}, {{duration_sec}}, {{seed}})' : 'Custom HTTP Config JSON'}
            </span>
            <textarea
              rows={5}
              value={configJson}
              onChange={(e) => setConfigJson(e.target.value)}
              className="mt-1 w-full bg-[#090A0D] border border-white/[0.08] rounded-md p-2.5 text-[11.5px] font-mono text-[#D1D6E0]"
            />
          </label>
        )}

        <div className="flex items-center gap-2">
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
                notify(lang === 'cs' ? `Poskytovatel '${name}' byl uložen.` : `Provider '${name}' saved.`);
              } catch (e) {
                notify(e instanceof Error ? e.message : String(e), 'error');
              }
            }}
            className="px-4 py-2 rounded-lg bg-gradient-to-r from-[#FF5A36] to-[#FF8A3D] text-[12.5px] font-semibold text-white"
          >
            {editingId
              ? lang === 'cs' ? 'Uložit změny' : 'Save changes'
              : lang === 'cs' ? 'Uložit poskytovatele' : 'Save provider'}
          </button>
          {editingId && (
            <button
              type="button"
              onClick={() => {
                setEditingId(null);
                setApiKey('');
              }}
              className="px-3 py-2 rounded-lg bg-white/[0.06] text-[12px] text-[#9AA3B2] hover:text-white"
            >
              {lang === 'cs' ? 'Zrušit úpravu' : 'Cancel edit'}
            </button>
          )}
        </div>
      </section>

      {/* Blueprint Import / Export */}
      <section className="bg-[#111318] border border-white/[0.08] rounded-xl p-5 space-y-2.5">
        <h2 className="text-[13.5px] font-semibold text-white flex items-center gap-2">
          <Upload className="w-4 h-4 text-[#FF8A3D]" />{' '}
          {lang === 'cs'
            ? 'Provider Blueprint JSON (import/export bez klíčů)'
            : 'Provider Blueprint JSON (secret-free import/export)'}
        </h2>
        <textarea
          rows={4}
          value={blueprintText}
          onChange={(e) => setBlueprintText(e.target.value)}
          placeholder='{"schema_version":1,"kind":"custom_http",...}'
          className="w-full bg-[#090A0D] border border-white/[0.08] rounded-md p-2.5 text-[11.5px] font-mono text-[#D1D6E0]"
        />
        <button
          type="button"
          disabled={!blueprintText.trim()}
          onClick={async () => {
            try {
              await onImportBlueprint(blueprintText);
              notify(
                lang === 'cs'
                  ? 'Blueprint byl úspěšně naimportován (v režimu private_library_only).'
                  : 'Blueprint imported successfully (private_library_only mode).',
              );
            } catch (e) {
              notify(e instanceof Error ? e.message : String(e), 'error');
            }
          }}
          className="px-3.5 py-1.5 rounded-md bg-white/[0.07] hover:bg-white/[0.12] disabled:opacity-40 text-[12px] text-white"
        >
          {lang === 'cs' ? 'Importovat Blueprint' : 'Import Blueprint'}
        </button>
      </section>

      {/* LLM Co-pilot Section */}
      <section className="bg-[#111318] border border-white/[0.08] rounded-xl p-5 space-y-3">
        <h2 className="text-[14px] font-semibold text-white">
          {lang === 'cs' ? 'Pomocná textová AI (Co-pilot pro prompty, texty & metadata)' : 'Helper Text AI (Co-pilot)'}
        </h2>
        <div className="space-y-2">
          {llms.map((l) => (
            <div
              key={l.id}
              className="flex items-center justify-between px-3 py-2 rounded-lg bg-[#090A0D] border border-white/[0.06]"
            >
              <div>
                <div className="text-[13px] font-medium text-white flex items-center gap-1.5">
                  <span>{l.name}</span>
                  {l.is_default && (
                    <span className="text-[9.5px] font-mono px-1.5 py-0.5 rounded bg-emerald-500/15 text-emerald-300">
                      Default
                    </span>
                  )}
                </div>
                <div className="text-[11px] font-mono text-[#687283]">
                  {l.kind} · {l.model_id} · {l.base_url}
                </div>
              </div>
              <div className="flex items-center gap-2">
                {testResults[l.id] && (
                  <span className={`text-[11px] font-mono ${testResults[l.id].ok ? 'text-emerald-400' : 'text-rose-400'}`}>
                    {testResults[l.id].message}
                  </span>
                )}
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
                        notify(lang === 'cs' ? `Výchozí LLM: ${l.name}` : `Default LLM: ${l.name}`);
                      } catch (e) {
                        notify(e instanceof Error ? e.message : String(e), 'error');
                      }
                    }}
                    className="px-2 py-1 rounded bg-white/[0.06] hover:bg-white/[0.12] text-[11px] text-[#C4CBD6]"
                  >
                    {lang === 'cs' ? 'Výchozí' : 'Set default'}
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
                  className="px-2 py-1 rounded bg-white/[0.06] text-[11px] text-white"
                >
                  Test
                </button>
                <button
                  type="button"
                  onClick={async () => {
                    try {
                      await onDeleteLlm(l.id);
                      notify(lang === 'cs' ? `LLM '${l.name}' odstraněno.` : `LLM '${l.name}' removed.`);
                    } catch (e) {
                      notify(e instanceof Error ? e.message : String(e), 'error');
                    }
                  }}
                  className="p-1 rounded bg-rose-500/10 text-rose-300"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                </button>
              </div>
            </div>
          ))}
        </div>

        <div className="grid grid-cols-1 md:grid-cols-4 gap-2 pt-2 border-t border-white/[0.06]">
          <select value={llmKind} onChange={(e) => selectLlmTemplate(e.target.value)} className="bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1.5 text-[12px] text-white">
            {LLM_TEMPLATES.map((tpl) => (
              <option key={tpl.kind} value={tpl.kind}>
                {tpl.label}
              </option>
            ))}
          </select>
          <input value={llmName} onChange={(e) => setLlmName(e.target.value)} placeholder={lang === 'cs' ? 'Název' : 'Name'} className="bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1.5 text-[12px] text-white" />
          <input value={llmUrl} onChange={(e) => setLlmUrl(e.target.value)} placeholder="Base URL" className="bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1.5 text-[12px] font-mono text-white" />
          <input value={llmModel} onChange={(e) => setLlmModel(e.target.value)} placeholder="Model" className="bg-[#090A0D] border border-white/[0.08] rounded px-2 py-1.5 text-[12px] font-mono text-white" />
        </div>
        <div className="flex gap-2">
          <input
            type="password"
            value={llmKey}
            onChange={(e) => setLlmKey(e.target.value)}
            placeholder={lang === 'cs' ? 'API klíč (volitelné pro lokální)' : 'API key (optional for local)'}
            className="flex-1 bg-[#090A0D] border border-white/[0.08] rounded px-2.5 py-1.5 text-[12px] font-mono text-white"
          />
          <button
            type="button"
            onClick={async () => {
              try {
                await onSaveLlm({ kind: llmKind, name: llmName, base_url: llmUrl, model_id: llmModel, api_key: llmKey || undefined, is_default: true });
                setLlmKey('');
                notify(lang === 'cs' ? `LLM '${llmName}' uloženo.` : `LLM '${llmName}' saved.`);
              } catch (e) {
                notify(e instanceof Error ? e.message : String(e), 'error');
              }
            }}
            className="px-3.5 py-1.5 rounded bg-white/[0.08] hover:bg-white/[0.14] text-[12px] font-medium text-white"
          >
            {lang === 'cs' ? 'Přidat LLM' : 'Add LLM'}
          </button>
        </div>
      </section>
    </div>
  );
};
