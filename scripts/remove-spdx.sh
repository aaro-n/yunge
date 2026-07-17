#!/bin/bash
# 批量移除 Rust 源文件的 SPDX 版权头
set -e
cd "$(dirname "$0")/.."

for file in $(find src -name '*.rs' -not -path '*/target/*'); do
  if ! grep -q "SPDX-License-Identifier" "$file" 2>/dev/null; then
    continue
  fi
  # 删除 SPDX 行、Copyright 行、以及紧随其后的空行
  sed -i '/SPDX-License-Identifier/d; /Copyright (c) 2026/d' "$file"
  # 删除文件开头可能残留的空行
  sed -i '1{/^$/d}' "$file"
  echo "cleaned: $file"
done

echo "=== done ==="
