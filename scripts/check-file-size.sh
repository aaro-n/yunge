#!/bin/bash
# 单文件代码规模检查（55-ADR D-24 / 59-工程标准 §3）
#
# 用途：CI 快速失败 + 本地免编译快检。
# 编译期已由 build.rs 强制（告警 / 失败双阈值），两者共用 scripts/file-size.policy。
#
# 阈值默认：源码 400 告警 / 800 失败；测试 600 告警 / 1200 失败。
# 理由：400 行是 SwiftLint 公认的「该看一眼设计」信号；800 行 ≈ 9–11k tokens 仍可一次读全；
# 上千行会让 AI 上下文截断，把半个文件当全文。

set -e
cd "$(dirname "$0")/.."

WARN=400
MAX=800
WARN_TEST=600
MAX_TEST=1200
if [ -f scripts/file-size.policy ]; then
  # shellcheck disable=SC1091
  . scripts/file-size.policy
  WARN=$warn_source_lines
  MAX=$max_source_lines
  WARN_TEST=$warn_test_lines
  MAX_TEST=$max_test_lines
fi

failed=0

while IFS= read -r file; do
  case "$file" in
    generated/* | */generated/*) continue ;;
  esac
  # 与 build.rs 保持一致：前 3 行标记可豁免
  if head -n 3 "$file" | grep -q 'filesize:allow'; then
    continue
  fi

  warn=$WARN
  max=$MAX
  case "$file" in
    src/tests/*)
      warn=$WARN_TEST
      max=$MAX_TEST
      ;;
  esac

  lines=$(wc -l < "$file")
  if [ "$lines" -gt "$max" ]; then
    printf '✗ %6d 行 (硬上限 %d)  %s\n' "$lines" "$max" "$file"
    failed=1
  elif [ "$lines" -gt "$warn" ]; then
    printf '⚠ %6d 行 (告警线 %d)  %s  → 规则: blueprints/00-总览/59-工程标准.md §3，阈值: scripts/file-size.policy\n' "$lines" "$warn" "$file"
  fi
done < <(
  find src web/src -type f \( -name '*.rs' -o -name '*.ts' -o -name '*.tsx' \)
  if [ -f build.rs ]; then echo build.rs; fi
)

if [ "$failed" -eq 1 ]; then
  echo
  echo "单文件超过硬上限。改代码前先读这两份（不要凭记忆改）："
  echo "  1. blueprints/00-总览/59-工程标准.md §3   —— 阈值/理由、§3.5 拆分维度、§3.3 与 §10 例外登记"
  echo "  2. scripts/file-size.policy        —— 当前生效的具体数字（改阈值只改这里）"
  echo
  echo "拆分维度速查："
  echo "  handler      → 按「资源 × 关注点」（dto / crud / upload / file）"
  echo "  repository   → 按聚合根"
  echo "  service      → 按用例"
  echo "  web/features → 页面主文件 + 子组件"
  echo "  解析器        → 按解析阶段（解包 / 元数据 / 正文 / 定位）"
  echo
  echo "确需豁免：文件前 3 行写 \`// filesize:allow <理由>\`，并登记到 blueprints/00-总览/59-工程标准.md §10"
  exit 1
fi

echo "✓ 单文件规模检查通过（源码 ${WARN}/${MAX}，测试 ${WARN_TEST}/${MAX_TEST}；告警线不阻断）"
