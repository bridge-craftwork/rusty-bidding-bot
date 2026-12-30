#!/bin/bash
#
# cpu-gate.sh - run a heavy command within the machine's core budget.
#
#   ./cpu-gate.sh [-c N] <command> [args...]
#
# Rick (2026-10-05): parallel agents kept all 12 cores busy for hours; keep
# two free for other work. Rick (2026-12-05): core tokens instead of one job
# at a time. The budget is every core but two (10 tokens here); a job asks
# for N and waits, in arrival order, until N are free, then runs with
# RBB_CPUS=N at a lower priority. Defaults: builds (dev-build.sh, cargo) take
# all 10; everything else 4 (checks: BEN check, 100k compare, bid test);
# studies and simulations pass -c 6. Two checks run side by side; a build
# still has the machine.
#
# Rick (2026-12-30): all 8 performance cores were busy, so the budget goes by
# the clock: 6 tokens by day, 10 from 23:00 to 07:00 (RBB_CPU_DAY_TOKENS,
# RBB_CPU_NIGHT); a grant above it is cut to it. The gate also measures each
# job's real CPU, warns when one runs over its grant and logs cpu=mean/peak.
#
# dev-build.sh goes through it by itself. RBB_CPU_GATE=off skips the gate,
# RBB_NICE sets the priority (default 5), RBB_CPU_TOKENS a fixed budget,
# RBB_CPU_GRANT a default grant. The work is scripts/cpu_gate.py (its
# docstring has the mechanics); what is running: ~/.cache/rbb/holders/,
# the job ledger: ~/.cache/rbb/ledger.tsv.

set -euo pipefail
if [[ $# -eq 0 ]]; then
    echo "usage: cpu-gate.sh [-c N] <command> [args...]" >&2
    exit 2
fi
exec /usr/bin/env python3 "$(cd "$(dirname "$0")" && pwd)/scripts/cpu_gate.py" "$@"
