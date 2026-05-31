# Memory Index

- [代码注释用中文](code-comments-chinese.md) — FRUBench 代码注释/提交/文档一律中文
- [前端走 /frontend-design](frontend-design-skill-for-ui.md) — 前端界面实现前先用该技能设计
- [ipmitool 用 -P](ipmitool-use-dash-p.md) — 调用 ipmitool 用 -P 传密码，不用 -E
- [sub-agent 实现零产出](subagent-implement-zero-output.md) — trellis-implement 本环境会零产出，PR 改主会话直接写
- [前端用 Ant Design 桌面布局](frontend-use-antd-desktop-layout.md) — antd + 侧栏导航多页面，克制不花哨，按功能分页
- [PR2 范围：Profile 管理](pr2-scope-profile-management.md) — PR2 含 7 页中的 3 页，profile 可持久化，Redfish hook 提前
- [FRU 写入三合一向导](fru-write-wizard-flow.md) — 预演→执行→结果 单 Modal 向导，删页面顶部结果横幅与演示切换条
- [前端信息架构](frontend-information-architecture.md) — 侧栏四域分组 + 8 页（含备份/恢复），设置页横向 Tabs 含关于/帮助
- [内置 profile 部分可编辑](profile-builtin-editable-policy.md) — 内置可调 Hook/cipher/名称，字段写方式锁定，可恢复默认
- [Hook 加 fru_id 维度](hook-applies-to-fru-dimension.md) — Hook 加 applies_to_fru，修正 HuaKun 主板 Redfish+BMC板 GPIO 两套接口
- [Redfish hook 拆 URL / 删 generic](redfish-hook-etag-url-split.md) — Redfish hook 拆 etag_url+action_url；内置删掉 generic（剩 5 个）
- [提交用 -F 文件不用 here-string](git-commit-use-file-not-heredoc.md) — 多行 commit message 用 git commit -F 文件，避免 @ 漏入
- [PR4 离线 bin 决策](pr4-offline-bin-decisions.md) — Tauri dialog+fs 读写文件，后端 IPC decode/encode_fru_bin
- [PR5 批量刷写决策](pr5-batch-decisions.md) — CSV 内联明文密码(知情确认+加防护)、有限并发队列
- [UI 优化批次决策](ui-refine-batch-decisions.md) — 05-31 议题1-6：抽 AreaEditor、FRU 全区全字段类型化控件、备份页实现
