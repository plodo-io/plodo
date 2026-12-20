#!/usr/bin/env bash
# Renders every scene of the app to a PNG, light and dark, for a person to look at (CI uploads the folder as an artifact).
# Not a test: nothing is compared. The pictures come from the built binary, without a display.
#   usage (from presenter/): ci/render-scenes.sh OUT_DIR [path/to/plodo]
set -euo pipefail

out="${1:?usage: render-scenes.sh OUT_DIR [plodo binary]}"
bin="${2:-target/debug/plodo}"
[ "${RUNNER_OS:-}" = Windows ] && bin="${bin}.exe"
mkdir -p "$out"

# The Windows runners have a software Direct3D adapter on which a headless render comes out mostly blank: use the CPU painter.
[ "${RUNNER_OS:-}" = Windows ] && export RUNE_CPU_FIRST=only

failed=0
for scene in $("$bin" --list-scenes | tr -d '\r'); do
  size=382x674
  [ "$scene" = overlay-burst ] && size=960x540
  for look in light dark; do
    if ! PLODO_APPEARANCE="$look" "$bin" --snap "$out/$scene-$look.png" --scene "$scene" --scale 2 --size "$size" >/dev/null 2>"$out/$scene-$look.err"; then
      echo "render failed: $scene ($look)"; cat "$out/$scene-$look.err"; failed=1
    fi
    [ -s "$out/$scene-$look.err" ] || rm -f "$out/$scene-$look.err"
  done
done
ls -l "$out"
exit $failed
