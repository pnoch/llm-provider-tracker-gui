# LLM Provider Tracker GUI

A cross-platform desktop application for monitoring LLM provider usage (Codex, Claude, Gemini, and more).

Built with [Tauri](https://tauri.app/) + React + TypeScript.

## Features

- **Usage Dashboard** - View usage percentages for all enabled providers at a glance
- **Cost Tracking** - Track estimated costs based on local JSONL file analysis
- **Auto-Refresh** - Automatically refresh usage data at configurable intervals
- **Provider Management** - Enable/disable providers from settings
- **Auth Detection** - Shows login prompts when authentication is needed
- **Cross-Platform** - Runs on macOS, Linux, Windows, and Android (future)

## Screenshots

```
┌─────────────────────────────────────┐
│ LLM Provider Tracker        ↻ Refresh│
├─────────────────────────────────────┤
│ [Usage] [Costs] [Settings]         │
├─────────────────────────────────────┤
│ ┌──────┐ ┌──────┐ ┌──────┐ ┌──────┐│
│ │  3   │ │  2   │ │  1   │ │$12.45││
│ │Provider│ │Active│ │Need  │ │Total ││
│ └──────┘ └──────┘ └──────┘ └──────┘│
│                                     │
│ Your Providers                      │
│ ┌─────────────────────────────────┐│
│ │ ☄️ Codex                         ││
│ │    noch@mail@gmail.com           ││
│ │    [████████░░] 72.3% Session   ││
│ │    Cost: $5.23                  ││
│ └─────────────────────────────────┘│
│ ┌─────────────────────────────────┐│
│ │ 🧠 Claude                        ││
│ │    auth required...              ││
│ │    🔐 Click to login            ││
│ └─────────────────────────────────┘│
└─────────────────────────────────────┘
```

## Installation

### Desktop (Linux/macOS/Windows)

Download the latest release for your platform from the releases page:

- **Linux**: `.deb`, `.rpm`, `.AppImage`
- **macOS**: `.dmg` (coming soon)
- **Windows**: `.msi`, `.exe` (coming soon)

### Build from Source

```bash
# Install dependencies
npm install

# Run in development mode
npm run tauri dev

# Build for production
npm run tauri build
```

## Supported Providers

| Provider | Icon | Status |
|----------|------|--------|
| Codex (OpenAI) | ☄️ | ✅ |
| Claude (Anthropic) | 🧠 | ✅ |
| Gemini (Google) | ✨ | ✅ |
| Cursor | 💫 | Coming |
| Copilot (GitHub) | 🦾 | Coming |
| OpenCode | 🔓 | Coming |

## Configuration

Settings are stored in:
- **Linux**: `~/.config/llm-provider-tracker-gui/settings.json`
- **macOS**: `~/Library/Application Support/llm-provider-tracker-gui/settings.json`
- **Windows**: `%APPDATA%\llm-provider-tracker-gui\settings.json`

### Settings

- **Auto-refresh**: Enable/disable automatic data refresh
- **Refresh interval**: 30 seconds, 1 minute, 5 minutes, or 10 minutes
- **Enabled providers**: Select which providers to monitor

## Development

### Prerequisites

- Node.js 18+
- Rust 1.77+
- npm

### Tech Stack

- **Frontend**: React 19, TypeScript, Vite
- **Backend**: Tauri 2, Rust
- **State**: React hooks (useState, useCallback)

### Project Structure

```
llm-provider-tracker-gui/
├── src/                    # React frontend
│   ├── App.tsx            # Main application component
│   ├── App.css            # Application styles
│   └── main.tsx          # Entry point
├── src-tauri/             # Tauri/Rust backend
│   ├── src/lib.rs         # Rust commands
│   └── Cargo.toml         # Rust dependencies
├── package.json           # Node dependencies
└── tauri.conf.json       # Tauri configuration
```

## License

MIT License - See parent repository for details.

## Related

- [llm-provider-tracker](https://github.com/pnoch/llm-provider-tracker) - The CLI version (caut)
