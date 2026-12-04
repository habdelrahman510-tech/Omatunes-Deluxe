#!/usr/bin/env bash
# Announce the end of a build phase on the desktop and in the log.
#
#   ./scripts/notify-phase.sh "Phase 0 — toolchain" "assembleDebug green"
#
# Kept dependency-free on purpose: notify-send is part of the base system on
# Omarchy, and the script still prints when there is no notification daemon.
set -euo pipefail

phase="${1:-Phase complete}"
body="${2:-}"

if command -v notify-send >/dev/null 2>&1; then
    notify-send \
        --app-name="Omatunes" \
        --icon=multimedia-audio-player \
        --urgency=normal \
        --expire-time=10000 \
        "Omatunes Android — ${phase}" \
        "${body:-done}" || true
fi

printf '[%s] %s — %s\n' "$(date -Is)" "${phase}" "${body:-done}"
