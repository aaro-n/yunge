#!/usr/bin/env sh
# Fast CI half of the single-file size gate (blueprints/04 §1).
#
# `build.rs` enforces the same policy at compile time. Both read
# `scripts/file-size.policy`; do not edit thresholds in this script.
#
# Count matches `wc -l`: newline bytes, including comments and blank lines.
# An exemption requires `filesize:allow <reason>` in one of the first three
# lines and a registry entry; it is not a way to hide mixed responsibilities.

set -eu

cd "$(dirname "$0")/.."

warn_source_lines=400
max_source_lines=800
warn_test_lines=600
max_test_lines=1200
if [ -f scripts/file-size.policy ]; then
    # shellcheck source=scripts/file-size.policy
    . scripts/file-size.policy
fi

failed=0

check_file() {
    file=$1
    case "$file" in
        generated/*|*/generated/*) return 0 ;;
    esac
    if head -n 3 "$file" | grep -q 'filesize:allow'; then
        return 0
    fi

    lines=$(wc -l < "$file" | tr -d ' ')
    case "$file" in
        tests/*|src/tests/*)
            warn=$warn_test_lines
            max=$max_test_lines
            ;;
        *)
            warn=$warn_source_lines
            max=$max_source_lines
            ;;
    esac

    if [ "$lines" -gt "$max" ]; then
        printf '✗ %s lines (hard limit %s) %s\n' "$lines" "$max" "$file" >&2
        failed=1
    elif [ "$lines" -gt "$warn" ]; then
        printf '⚠ %s lines (warn threshold %s) %s\n' "$lines" "$warn" "$file"
    fi
}

for file in build.rs $(find src tests benches examples -type f -name '*.rs' 2>/dev/null || true); do
    [ -f "$file" ] || continue
    check_file "$file"
done

if [ "$failed" -ne 0 ]; then
    printf 'file-size gate failed; see blueprints/04 §1 and scripts/file-size.policy\n' >&2
    exit 1
fi

printf 'file-size OK: source warn/max %s/%s, test warn/max %s/%s\n' \
    "$warn_source_lines" "$max_source_lines" "$warn_test_lines" "$max_test_lines"
