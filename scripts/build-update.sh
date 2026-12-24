#!/bin/bash
# Build a signed macOS update and a GitHub Releases manifest for this fork.
set -euo pipefail
cd "$(dirname "$0")/.."
key="${TAURI_SIGNING_PRIVATE_KEY:-$(git rev-parse --absolute-git-dir)/agentmeter-updater.key}"
export TAURI_SIGNING_PRIVATE_KEY="$key"
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="${TAURI_SIGNING_PRIVATE_KEY_PASSWORD:-}"
cargo tauri build --bundles app --config '{"bundle":{"createUpdaterArtifacts":true}}'
python3 - <<'PY'
import json, pathlib, platform
root = pathlib.Path('target/release/bundle/macos')
version = json.loads(pathlib.Path('src-tauri/tauri.conf.json').read_text())['version']
archive = root / 'AgentMeter.app.tar.gz'
signature = pathlib.Path(str(archive) + '.sig').read_text().strip()
arch = {'arm64': 'aarch64', 'x86_64': 'x86_64'}[platform.machine()]
manifest = {
    'version': version,
    'platforms': {'darwin-' + arch: {
        'signature': signature,
        'url': f'https://github.com/dmkei/Agent-Meter-Pricing/releases/download/v{version}/{archive.name}'
    }}
}
(root / 'latest.json').write_text(json.dumps(manifest, indent=2) + '\n')
PY
