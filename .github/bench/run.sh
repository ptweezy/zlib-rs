#!/usr/bin/env bash
# Checks the harness, then runs it three times and keeps the best time per cell.
# Usage: run.sh <label> <binary>
set -uo pipefail
echo "=== $1"
"$2" 2>&1 | grep -E 'cases match|panicked' || true
for r in 1 2 3; do "$2" q; done | awk '
  { k = $1; if (!(k in o)) o[k] = ++n; for (i = 2; i <= 3; i++) if (!((k, i) in m) || $i + 0 < m[k, i]) m[k, i] = $i + 0 }
  END {
    printf "%9s %9s %9s %7s\n", "bytes", "braid ns", "fold ns", "fold x"
    for (k in o) ord[o[k]] = k
    for (j = 1; j <= n; j++) { k = ord[j]; printf "%9d %9.1f %9.1f %6.2fx\n", k, m[k, 2], m[k, 3], m[k, 2] / m[k, 3] }
  }'
