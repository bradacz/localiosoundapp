import React, { useEffect, useRef, useState } from 'react';
import {
  Bot,
  CheckCircle2,
  Loader2,
  Play,
  Send,
  Settings2,
  Sparkles,
  Terminal,
  Trash2,
  X,
} from 'lucide-react';
import { desktopApi } from '../lib/ipc';
import type {
  LlmView,
  ProducerActionExecutionResult,
  ProducerActionProposal,
  ProducerChatTurn,
} from '../types';
import type { Lang } from '../i18n/strings';

interface ChatBubble {
  id: string;
  role: 'user' | 'assistant';
  content: string;
  llmName?: string;
  llmKind?: string;
  proposals?: ProducerActionProposal[];
  executedIds?: Record<string, { ok: boolean; msg: string }>;
}

interface ProducerAgentDrawerProps {
  lang: Lang;
  open: boolean;
  onClose: () => void;
  llms: LlmView[];
  activeSection: string;
  activeSessionId: string | null;
  activeSessionTitle: string | null;
  activeSpeechProjectId: string | null;
  activeSpeechProjectTitle: string | null;
  voiceCount: number;
  onOpenProvidersLlm: () => void;
  onActionExecuted: (res: ProducerActionExecutionResult) => Promise<void> | void;
  onToast: (msg: string) => void;
}

