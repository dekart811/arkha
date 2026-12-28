#!/bin/bash
# run-all.sh [-j N] [x11|wayland ...] [-- TEST ...]: every GUI test (or the ones
# named) on X11 and Wayland (or the backends named); a line per test, the
# details of failures, and status 1 if any failed. Takes 25–30 minutes
# for each backend; -j N runs N at a time (each has its own display).
# Build first: cargo build --release.
D=$(cd "$(dirname "$0")" && pwd)
backends=(); tests=(); jobs=1
while [ $# -gt 0 ]; do
  case "$1" in -j) jobs=$2; shift 2 ;; --) shift; tests=("$@"); break ;; *) backends+=("$1"); shift ;; esac
done
[ ${#backends[@]} -eq 0 ] && backends=(x11 wayland)
if [ ${#tests[@]} -eq 0 ]; then
  for f in "$D"/*.sh; do case "$(basename "$f")" in lib.sh|run-all.sh|fixtures.sh) ;; *) tests+=("$(basename "$f" .sh)") ;; esac; done
fi
run() {
  local b=$1 t=$2 start out
  start=$(date +%s)
  if out=$("$D/$t.sh" "$b" 2>&1); then
    printf 'ok    %-16s %-8s %3d s\n' "$t" "$b" $(( $(date +%s) - start ))
  else
    # shellcheck disable=SC2001  # each line indented
    printf 'FAIL  %-16s %-8s %3d s\n%s\n' "$t" "$b" $(( $(date +%s) - start )) "$(echo "$out" | sed 's/^/      /')"
    return 1
  fi
}
"$D/fixtures.sh" base >/dev/null || exit 2
failed=0 running=0
for b in "${backends[@]}"; do
  for t in "${tests[@]}"; do
    if [ $running -ge "$jobs" ]; then wait -n || failed=1; running=$((running-1)); fi
    run "$b" "$t" & running=$((running+1))
  done
done
while [ $running -gt 0 ]; do wait -n || failed=1; running=$((running-1)); done
exit $failed
