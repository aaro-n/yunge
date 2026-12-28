#!/usr/bin/env sh
# L5 resource-gate preflight (blueprints/06 §7).
#
# This script deliberately does NOT produce numbers yet. It verifies that the host
# can produce trustworthy numbers, then reports that the measurement harness lands
# with S1-A. Exit codes:
#   0  host conforms and a real measurement ran (not reachable yet)
#   1  host conforms but measurement failed
#   2  cannot run here (wrong host, or harness not implemented)
#
# Never run this on macOS/Windows or on a GitHub-hosted runner: no cgroup control
# means any 512 MiB claim from there is invalid.

set -eu

fail() {
    printf 'res-gate: %s\n' "$*" >&2
    exit 2
}

[ "$(uname -s)" = "Linux" ] || fail "requires Linux cgroup v2; got $(uname -s). Use a Linux self-hosted runner."

[ -f /sys/fs/cgroup/cgroup.controllers ] || fail "cgroup v2 not mounted at /sys/fs/cgroup"
[ -r /sys/fs/cgroup/memory.max ] || fail "cannot read /sys/fs/cgroup/memory.max"

memory_max=$(cat /sys/fs/cgroup/memory.max)
if [ "$memory_max" != "536870912" ]; then
    fail "memory.max must be 536870912 (512 MiB); got ${memory_max}. Run under 'systemd-run --scope -p MemoryMax=512M -p MemorySwapMax=0'."
fi

if [ -r /sys/fs/cgroup/memory.swap.max ]; then
    swap_max=$(cat /sys/fs/cgroup/memory.swap.max)
    [ "$swap_max" = "0" ] || fail "memory.swap.max must be 0; got ${swap_max}"
else
    fail "cannot verify swap: /sys/fs/cgroup/memory.swap.max missing"
fi

cpu_max=$(cat /sys/fs/cgroup/cpu.max)
cpu_quota=$(printf '%s' "$cpu_max" | cut -d' ' -f1)
cpu_period=$(printf '%s' "$cpu_max" | cut -d' ' -f2)
if [ "$cpu_quota" != "100000" ] || [ "$cpu_period" != "100000" ]; then
    fail "cpu.max must be '100000 100000' (1 vCPU); got '${cpu_max}'"
fi

if [ -r /sys/fs/cgroup/memory.peak ]; then
    : >/dev/null
else
    fail "memory.peak missing: kernel without cgroup v2 peak accounting"
fi

printf 'res-gate: environment conforms\n'
printf '  memory.max      = %s\n' "$memory_max"
printf '  memory.swap.max = %s\n' "$swap_max"
printf '  cpu.max         = %s\n' "$cpu_max"

fail "RES-001..009 measurement harness not implemented yet (S1-A). Environment checks passed; no numbers were produced."
