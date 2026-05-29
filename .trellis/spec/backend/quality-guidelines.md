# 质量规范（后端 / Rust）

> FRUBench 的质量底线由"高危写"决定：命令构造、profile 选择、读回校验、Hook 锁回这些路径**必须有
> 单测**，因为线上跑错一次可能写坏不可逆的 FRU。

> 说明：全新工程，以下为团队约定。PR1 后用 `trellis-update-spec` 回填真实示例与命令。

---

## 必须遵守的模式

- **ipmitool 一律 argv 数组传参，禁用 shell**（`std::process::Command::args`，绝不 `sh -c` /
  拼字符串）。防注入，与密码可见性无关。
- **密码用 `-P`**（团队选择，不用 `-E`），但日志/预览按 argv 位置脱敏。
- **profile 数据驱动**：命令序列由 `core/profile.rs` 的声明生成，不在各处硬编码命令。
- **SafeWrite 顺序固定**：备份 → 预演 → pre-hook → 写 → 读回校验 → post-hook 锁回（保证执行）。
- 错误用 `FruError` + `?` 传播（见 error-handling.md）。

---

## 禁用模式

- ❌ `sh -c` / `shell: true` 等任何经 shell 的命令执行。
- ❌ 在 IO/网络/进程/解析路径上 `unwrap()` / `expect()`。
- ❌ 日志或错误里出现未脱敏的密码 / 完整 argv。
- ❌ 退出码 0 即判写成功（必须读回校验）。
- ❌ 把锁回放在可能被 `?` 跳过的位置。
- ❌ 领域逻辑写进 `commands/`（应在 `core/`，保证可纯单测）。

---

## 测试要求

重点单测对象（这些必须覆盖，含边界与失败路径）：

1. **命令构造**（`command_builder`）：每个 profile × 每种字段写/整块写，断言生成的 argv 完全正确
   （含 cipher、section/index、OEM raw 字节、Hook 顺序）。
2. **profile 选择/声明**：每个 profile 的命令集/Hook/cipher 与 `docs/REQUIREMENTS.md` 一致。
3. **读回校验**：一致/不一致/部分一致的判定。
4. **脱敏函数**：`-P` 后元素被遮蔽，其他参数不受影响。
5. **FRU 二进制编解码**：解析→编辑→重建后 checksum 正确，往返一致。
6. **Hook 保证执行**：写失败/panic 时 post-hook 仍触发（可用 mock 注入失败）。

- 纯逻辑放 `#[cfg(test)] mod tests` 紧邻代码；跨模块集成测试放 `tests/`。
- 涉及真实 BMC 的测试标 `#[ignore]`，默认不在 CI 跑。

---

## 提交前检查

```bash
cargo fmt --check
cargo clippy -- -D warnings
cargo test
```

三者全绿才可提交。`clippy` 警告按错误处理。

---

## 代码评审清单

- [ ] 所有 ipmitool 调用是 argv 数组、无 shell？
- [ ] 密码在日志/预览/错误里已脱敏？
- [ ] 危险写路径有备份→校验→保证锁回？
- [ ] 命令构造/profile/校验有对应单测？
- [ ] 注释与文档为中文？
