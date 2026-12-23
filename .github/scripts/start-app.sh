#!/usr/bin/env bash
# Starts the debug build, fails if it doesn't stay up, and leaves a screenshot
# and the app in preview/.
set -euo pipefail

mkdir -p preview
export XDG_CONFIG_HOME="$RUNNER_TEMP/vanitty-config"
case "$RUNNER_OS" in
    Windows) app=target/debug/vanitty.exe ;;
    *) app=target/debug/vanitty ;;
esac
cp "$app" preview/

RUST_BACKTRACE=1 "$app" >preview/log.txt 2>&1 </dev/null &
pid=$!
sleep 20

if [ "$RUNNER_OS" = Windows ]; then
    powershell -NoProfile -Command '
        Add-Type -AssemblyName System.Windows.Forms, System.Drawing
        $area = [System.Windows.Forms.SystemInformation]::VirtualScreen
        $image = New-Object System.Drawing.Bitmap $area.Width, $area.Height
        $canvas = [System.Drawing.Graphics]::FromImage($image)
        $canvas.CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
        $image.Save("$PWD\preview\screen.png")' || echo "No screenshot"
else
    screencapture -x preview/screen.png || echo "No screenshot"
fi

cat preview/log.txt
if ! kill -0 "$pid"; then
    echo "::error::Vanitty stopped within 20 seconds"
    exit 1
fi
kill "$pid"
