# FRU 二进制编解码契约（后端，离线 bin）

> PR4a/PR4b 落地。源码：`src-tauri/src/core/fru_binary.rs`，IPC 在 `commands/mod.rs`。
> 格式权威细节见 `research/fru-binary-format.md`（IPMI Platform Management FRU Information
> Storage Definition）。

---

## 数据模型

```rust
struct FruImage {
    internal_use: Option<Vec<u8>>,   // 不透明，原样保留
    chassis: Option<ChassisArea>,    // { chassis_type: u8, fields: Vec<Field> }
    board:   Option<BoardArea>,      // { lang, mfg_minutes(自1996分钟,0=未指定), fields }
    product: Option<ProductArea>,    // { lang, fields }
    multirecord: Option<Vec<u8>>,    // 不透明，原样保留
}
struct Field { type_code: u8, value: String }  // type_code: 0 binary/1 BCD/2 6bit/3 8bit ASCII
```

---

## 核心不变量（务必维持）

1. **往返一致**：`decode(encode(x)) == x`（已有单测 `roundtrip_decode_encode_decode`）。改任何
   编解码逻辑后此测试必须仍过。
2. **checksum 两补**：区内所有字节（含 checksum）求和 ≡ 0 mod 256。`zero_checksum(region)` 算值，
   `checksum_ok(area)` 验证。Common Header 与每个区各一个 checksum（区的最后一字节）。
3. **8 字节对齐**：区偏移（Common Header 字节 1-5）与区长度（区字节 1）都以 **8 字节为单位**
   （存的是 `/8` 的值）；区尾补 `0x00` 到 8 倍数，checksum 为最后一字节。
4. **字段表哨兵**：字段以 type/length 字节前导（高 2 位类型 / 低 6 位长度）；`0xC1` 为字段表
   结束哨兵，解码遇到即停。
5. **写出统一 type 3**（8-bit ASCII，`0xC0|len`）：`encode` 不论原 type_code 一律按 ASCII 重写
   （`set_field` 也把 type_code 归 3）；解码仍支持 0/1/2/3 四种读。
6. **不透明区原样保留**：Internal Use / MultiRecord 作为字节块保留，不解析、不改动，保证往返。

> **Gotcha**：`0xC1` 既是"type 3, len 1"又是结束哨兵——本实现把首个 `0xC1` 当结束，不发长度 1 的
> type-3 字段。Chassis Type 是裸字节（非 type/length）。制造时间 3 字节小端，0 = 未指定。

---

## 按 (section,index) 编辑

`FruImage::get_field(section, index)` / `set_field(section, index, value)`，index 是该区
**字段位置序**（映射 REQUIREMENTS §1.3）：

- set 规则：字段已存在→原地改值（type_code 归 3）；index == 当前字段数→末尾追加；index 跳空→
  报 `InvalidArgument`（离线 bin 不支持中间留洞）。

---

## IPC（`commands/mod.rs`）

| command | 入参 | 返回 |
|---|---|---|
| `decode_fru_bin` | `bytes: Vec<u8>` | `FruImageDto`（三区 + 每区字段 {value,type_code}，不透明区为字节数组） |
| `encode_fru_bin` | `image: FruImageDto` | `Vec<u8>`（重算长度/pad/checksum） |

- DTO（`FruImageDto`/`ChassisDto`/`BoardDto`/`ProductDto`/`FieldDto`）在 commands 层桥接 core 类型，
  避免给 core 类型耦合 serde。前端传字节数组（`number[]`）。
- 文件读写在前端用 **tauri-plugin-dialog**（选/存路径）+ **tauri-plugin-fs**（readFile/writeFile）。
  需 capabilities：`dialog:default`、`fs:default`、`fs:allow-read-file`、`fs:allow-write-file`。

---

## 常见错误

- ❌ 改编解码后不跑往返测试 —— 必跑 `cargo test fru_binary`。
- ❌ 用 `repeat_n`/`vec` 等 1.82+ API（项目 MSRV 1.77，clippy 会拦）——用 `Vec::resize` 补 pad。
- ❌ 把 Chassis Type 当 type/length 字段解析（它是裸字节）。
- ❌ 算长度字节时忘了 checksum 占 1 字节（pad 到 `(body+1)` 为 8 倍数）。
- ❌ 丢弃 Internal Use / MultiRecord —— 必须原样保留，否则往返失败、设备其它数据丢失。