export const ProducerAgentDrawer: React.FC<ProducerAgentDrawerProps> = ({
  lang,
  open,
  onClose,
  llms,
  activeSection,
  activeSessionId,
  activeSessionTitle,
  activeSpeechProjectId,
  activeSpeechProjectTitle,
  voiceCount,
  onOpenProvidersLlm,
  onActionExecuted,
  onToast,
}) => {
  const cs = lang === 'cs';
  const [selectedLlmId, setSelectedLlmId] = useState<string>('');
  const [messages, setMessages] = useState<ChatBubble[]>([]);
  const [input, setInput] = useState('');
  const [sending, setSending] = useState(false);
  const [runningActionId, setRunningActionId] = useState<string | null>(null);
  const scrollRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (llms.length === 0) {
      setSelectedLlmId('');
      return;
    }
    if (!selectedLlmId || !llms.some((l) => l.id === selectedLlmId)) {
      const def = llms.find((l) => l.is_default && l.enabled) ?? llms.find((l) => l.enabled) ?? llms[0];
      setSelectedLlmId(def?.id ?? '');
    }
  }, [llms, selectedLlmId]);

  useEffect(() => {
    if (scrollRef.current) {
      scrollRef.current.scrollTop = scrollRef.current.scrollHeight;
    }
  }, [messages, sending]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [open, onClose]);

  if (!open) return null;

  const activeLlm = llms.find((l) => l.id === selectedLlmId) ?? null;
  const isCli = Boolean(activeLlm?.kind.startsWith('cli_'));
  const isVoiceContext = activeSection === 'voice';

  const quickPrompts = isVoiceContext
    ? cs
      ? [
          'Zkontroluj aktivní audioknihu a navrhni Auto-Cast postav',
          'Navrhni pravidla výslovnosti pro technické zkratky v angličtině',
          'Připrav export aktivní audioknihy pro Google Colab GPU',
          'Vytvoř nový anglický audiobook projekt a přidej úvodní větu',
        ]
      : [
          'Review active audiobook and propose Auto-Cast for characters',
          'Suggest pronunciation dictionary rules for tech acronyms',
          'Prepare Google Colab GPU batch export for active audiobook',
          'Create a new English audiobook project with an opening line',
        ]
    : cs
      ? [
          'Navrhni ucelené Style DNA pro temný filmový thriller (95–108 BPM)',
          'Napiš profesionální hudební prompt pro 30s produktové intro bez vokálů',
          'Zhodnoť moje poslední nahrávky v projektu a navrhni další krok',
          'Vytvoř krátký voiceover text k aktuálnímu hudebnímu projektu',
        ]
      : [
          'Design a cohesive Style DNA for a dark cinematic thriller (95–108 BPM)',
          'Draft a crisp 30s instrumental product-launch music prompt',
          'Review my active session takes and suggest the next creative move',
          'Write a short English voiceover script matching this music session',
        ];

  const handleSend = async (overrideText?: string) => {
    const text = (overrideText ?? input).trim();
    if (!text || sending) return;
    if (!activeLlm) {
      onToast(
        cs
          ? 'Nejdřív připojte CLI Agenta (Antigravity, Gemini, Claude Code, Codex) nebo LLM v AI Engine Hub.'
          : 'Connect a CLI Agent (Antigravity, Gemini, Claude Code, Codex) or LLM in AI Engine Hub first.',
      );
      return;
    }

    const userBubble: ChatBubble = {
      id: `u_${Date.now()}`,
      role: 'user',
      content: text,
    };
    const nextHistory: ProducerChatTurn[] = [
      ...messages.map((m) => ({ role: m.role, content: m.content })),
    ];
    setMessages((prev) => [...prev, userBubble]);
    if (!overrideText) setInput('');
    setSending(true);

    try {
      const resp = await desktopApi.producerAgentChat({
        message: text,
        history: nextHistory,
        llm_id: activeLlm.id,
        active_section: activeSection,
        active_session_id: activeSessionId,
        active_speech_project_id: activeSpeechProjectId,
        lang,
      });
      setMessages((prev) => [
        ...prev,
        {
          id: `a_${Date.now()}`,
          role: 'assistant',
          content: resp.reply,
          llmName: resp.llm_name,
          llmKind: resp.llm_kind,
          proposals: resp.proposed_actions,
          executedIds: {},
        },
      ]);
    } catch (e) {
      const errMsg = e instanceof Error ? e.message : String(e);
      setMessages((prev) => [
        ...prev,
        {
          id: `err_${Date.now()}`,
          role: 'assistant',
          content: `⚠️ ${errMsg}`,
          llmName: activeLlm.name,
          llmKind: activeLlm.kind,
        },
      ]);
    } finally {
      setSending(false);
    }
  };

  const handleRunProposal = async (bubbleId: string, prop: ProducerActionProposal) => {
    setRunningActionId(prop.id);
    try {
      const res = await desktopApi.executeProducerAction({
        action: prop.action,
        payload: prop.payload,
        llm_id: activeLlm?.id ?? null,
      });
      setMessages((prev) =>
        prev.map((m) =>
          m.id === bubbleId
            ? {
                ...m,
                executedIds: {
                  ...(m.executedIds ?? {}),
                  [prop.id]: { ok: res.ok, msg: res.message },
                },
              }
            : m,
        ),
      );
      await onActionExecuted(res);
      onToast(res.message);
    } catch (e) {
      const errMsg = e instanceof Error ? e.message : String(e);
      setMessages((prev) =>
        prev.map((m) =>
          m.id === bubbleId
            ? {
                ...m,
                executedIds: {
                  ...(m.executedIds ?? {}),
                  [prop.id]: { ok: false, msg: errMsg },
                },
              }
            : m,
        ),
      );
      onToast(errMsg);
    } finally {
      setRunningActionId(null);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex justify-end bg-black/45 backdrop-blur-[1.5px]" onClick={onClose}>
      <aside
        className="w-full max-w-[420px] h-full bg-[#0D0F14] border-l border-white/[0.1] shadow-2xl flex flex-col"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="shrink-0 px-4 py-3 border-b border-white/[0.08] flex items-center justify-between gap-2">
          <div className="flex items-center gap-2 min-w-0">
            <div className="w-7 h-7 rounded-lg bg-gradient-to-br from-[#FF5A36] to-teal-500 flex items-center justify-center text-white shrink-0">
              <Bot className="w-4 h-4" />
            </div>
            <div className="min-w-0">
              <div className="text-[13.5px] font-semibold text-white truncate">
                {cs ? 'AI Producent (Studio Agent)' : 'AI Producer Agent'}
              </div>
              <div className="text-[10.5px] text-[#9AA3B2] truncate">
                {isCli
                  ? cs
                    ? 'Lokální CLI předplatné · 0 API nákladů'
                    : 'Local CLI Subscription · Zero API fees'
                  : cs
                    ? 'Kontextový asistent hudby & hlasu'
                    : 'Context-aware Music & Voice Co-pilot'}
              </div>
            </div>
          </div>
          <div className="flex items-center gap-1">
            {messages.length > 0 && (
              <button
                type="button"
                onClick={() => setMessages([])}
                title={cs ? 'Vymazat chat' : 'Clear chat'}
                className="p-1.5 rounded-md text-[#9AA3B2] hover:text-white hover:bg-white/[0.06]"
              >
                <Trash2 className="w-3.5 h-3.5" />
              </button>
            )}
            <button
              type="button"
              onClick={onClose}
              className="p-1.5 rounded-md text-[#9AA3B2] hover:text-white hover:bg-white/[0.06]"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        {/* Agent Engine Selector + Live Context Pill */}
        <div className="shrink-0 px-4 py-2.5 border-b border-white/[0.06] bg-[#111318]/70 space-y-2">
          <div className="flex items-center gap-2">
            {llms.length > 0 ? (
              <div className="flex-1 flex items-center gap-1.5 bg-[#090A0D] border border-white/[0.08] rounded-lg px-2.5 py-1.5">
                {isCli ? (
                  <Terminal className="w-3.5 h-3.5 text-teal-400 shrink-0" />
                ) : (
                  <Sparkles className="w-3.5 h-3.5 text-[#FF8A3D] shrink-0" />
                )}
                <select
                  value={selectedLlmId}
                  onChange={(e) => setSelectedLlmId(e.target.value)}
                  className="flex-1 bg-transparent text-[12px] text-white focus:outline-none min-w-0"
                >
                  {llms.map((l) => (
                    <option key={l.id} value={l.id} className="bg-[#111318] text-white">
                      {l.name} ({l.kind.startsWith('cli_') ? 'CLI' : l.kind})
                    </option>
                  ))}
                </select>
              </div>
            ) : (
              <button
                type="button"
                onClick={() => {
                  onClose();
                  onOpenProvidersLlm();
                }}
                className="flex-1 flex items-center justify-center gap-1.5 px-3 py-1.5 rounded-lg bg-teal-500/15 border border-teal-500/35 text-[12px] font-medium text-teal-300 hover:bg-teal-500/25"
              >
                <Terminal className="w-3.5 h-3.5" />
                <span>
                  {cs
                    ? 'Připojit Antigravity / Claude / Codex CLI'
                    : 'Connect Antigravity / Claude / Codex CLI'}
                </span>
              </button>
            )}
            <button
              type="button"
              onClick={() => {
                onClose();
                onOpenProvidersLlm();
              }}
              title={cs ? 'Nastavení CLI Agentů a LLM' : 'Configure CLI Agents & LLMs'}
              className="p-1.5 rounded-lg bg-white/[0.05] hover:bg-white/[0.1] text-[#9AA3B2] hover:text-white"
            >
              <Settings2 className="w-3.5 h-3.5" />
            </button>
          </div>

          <div className="flex items-center gap-1.5 flex-wrap text-[10.5px] font-mono text-[#9AA3B2]">
            <span className="px-1.5 py-0.5 rounded bg-white/[0.05] text-[#D1D6E0]">
              {activeSessionTitle ? `♪ ${activeSessionTitle}` : cs ? 'Bez projektu' : 'No Session'}
            </span>
            <span className="px-1.5 py-0.5 rounded bg-teal-500/10 text-teal-300">
              🎙 {voiceCount} {cs ? 'hlasů' : 'voices'}
            </span>
            {activeSpeechProjectTitle && (
              <span className="px-1.5 py-0.5 rounded bg-white/[0.05] text-[#D1D6E0] truncate max-w-[160px]">
                📖 {activeSpeechProjectTitle}
              </span>
            )}
          </div>
        </div>

        {/* Conversation Feed */}
        <div ref={scrollRef} className="flex-1 overflow-y-auto px-4 py-4 space-y-3">
          {messages.length === 0 ? (
            <div className="space-y-4 py-4">
              <div className="rounded-xl bg-[#111318] border border-white/[0.07] p-4 space-y-1.5">
                <div className="text-[13px] font-semibold text-white">
                  {cs ? 'Váš AI producent vidí aktuální projekt' : 'Your AI Producer sees the active Studio state'}
                </div>
                <p className="text-[12px] text-[#9AA3B2] leading-relaxed">
                  {cs
                    ? 'Navrhne Style DNA, napíše prompty, spustí Auto-Cast audioknihy nebo vyexportuje Google Colab notebook. Akce ve Studiu se nikdy nespustí bez vašeho kliknutí.'
                    : 'Drafts Style DNA, music prompts, runs Audiobook Auto-Cast, or exports Google Colab GPU bundles. Studio actions always wait for your click.'}
                </p>
              </div>

              <div className="space-y-1.5">
                <div className="text-[10.5px] uppercase tracking-wider font-semibold text-[#687283]">
                  {cs ? 'Rychlé akce' : 'Quick Prompts'}
                </div>
                {quickPrompts.map((qp) => (
                  <button
                    key={qp}
                    type="button"
                    onClick={() => void handleSend(qp)}
                    className="w-full text-left px-3 py-2 rounded-lg bg-[#111318] hover:bg-white/[0.06] border border-white/[0.07] hover:border-white/[0.16] text-[12px] text-[#D1D6E0] transition"
                  >
                    {qp}
                  </button>
                ))}
              </div>
            </div>
          ) : (
            messages.map((m) => (
              <div key={m.id} className={`flex flex-col ${m.role === 'user' ? 'items-end' : 'items-start'}`}>
                <div
                  className={`max-w-[92%] rounded-xl px-3.5 py-2.5 text-[12.5px] leading-relaxed whitespace-pre-wrap ${
                    m.role === 'user'
                      ? 'bg-gradient-to-r from-[#FF5A36]/90 to-[#FF8A3D]/90 text-white'
                      : 'bg-[#111318] border border-white/[0.08] text-[#E5E7EB]'
                  }`}
                >
                  {m.role === 'assistant' && m.llmName && (
                    <div className="text-[10px] font-mono text-[#687283] mb-1">
                      {m.llmName}
                    </div>
                  )}
                  {m.content}
                </div>

                {/* Clickable Studio Action Proposals */}
                {m.proposals && m.proposals.length > 0 && (
                  <div className="w-full mt-2 space-y-1.5">
                    {m.proposals.map((prop) => {
                      const done = m.executedIds?.[prop.id];
                      const busy = runningActionId === prop.id;
                      return (
                        <div
                          key={prop.id}
                          className="rounded-lg bg-[#111318] border border-teal-500/30 p-2.5 flex items-center justify-between gap-2"
                        >
                          <div className="min-w-0">
                            <div className="text-[12px] font-semibold text-white truncate">
                              {prop.label}
                            </div>
                            {prop.description && (
                              <div className="text-[11px] text-[#9AA3B2] line-clamp-2">
                                {prop.description}
                              </div>
                            )}
                            {done && (
                              <div
                                className={`text-[10.5px] font-mono mt-1 ${
                                  done.ok ? 'text-emerald-400' : 'text-rose-400'
                                }`}
                              >
                                {done.msg}
                              </div>
                            )}
                          </div>
                          <button
                            type="button"
                            disabled={busy || Boolean(done?.ok)}
                            onClick={() => void handleRunProposal(m.id, prop)}
                            className="shrink-0 flex items-center gap-1 px-2.5 py-1.5 rounded-md bg-teal-500 hover:bg-teal-400 disabled:opacity-45 text-[11.5px] font-semibold text-white transition"
                          >
                            {busy ? (
                              <Loader2 className="w-3.5 h-3.5 animate-spin" />
                            ) : done?.ok ? (
                              <CheckCircle2 className="w-3.5 h-3.5" />
                            ) : (
                              <Play className="w-3 h-3" />
                            )}
                            <span>
                              {done?.ok
                                ? cs
                                  ? 'Hotovo'
                                  : 'Done'
                                : cs
                                  ? 'Použít'
                                  : 'Apply'}
                            </span>
                          </button>
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>
            ))
          )}

          {sending && (
            <div className="flex items-center gap-2 text-[12px] text-[#9AA3B2] px-1">
              <Loader2 className="w-3.5 h-3.5 animate-spin text-teal-400" />
              <span>
                {cs
                  ? `${activeLlm?.name ?? 'Agent'} přemýšlí…`
                  : `${activeLlm?.name ?? 'Agent'} is thinking…`}
              </span>
            </div>
          )}
        </div>

        {/* Input Composer */}
        <div className="shrink-0 p-3 border-t border-white/[0.08] bg-[#0D0F14]">
          <div className="flex items-end gap-2">
            <textarea
              rows={2}
              value={input}
              onChange={(e) => setInput(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Enter' && !e.shiftKey) {
                  e.preventDefault();
                  void handleSend();
                }
              }}
              placeholder={
                cs
                  ? 'Napište instrukci pro AI producenta… (Enter = odeslat)'
                  : 'Ask the AI Producer Agent… (Enter to send)'
              }
              className="flex-1 rounded-lg bg-[#111318] border border-white/[0.08] focus:border-teal-400/70 px-3 py-2 text-[12.5px] text-white placeholder-[#687283] focus:outline-none resize-none"
            />
            <button
              type="button"
              disabled={sending || !input.trim() || !activeLlm}
              onClick={() => void handleSend()}
              className="h-9 px-3 rounded-lg bg-gradient-to-r from-[#FF5A36] to-[#FF8A3D] disabled:opacity-40 text-white flex items-center justify-center transition"
            >
              <Send className="w-4 h-4" />
            </button>
          </div>
        </div>
      </aside>
    </div>
  );
};
