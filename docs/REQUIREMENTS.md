# FRUBench - 需求输入

FRUBench 是一款桌面端 FRU 操作工具，用于替代工程师直接敲 `ipmitool` 命令和维护脚本来读写服务器 FRU 信息（机箱、主板、产品的序列号、资产标签、料号等）。

它把 FRU 这类高风险操作收敛成一条可确认、可备份、可校验、可回退的本地流程：连接 BMC 后读取 FRU，在界面里查看和编辑字段，写入前先看清将要执行的命令并自动备份，写入后自动读回校验。工具按不同 BMC profile（华为 iBMC、OpenBMC、A+X、HuaKun、generic 等）自动选用对应的读写命令和写保护解锁/锁回流程，并支持离线 bin 文件的导入、编辑、导出与整块写回。

除了单机操作，工具还提供批量刷写能力：通过 CSV 或模板一次性对一批主机执行 FRU 写入，统一调度任务队列，逐机备份、写入、读回校验，并记录每台的成功/失败结果，便于产线和批量维护场景下的大规模刷写与失败重试。

核心闭环：连接 BMC → 读取 FRU → 查看/编辑字段 → 预演命令 → 写前备份 → 写入 → 读回校验

## 1. 命令清单（完整）

`<base>` 为基础参数，结构化传参，不拼 shell 字符串：

```bash
ipmitool -H <host> -I lanplus -C <cipher> -U <user> -P <password>
```

### 1.1 Profile 总览

| Profile | 字段写入 | 整块写入 | Hook/接口 | 默认 Cipher |
|---|---|---|---|---|
| huawei-ibmc | OEM raw `0x30 0x90` | `fru write` | OEM commit `0x06` | 17 |
| openubmc | OEM raw `0x30 0x90` | `fru write` | OEM commit `0x06` | 17 |
| openbmc | `fru edit field` | `fru write` | 无 | 3 |
| openbmc-ax | `fru edit field` | `fru write` | IPMI raw 解锁/锁回 | 3 |
| openbmc-huakun | `fru edit field` | `fru write` | Redfish OEM + GPIO | 3 |
| generic | `fru edit field` | `fru write` | 无 | 3 |

### 1.2 通用读取命令（全 profile）

| 功能 | 命令 |
|---|---|
| 探测 ipmitool | `ipmitool -V` |
| 测试连接 | `<base> mc info` |
| 列举 FRU 槽 | `<base> fru print` |
| 读取 FRU 整块 | `<base> fru read <fru_id> <tmpfile>` |
| 文本读取 FRU | `<base> fru print <fru_id>` |
| 整块写入 FRU | `<base> fru write <fru_id> <bin-file>` |

### 1.3 标准 OpenBMC/Generic 字段写

适用：`openbmc`、`openbmc-ax`、`openbmc-huakun`、`generic`

```bash
<base> fru edit <fru_id> field <section> <index> "<value>"
```

section：`c`=Chassis、`b`=Board、`p`=Product

| 字段 | section | index |
|---|---|---|
| Chassis Part Number | c | 0 |
| Chassis Serial | c | 1 |
| Board Mfg | b | 0 |
| Board Product | b | 1 |
| Board Serial | b | 2 |
| Board Part Number | b | 3 |
| Board FRU File ID | b | 4 |
| Board Extra 1 | b | 5 |
| Board Extra 2 | b | 6 |
| Product Manufacturer | p | 0 |
| Product Name | p | 1 |
| Product Part Number | p | 2 |
| Product Version | p | 3 |
| Product Serial | p | 4 |
| Product Asset Tag | p | 5 |
| Product FRU File ID | p | 6 |
| Product Extra 1 | p | 7 |
| Product Extra 2 | p | 8 |

限制：通常只能改已存在且非空字段；新增/扩展字段/大结构变化用整块写。

### 1.4 华为 iBMC/OpenUBMC OEM raw 字段写

适用：`huawei-ibmc`、`openubmc`

| 功能 | 命令 |
|---|---|
| 清事务 | `<base> raw 0x30 0x90 0x03 <fru_id> 0xaa` |
| 写字段 | `<base> raw 0x30 0x90 0x04 <fru_id> <area> <field> 0x00 <len> <data...>` |
| 读字段 | `<base> raw 0x30 0x90 0x05 <fru_id> <area> <field> 0x00 0xff` |
| 提交事务 | `<base> raw 0x30 0x90 0x06 <fru_id> 0xaa` |

写入顺序：

```text
可选 0x03 清事务 -> 多条 0x04 写字段 -> 必须 0x06 提交事务
```

Area/Field：

| Area | 名称 | Field | 字段 |
|---|---|---|---|
| 1 | Chassis Info | 0 | type |
| 1 | Chassis Info | 1 | part number |
| 1 | Chassis Info | 2 | serial |
| 1 | Chassis Info | 3 | extend/custom |
| 2 | Board Info | 0 | mfg time |
| 2 | Board Info | 1 | manufacturer |
| 2 | Board Info | 2 | product name |
| 2 | Board Info | 3 | serial |
| 2 | Board Info | 4 | part number |
| 2 | Board Info | 5 | fru file id |
| 2 | Board Info | 6 | extend/custom |
| 3 | Product Info | 0 | manufacturer |
| 3 | Product Info | 1 | product name |
| 3 | Product Info | 2 | part number |
| 3 | Product Info | 3 | version |
| 3 | Product Info | 4 | serial |
| 3 | Product Info | 5 | asset tag |
| 3 | Product Info | 6 | fru file id |
| 3 | Product Info | 7 | extend/custom |
| 5 | Huawei Overview | 0 | vendor/BMC version/build 等 |
| 6 | Huawei System Info | 0 | manufacturer |
| 6 | Huawei System Info | 1 | product |
| 6 | Huawei System Info | 2 | version |
| 6 | Huawei System Info | 3 | serial |

### 1.5 OpenBMC A+X 写保护 Hook

适用：`openbmc-ax`。Mode A 和 Mode B 都要执行，Post-write 必须 `must_run_on_failure=true`。

```bash
# Pre-write
<base> raw 0x3a 0x16 0x00
<base> raw 0x3a 0x11 0x03 148
<base> raw 0x3a 0x11 0x04 148

# Post-write
<base> raw 0x3a 0x11 0x05 148
<base> raw 0x3a 0x11 0x02 148
<base> raw 0x3a 0x16 0x01
```

### 1.6 OpenBMC HuaKun 写保护 Hook

适用：`openbmc-huakun`。FRU 数据读写仍用标准 IPMI：

```bash
<base> fru edit <fru_id> field <section> <index> "<value>"
<base> fru write <fru_id> <bin-file>
```

写保护接口：

| fru_id | 阶段 | 接口 |
|---|---|---|
| 0 主板 | Pre | `POST https://<bmc>/redfish/v1/Chassis/1/Oem/.../writeRegister` |
| 1 BMC 板 | Pre | `<base> raw 0x3a 0x12 <gpio> 0x00` |
| 1 BMC 板 | Post | `<base> raw 0x3a 0x12 <gpio> 0x01` |

Redfish：先 GET 取 ETag → POST 带 `If-Match: <ETag>`；支持自签证书开关；仅用于解锁写保护，不做 FRU 数据读写。

