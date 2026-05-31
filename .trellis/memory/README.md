# 项目记忆（Claude 个人记忆备份）

这些是 Claude Code 在本项目积累的个人记忆（决策沉淀、约定、工作偏好），从用户目录
`~/.claude/projects/<项目hash>/memory/` 复制而来，纳入版本控制以便跨机器迁移与留档。

`MEMORY.md` 是索引；其余每个 `.md` 是一条记忆（一个事实）。

## 内容分两类

- **项目决策类**（长期价值，人也该读）：PR2/PR4/PR5 决策、UI 优化批次决策、信息架构、
  profile 可编辑策略、Hook/Redfish 约定、ipmitool 用 -P 等。
- **工作约定类**（Claude 怎么干活）：代码注释用中文、前端走 frontend-design、commit 用 -F
  文件不用 here-string、本环境 subagent 实现零产出等。

## 公司电脑如何让 Claude「认领」这些记忆

记忆系统读取的是**用户目录**，不是仓库目录。`git pull` 只是把文件同步到仓库里的
`.trellis/memory/`，要让 Claude 真正用上，需复制到那台机器的用户记忆目录。

> 关键：目标路径里的 `<项目hash>` 由 Claude 按项目工作目录生成，**因机器/路径而异**。
> 最稳妥的做法是：在公司电脑上让 Claude 先创建/读一次记忆（它会自动建好正确的 memory
> 目录），再把本目录的 `.md` 文件复制进去。

### 步骤（公司电脑）

1. 克隆并打开项目，启动 Claude Code。
2. 让 Claude 执行一次记忆相关操作（例如问它「读一下你的项目记忆」），使其在
   `~/.claude/projects/<本机项目hash>/memory/` 建好目录。
3. 把本目录（`.trellis/memory/`）下所有 `.md` 复制到上一步的 memory 目录：
   - Windows PowerShell：
     `Copy-Item .trellis\memory\*.md "$env:USERPROFILE\.claude\projects\<项目hash>\memory\"`
   - macOS/Linux：
     `cp .trellis/memory/*.md ~/.claude/projects/<项目hash>/memory/`
4. 重新让 Claude 读记忆确认（`MEMORY.md` 索引 + 各条都在即可）。

如果不确定 `<项目hash>`，直接把这些 `.md` 内容贴给 Claude，让它按现有记忆格式重新落盘到
正确位置即可——它知道自己的记忆目录在哪。

## 同步约定

- 本目录是**快照备份**，不是记忆系统的实时读写位置。Claude 日常仍读写用户目录的记忆。
- 若在某台机器上记忆有重要更新，手动把用户目录的 `.md` 回拷到这里并提交，保持留档同步。
