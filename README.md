# infst

[[日本語](README.ja.md)]

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)
[![Release](https://img.shields.io/github/v/release/dqn/infst)](https://github.com/dqn/infst/releases)

A real-time score tracker for beatmania IIDX INFINITAS.

**Web service:** <https://infst.dqn270.workers.dev> ([Guide](https://infst.dqn270.workers.dev/guide))

## Features

- Automatically tracks play data in real-time
- Exports scores in TSV/JSON format
- Syncs play data to the web service
- Web interface for viewing scores and lamps

## Requirements

- Windows only
- beatmania IIDX INFINITAS installed

## Installation

1. Download `infst.exe` from [GitHub Releases](https://github.com/dqn/infst/releases)
2. Place the executable anywhere you like

## Usage

### Tracking

Run with INFINITAS open:

```bash
infst
```

Your plays are automatically recorded while the tracker is running.

### Automatic Startup (Windows)

From a checkout of this repository, register the tracker for your Windows account:

```powershell
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\register-autostart.ps1 -TrackerPath "C:\Tools\infst\infst.exe"
```

This starts a background watcher now and at each logon. When INFINITAS starts, the
tracker opens minimized without taking focus. Repeated starts keep one watcher
and one tracker per desktop session.

The working directory defaults to the executable's directory. Pass
`-WorkingDirectory` to use another directory for tracker data. Re-run the same
command after changing the executable's location or updating the watcher.
The watcher and its log are installed in `%LOCALAPPDATA%\infst`.

To remove automatic startup:

```powershell
Stop-ScheduledTask -TaskName 'Infst Auto Start'
Unregister-ScheduledTask -TaskName 'Infst Auto Start' -Confirm:$false
```

### Export Data

Export all your play data (scores, lamps, miss counts, DJ points, etc.):

```bash
# Export to TSV (default)
infst export -o scores.tsv

# Export to JSON
infst export -o scores.json -f json

# Output to stdout
infst export
```

#### Options

| Option | Description |
|--------|-------------|
| `-o, --output` | Output file path (stdout if omitted) |
| `-f, --format` | Output format: `tsv` (default) / `json` |

### Sync Data

Sync all play data directly from game memory to the web service:

```bash
# Login first (one-time setup)
infst login

# Sync all play data
infst sync
```

#### Options

| Option | Description |
|--------|-------------|
| `--endpoint` | API endpoint URL (env: `INFST_API_ENDPOINT`) |
| `--token` | API token (env: `INFST_API_TOKEN`) |
| `--pid` | Process ID (auto-detected if omitted) |

### Web Interface

Open the web interface in the default browser:

```bash
infst web
```

## License

[MIT License](LICENSE)
