#!/usr/bin/env bash
# Starts the preview build, fails if it doesn't stay up, and leaves
# screenshots and the app in preview/. On Windows it also opens the settings
# and closes the window with its button.
set -euo pipefail

mkdir -p preview
export XDG_CONFIG_HOME="$RUNNER_TEMP/vanitty-config"
case "$RUNNER_OS" in
    Windows) app=target/preview/vanitty.exe ;;
    *) app=target/preview/vanitty ;;
esac
cp "$app" preview/
if [ "$RUNNER_OS" = Windows ]; then
    cargo xtask conpty target/preview
    cargo xtask conpty preview
fi

# Other computers don't have the sources, so the app can't need them.
sources="${CARGO_HOME:-$HOME/.cargo}/registry/src"
mv "$sources" "$sources.away"
trap 'mv "$sources.away" "$sources"' EXIT

RUST_BACKTRACE=1 "$app" >preview/log.txt 2>&1 </dev/null &
pid=$!
sleep 10

if [ "$RUNNER_OS" = Windows ]; then
    powershell -NoProfile -ExecutionPolicy Bypass -File .github/scripts/try-app.ps1
    cat preview/log.txt
else
    screencapture -x preview/screen.png || echo "No screenshot"
    cat preview/log.txt
    if ! kill -0 "$pid"; then
        echo "::error::Vanitty stopped by itself"
        exit 1
    fi
    kill "$pid"
fi
