# LocalioSound Studio — Agent Plugin & Skill Pack

Connect **Codex**, **Antigravity**, and **Claude** directly to **LocalioSound Studio** via its built-in **MCP server** (Streamable HTTP on `127.0.0.1:43118/mcp` for live GUI updates, or `--mcp` stdio mode).

Open **LocalioSound Studio → Settings → Built-in MCP Server**, enable it, and copy the ready-to-paste snippet (with your OS Keychain Bearer token) for your client.

---

## 1. Codex

Copy the generated TOML from **Settings → Built-in MCP Server → 1. Codex** into `~/.codex/config.toml`:

**Streamable HTTP (live GUI sync):**
```toml
[mcp_servers.localiosound_studio]
url = "http://127.0.0.1:43118/mcp"
http_headers = { Authorization = "Bearer <YOUR_MCP_TOKEN>" }
```

**stdio (`--mcp`, auto-forwards to running GUI or runs headless):**
```toml
[mcp_servers.localiosound_studio]
command = "/Applications/LocalioSound Studio.app/Contents/MacOS/localiosound-desktop"
args = ["--mcp"]
```

You can also install `skills/localiosound-studio/SKILL.md` into your Codex skills directory.

---

## 2. Antigravity

Copy the generated JSON from **Settings → Built-in MCP Server → 2. Antigravity** into `~/.gemini/antigravity/mcp_config.json`:

**Streamable HTTP (live GUI sync):**
```json
{
  "mcpServers": {
    "localiosound-studio": {
      "serverUrl": "http://127.0.0.1:43118/mcp",
      "headers": {
        "Authorization": "Bearer <YOUR_MCP_TOKEN>"
      }
    }
  }
}
```

**stdio (`--mcp`):**
```json
{
  "mcpServers": {
    "localiosound-studio": {
      "command": "/Applications/LocalioSound Studio.app/Contents/MacOS/localiosound-desktop",
      "args": ["--mcp"]
    }
  }
}
```

An Antigravity plugin manifest is included at `antigravity/plugin.json` (bundling `skills/localiosound-studio/SKILL.md`).

---

## 3. Claude

**Claude Code CLI (Streamable HTTP):**
```bash
claude mcp add --transport http localiosound-studio http://127.0.0.1:43118/mcp --header "Authorization: Bearer <YOUR_MCP_TOKEN>"
```

**Claude Desktop (`claude_desktop_config.json`, stdio `--mcp`):**
```json
{
  "mcpServers": {
    "localiosound-studio": {
      "command": "/Applications/LocalioSound Studio.app/Contents/MacOS/localiosound-desktop",
      "args": ["--mcp"]
    }
  }
}
```

---

## Security Defaults

- Bound strictly to `127.0.0.1` with constant-time Bearer token auth and `Origin` checks.
- Disabled by default (`enabled = false`); `allow_paid_generation = false` by default.
- API keys never leave the OS Keychain.
- Public library publishing and emptying Trash are permanently excluded from MCP.
