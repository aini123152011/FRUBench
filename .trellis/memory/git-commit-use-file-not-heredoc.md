---
name: git-commit-use-file-not-heredoc
description: "提交多行 commit message 别在 Bash 工具里用 PowerShell here-string（@'...'@ 会漏 @）；用 Bash 的 -m 或 -F 文件"
metadata: 
  node_type: memory
  type: feedback
  originSessionId: d4783c78-f205-4383-8ff1-60bd27e70b6f
---

提交多行 commit message 时，**不要在 Bash 工具里用 PowerShell here-string `@'...'@`**——那是
PowerShell 语法，在 Bash 里 `@'` / `'@` 会被当成消息内容，导致首行（有时末行）多出单独的 `@`。

**正确做法（Bash 工具，二选一）：**
- 直接用 `git commit -m $'第一行\n\n第二行...'` 或多个 `-m`（每个 -m 一段）。Bash 的 `$'...'`/
  普通引号处理多行没问题，**无需 -F**。
- 或写消息到文件再 `git commit -F .git/MSG.txt`（提交后删）——适合很长的消息。

**Why:** 用户 2026-05-29 指正：之前以为"必须 -F"，其实根因只是误在 Bash 里用了 PowerShell
here-string。换成 Bash 原生的 -m 即可，-F 非必须。曾因 here-string 漏 @ 踩坑数次。

**踩坑修复：** 若已漏 @：`FILTER_BRANCH_SQUELCH_WARNING=1 git filter-branch -f
--msg-filter 'sed "/^@$/d"' <range>` 再 `git update-ref -d refs/original/...`。
