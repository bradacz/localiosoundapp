import React, { useCallback, useEffect, useState } from 'react';
import { Check, ChevronDown, Copy, KeyRound, Plug, RefreshCw, ShieldAlert } from 'lucide-react';
import type { McpSettings, McpStatusSnapshot } from '../types';
import { desktopApi } from '../lib/ipc';
import type { Lang } from '../i18n/strings';

interface McpSettingsCardProps {
  lang: Lang;
}

export const McpSettingsCard: React.FC<McpSettingsCardProps> = ({ lang }) => {
  const cs = lang === 'cs';
  const [status, setStatus] = useState<McpStatusSnapshot | null>(null);
  const [selectedClientId, setSelectedClientId] = useState<string>('codex');
  const [portDraft, setPortDraft] = useState('43118');
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);
  const [msgKind, setMsgKind] = useState<'ok' | 'err'>('ok');
  const [copiedKey, setCopiedKey] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      const snap = await desktopApi.getMcpStatus();
      setStatus(snap);
      setPortDraft(String(snap.settings.port));
    } catch (e) {
      setMsg(e instanceof Error ? e.message : String(e));
      setMsgKind('err');
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const applySettings = async (next: McpSettings) => {
    setBusy(true);
    setMsg(null);
    try {
      const snap = await desktopApi.updateMcpSettings(next);
      setStatus(snap);
      setPortDraft(String(snap.settings.port));
      setMsg(
        snap.running
          ? cs
            ? `MCP server běží na ${snap.endpoint_url}`
            : `MCP server running on ${snap.endpoint_url}`
          : cs
            ? 'MCP server zastaven.'
            : 'MCP server stopped.',
      );
      setMsgKind('ok');
    } catch (e) {
      setMsg(e instanceof Error ? e.message : String(e));
      setMsgKind('err');
    } finally {
      setBusy(false);
    }
  };

  const handleRegenerate = async () => {
    setBusy(true);
    setMsg(null);
    try {
      const snap = await desktopApi.regenerateMcpToken();
      setStatus(snap);
      setMsg(
        cs
          ? 'Nový Bearer token uložen v OS Keychainu. Aktualizujte konfiguraci v Codex / Antigravity / Claude.'
          : 'New Bearer token stored in OS Keychain. Update your config in Codex / Antigravity / Claude.',
      );
      setMsgKind('ok');
    } catch (e) {
      setMsg(e instanceof Error ? e.message : String(e));
      setMsgKind('err');
    } finally {
      setBusy(false);
    }
  };

  const handleCopy = async (clientId: string, mode: 'http' | 'stdio') => {
    setMsg(null);
    try {
      const snippet = await desktopApi.getMcpClientConfig(clientId);
      const text = mode === 'http' ? snippet.http_snippet : snippet.stdio_snippet;
      await navigator.clipboard.writeText(text);
      const key = `${clientId}:${mode}`;
      setCopiedKey(key);
      setMsg(
        cs
          ? mode === 'http'
            ? `HTTP konfigurace pro ${snippet.name} zkopírována (včetně Bearer tokenu).`
            : `stdio (--mcp) konfigurace pro ${snippet.name} zkopírována.`
          : mode === 'http'
            ? `HTTP config for ${snippet.name} copied (including Bearer token).`
            : `stdio (--mcp) config for ${snippet.name} copied.`,
      );
      setMsgKind('ok');
      window.setTimeout(() => setCopiedKey((cur) => (cur === key ? null : cur)), 2000);
    } catch (e) {
      setMsg(e instanceof Error ? e.message : String(e));
      setMsgKind('err');
    }
  };

  const clients = status?.clients ?? [];
  const activeClient = clients.find((c) => c.id === selectedClientId) ?? clients[0] ?? null;
  const s = status?.settings;

  return (
    <section className="bg-[#111318] border border-white/[0.08] rounded-xl p-5 space-y-4">
      <div className="flex items-start justify-between gap-3 flex-wrap">
        <div className="space-y-1">
          <h2 className="text-[14px] font-semibold text-white flex items-center gap-2">
            <Plug className="w-4 h-4 text-[#FF5A36]" />
            {cs
              ? 'Vestavěný MCP server (Codex · Antigravity · Claude)'
              : 'Built-in MCP Server (Codex · Antigravity · Claude)'}
          </h2>
          <p className="text-[12px] text-[#9AA3B2]">
            {cs
              ? 'Umožní nástrojům Codex, Antigravity a Claude ovládat Studio lokálně přes Streamable HTTP (živá aktualizace UI) nebo přes --mcp stdio.'
              : 'Lets Codex, Antigravity, and Claude control Studio locally via Streamable HTTP (live UI sync) or --mcp stdio.'}
          </p>
        </div>

        <div className="flex items-center gap-2">
          <span
            className={`text-[11px] font-mono px-2 py-0.5 rounded-full border ${
              status?.running
                ? 'bg-emerald-500/15 border-emerald-500/35 text-emerald-300'
                : 'bg-white/[0.05] border-white/[0.1] text-[#9AA3B2]'
            }`}
          >
            {status?.running
              ? cs
                ? `Běží · ${status.tool_count} nástrojů`
                : `Running · ${status.tool_count} tools`
              : cs
                ? `Vypnuto · ${status?.tool_count ?? 20} nástrojů`
                : `Off · ${status?.tool_count ?? 20} tools`}
          </span>
          <button
            type="button"
            disabled={busy || !s}
            onClick={() => s && void applySettings({ ...s, enabled: !s.enabled })}
            className={`px-3 py-1.5 rounded-lg text-[12px] font-semibold transition disabled:opacity-40 ${
              s?.enabled
                ? 'bg-rose-500/15 hover:bg-rose-500/25 border border-rose-500/35 text-rose-200'
                : 'bg-gradient-to-r from-[#FF5A36] to-[#FF8A3D] text-white'
            }`}
          >
            {s?.enabled ? (cs ? 'Zastavit MCP' : 'Stop MCP') : cs ? 'Zapnout MCP' : 'Enable MCP'}
          </button>
        </div>
      </div>

      {msg && (
        <div
          className={`px-3 py-2 rounded-lg border text-[12px] ${
            msgKind === 'err'
              ? 'bg-rose-500/12 border-rose-500/30 text-rose-300'
              : 'bg-emerald-500/12 border-emerald-500/30 text-emerald-300'
          }`}
        >
          {msg}
        </div>
      )}

      {/* Controls & Guardrails */}
      {s && (
        <div className="grid grid-cols-1 md:grid-cols-2 gap-3 pt-1">
          <div className="rounded-lg bg-[#090A0D] border border-white/[0.06] p-3 space-y-2.5">
            <div className="flex items-center justify-between gap-2 text-[12px]">
              <span className="text-[#9AA3B2]">{cs ? 'Lokální endpoint' : 'Local endpoint'}</span>
              <span className="font-mono text-[11px] text-white truncate">
                {status?.endpoint_url}
              </span>
            </div>
            <div className="flex items-center gap-2 text-[12px]">
              <label htmlFor="mcp-port" className="text-[#9AA3B2]">
                Port
              </label>
              <input
                id="mcp-port"
                type="number"
                min={1024}
                max={65535}
                value={portDraft}
                onChange={(e) => setPortDraft(e.target.value)}
                className="w-24 bg-[#111318] border border-white/[0.08] rounded px-2 py-1 font-mono text-[12px] text-white"
              />
              <button
                type="button"
                disabled={busy}
                onClick={() => {
                  const p = Math.max(1024, Math.min(65535, Math.round(Number(portDraft) || 43118)));
                  void applySettings({ ...s, port: p });
                }}
                className="px-2.5 py-1 rounded bg-white/[0.07] hover:bg-white/[0.12] text-[11.5px] text-white"
              >
                {cs ? 'Použít' : 'Apply'}
              </button>
            </div>
            <div className="flex items-center justify-between gap-2 text-[11.5px] pt-1 border-t border-white/[0.06]">
              <span className="flex items-center gap-1.5 font-mono text-[#9AA3B2]">
                <KeyRound className="w-3.5 h-3.5" />
                {status?.token_configured
                  ? `Token ${status.masked_token}`
                  : cs
                    ? 'Token zatím nevytvořen'
                    : 'No token yet'}
              </span>
              <button
                type="button"
                disabled={busy}
                onClick={() => void handleRegenerate()}
                className="px-2 py-1 rounded bg-white/[0.06] hover:bg-white/[0.12] text-[11px] text-white"
              >
                {cs ? 'Přegenerovat' : 'Regenerate'}
              </button>
            </div>
          </div>

          <div className="rounded-lg bg-[#090A0D] border border-white/[0.06] p-3 space-y-2 text-[12px]">
            <label className="flex items-center justify-between gap-2 cursor-pointer">
              <span className="text-[#C4CBD6]">
                {cs ? 'Povolit lokální úpravy a DSP' : 'Allow local writes & DSP'}
              </span>
              <input
                type="checkbox"
                checked={s.allow_writes}
                disabled={busy}
                onChange={(e) => void applySettings({ ...s, allow_writes: e.target.checked })}
                className="accent-[#FF5A36]"
              />
            </label>
            <label className="flex items-center justify-between gap-2 cursor-pointer">
              <span className="text-[#C4CBD6] flex items-center gap-1.5">
                {cs ? 'Povolit placené generování (BYOK / Cloud)' : 'Allow paid generation (BYOK / Cloud)'}
                <ShieldAlert className="w-3.5 h-3.5 text-amber-400" />
              </span>
              <input
                type="checkbox"
                checked={s.allow_paid_generation}
                disabled={busy}
                onChange={(e) => void applySettings({ ...s, allow_paid_generation: e.target.checked })}
                className="accent-[#FF5A36]"
              />
            </label>
            <label className="flex items-center justify-between gap-2">
              <span className="text-[#9AA3B2]">
                {cs ? 'Max. variant na volání' : 'Max variants per call'}
              </span>
              <select
                value={s.max_variants_per_call}
                disabled={busy}
                onChange={(e) =>
                  void applySettings({ ...s, max_variants_per_call: Number(e.target.value) || 2 })
                }
                className="bg-[#111318] border border-white/[0.08] rounded px-2 py-1 font-mono text-[11.5px] text-white"
              >
                {[1, 2, 3, 4].map((n) => (
                  <option key={n} value={n}>
                    {n}
                  </option>
                ))}
              </select>
            </label>
            <p className="text-[10.5px] text-[#687283] pt-0.5">
              {cs
                ? 'Veřejné publikování a vysypání koše jsou přes MCP trvale zakázané.'
                : 'Public library publishing and emptying Trash are permanently disabled over MCP.'}
            </p>
          </div>
        </div>
      )}

      {/* Client config tabs — STRICT ORDER: 1. Codex, 2. Antigravity, 3. Claude */}
      <div className="space-y-2.5">
        <div className="flex items-center gap-1.5 border-b border-white/[0.07] pb-2">
          {clients.map((client, idx) => (
            <button
              key={client.id}
              type="button"
              onClick={() => setSelectedClientId(client.id)}
              className={`px-3 py-1.5 rounded-lg text-[12px] font-medium transition ${
                activeClient?.id === client.id
                  ? 'bg-[#FF5A36]/20 border border-[#FF5A36]/45 text-[#FF8A3D]'
                  : 'bg-white/[0.04] border border-transparent text-[#9AA3B2] hover:text-white hover:bg-white/[0.08]'
              }`}
            >
              {idx + 1}. {client.name}
            </button>
          ))}
        </div>

        {activeClient && (
          <div className="grid grid-cols-1 md:grid-cols-2 gap-3">
            <div className="rounded-lg bg-[#090A0D] border border-white/[0.06] p-3 space-y-2">
              <div className="flex items-center justify-between gap-2">
                <span className="text-[11px] font-medium text-[#C4CBD6]">{activeClient.http_label}</span>
                <button
                  type="button"
                  onClick={() => void handleCopy(activeClient.id, 'http')}
                  className="flex items-center gap-1 px-2 py-1 rounded bg-white/[0.07] hover:bg-white/[0.12] text-[10.5px] text-white"
                >
                  {copiedKey === `${activeClient.id}:http` ? (
                    <Check className="w-3 h-3 text-emerald-400" />
                  ) : (
                    <Copy className="w-3 h-3" />
                  )}
                  {cs ? 'Kopírovat' : 'Copy'}
                </button>
              </div>
              <pre className="text-[10.5px] font-mono text-[#9AA3B2] whitespace-pre-wrap break-all bg-[#111318] rounded p-2 border border-white/[0.05]">
                {activeClient.http_snippet}
              </pre>
            </div>

            <div className="rounded-lg bg-[#090A0D] border border-white/[0.06] p-3 space-y-2">
              <div className="flex items-center justify-between gap-2">
                <span className="text-[11px] font-medium text-[#C4CBD6]">{activeClient.stdio_label}</span>
                <button
                  type="button"
                  onClick={() => void handleCopy(activeClient.id, 'stdio')}
                  className="flex items-center gap-1 px-2 py-1 rounded bg-white/[0.07] hover:bg-white/[0.12] text-[10.5px] text-white"
                >
                  {copiedKey === `${activeClient.id}:stdio` ? (
                    <Check className="w-3 h-3 text-emerald-400" />
                  ) : (
                    <Copy className="w-3 h-3" />
                  )}
                  {cs ? 'Kopírovat' : 'Copy'}
                </button>
              </div>
              <pre className="text-[10.5px] font-mono text-[#9AA3B2] whitespace-pre-wrap break-all bg-[#111318] rounded p-2 border border-white/[0.05]">
                {activeClient.stdio_snippet}
              </pre>
            </div>
          </div>
        )}
      </div>

      {/* Collapsible recent MCP activity log */}
      <details className="rounded-lg bg-[#090A0D] border border-white/[0.06] overflow-hidden">
        <summary className="px-3 py-2 cursor-pointer list-none flex items-center justify-between text-[11.5px] text-[#9AA3B2] hover:text-white">
          <span>
            {cs
              ? `Poslední aktivita MCP (${status?.recent_logs.length ?? 0})`
              : `Recent MCP activity (${status?.recent_logs.length ?? 0})`}
          </span>
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={(e) => {
                e.preventDefault();
                void load();
              }}
              className="p-1 rounded hover:bg-white/[0.08]"
              title={cs ? 'Obnovit' : 'Refresh'}
            >
              <RefreshCw className="w-3 h-3" />
            </button>
            <ChevronDown className="w-3.5 h-3.5" />
          </div>
        </summary>
        <div className="border-t border-white/[0.06] max-h-48 overflow-y-auto divide-y divide-white/[0.04]">
          {(status?.recent_logs ?? []).length === 0 ? (
            <div className="p-3 text-[11px] text-[#687283] text-center">
              {cs ? 'Zatím žádná volání MCP.' : 'No MCP calls yet.'}
            </div>
          ) : (
            (status?.recent_logs ?? []).map((entry, i) => (
              <div key={`${entry.timestamp}-${i}`} className="px-3 py-1.5 flex items-center gap-2 text-[11px] font-mono">
                <span
                  className={`px-1.5 py-0.5 rounded text-[9.5px] ${
                    entry.ok ? 'bg-emerald-500/15 text-emerald-300' : 'bg-rose-500/15 text-rose-300'
                  }`}
                >
                  {entry.ok ? 'OK' : 'ERR'}
                </span>
                <span className="text-white shrink-0">{entry.tool}</span>
                <span className="text-[#687283] shrink-0">{entry.duration_ms}ms</span>
                <span className="text-[#9AA3B2] truncate">{entry.summary}</span>
              </div>
            ))
          )}
        </div>
      </details>
    </section>
  );
};
