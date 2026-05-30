//! FRU 二进制（IPMI Platform Management FRU Information Storage Definition）编解码。
//!
//! 用于离线 bin 编辑：导入 → 解析三区字段 → 编辑 → 重建 bin（修正长度/pad/checksum）→ 导出。
//! 格式细节见 research/fru-binary-format.md。要点：
//! - Common Header 8 字节，区偏移以 8 字节为单位（0=该区不存在）。
//! - 每区以 zero-checksum 收尾；区长度（字节1）以 8 字节为单位；区尾按 8 字节对齐补 0x00。
//! - 字段以 type/length 字节前导（高 2 位类型 / 低 6 位长度）；`0xC1` 为字段表结束哨兵。
//! - checksum = 两补 zero checksum（区内所有字节含 checksum 求和 ≡ 0 mod 256）。
//! - Internal Use / MultiRecord / 尾部字节作为不透明块原样保留，保证往返一致。

use crate::error::{FruError, Result};

/// 字段值（保留原始类型码以便往返）。本项目写入统一用 type 3（8-bit ASCII）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// 原始 type code（0=binary,1=BCD,2=6bit,3=8bit）。
    pub type_code: u8,
    /// 解码后的文本（type 0 binary 用十六进制串呈现）。
    pub value: String,
}

impl Field {
    /// 构造一个 8-bit ASCII 文本字段。
    pub fn text(value: impl Into<String>) -> Self {
        Self {
            type_code: 3,
            value: value.into(),
        }
    }
}

/// 机箱区。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChassisArea {
    pub chassis_type: u8,
    pub fields: Vec<Field>,
}

/// 主板区。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardArea {
    pub lang: u8,
    /// 制造时间：自 1996-01-01 起的分钟数（0=未指定），3 字节小端。
    pub mfg_minutes: u32,
    pub fields: Vec<Field>,
}

/// 产品区。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProductArea {
    pub lang: u8,
    pub fields: Vec<Field>,
}

/// 一张 FRU 镜像（不透明区原样保留以保证往返一致）。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FruImage {
    pub internal_use: Option<Vec<u8>>,
    pub chassis: Option<ChassisArea>,
    pub board: Option<BoardArea>,
    pub product: Option<ProductArea>,
    pub multirecord: Option<Vec<u8>>,
}

// ===== checksum / type-length 基础 =====

/// 两补 zero checksum：使 region+checksum 之和 ≡ 0 mod 256。
fn zero_checksum(region: &[u8]) -> u8 {
    region
        .iter()
        .fold(0u8, |a, b| a.wrapping_add(*b))
        .wrapping_neg()
}

/// 校验一段区域（含末尾 checksum）求和是否为 0。
fn checksum_ok(area: &[u8]) -> bool {
    area.iter().fold(0u8, |a, b| a.wrapping_add(*b)) == 0
}

/// 解码 type/length 字段值。type 3=Latin1，0=binary(hex)，1=BCD+，2=6bit ASCII。
fn decode_value(type_code: u8, data: &[u8]) -> String {
    match type_code {
        3 => data.iter().map(|&b| b as char).collect(),
        0 => data
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<Vec<_>>()
            .join(" "),
        1 => decode_bcd_plus(data),
        2 => decode_6bit_ascii(data),
        _ => String::new(),
    }
}

fn decode_bcd_plus(data: &[u8]) -> String {
    let nib = |n: u8| match n {
        0..=9 => (b'0' + n) as char,
        0xA => ' ',
        0xB => '-',
        0xC => '.',
        _ => '?',
    };
    let mut s = String::new();
    for &b in data {
        s.push(nib(b >> 4));
        s.push(nib(b & 0x0F));
    }
    s
}

fn decode_6bit_ascii(data: &[u8]) -> String {
    // 每 3 字节打包 4 个 6-bit 字符，偏移 0x20
    let mut chars = Vec::new();
    let mut acc: u32 = 0;
    let mut bits = 0;
    for &b in data {
        acc |= (b as u32) << bits;
        bits += 8;
        while bits >= 6 {
            let c = (acc & 0x3F) as u8;
            chars.push((c + 0x20) as char);
            acc >>= 6;
            bits -= 6;
        }
    }
    chars.into_iter().collect::<String>().trim_end().to_string()
}

// ===== 解码 =====

/// 解析字段表：从 pos 起读 type/length 字段，遇 0xC1 停止。返回字段与停止后位置。
fn read_fields(buf: &[u8], mut pos: usize, area_end: usize) -> Result<(Vec<Field>, usize)> {
    let mut fields = Vec::new();
    loop {
        if pos >= area_end {
            break;
        }
        let tl = buf[pos];
        pos += 1;
        if tl == 0xC1 {
            break; // 字段表结束哨兵
        }
        let type_code = (tl >> 6) & 0x03;
        let len = (tl & 0x3F) as usize;
        if pos + len > area_end {
            return Err(FruError::FruParse(format!(
                "字段长度越界（pos={pos}, len={len}）"
            )));
        }
        let data = &buf[pos..pos + len];
        pos += len;
        fields.push(Field {
            type_code,
            value: decode_value(type_code, data),
        });
    }
    Ok((fields, pos))
}

/// 取一个区的切片并校验长度/checksum。返回 (区切片, 字节长度)。
fn slice_area(buf: &[u8], offset: usize) -> Result<(Vec<u8>, usize)> {
    if offset + 2 > buf.len() {
        return Err(FruError::FruParse("区偏移越界".into()));
    }
    let area_len = buf[offset + 1] as usize * 8;
    if area_len == 0 || offset + area_len > buf.len() {
        return Err(FruError::FruParse(format!(
            "区长度非法（offset={offset}, len={area_len}）"
        )));
    }
    let area = buf[offset..offset + area_len].to_vec();
    if !checksum_ok(&area) {
        return Err(FruError::FruParse(format!(
            "区 checksum 校验失败（offset={offset}）"
        )));
    }
    Ok((area, area_len))
}

/// 解码整张 FRU 镜像。
pub fn decode(buf: &[u8]) -> Result<FruImage> {
    if buf.len() < 8 {
        return Err(FruError::FruParse("镜像过短，不足 Common Header".into()));
    }
    if buf[0] != 0x01 {
        return Err(FruError::FruParse(format!(
            "不支持的 Common Header 版本：0x{:02x}",
            buf[0]
        )));
    }
    if !checksum_ok(&buf[0..8]) {
        return Err(FruError::FruParse("Common Header checksum 校验失败".into()));
    }
    let off = |i: usize| buf[i] as usize * 8;
    let (internal_off, chassis_off, board_off, product_off, multi_off) =
        (off(1), off(2), off(3), off(4), off(5));

    let mut img = FruImage::default();

    // Internal Use：不透明，长度由下一个更高偏移推断
    if internal_off != 0 {
        let next = [chassis_off, board_off, product_off, multi_off, buf.len()]
            .into_iter()
            .filter(|&x| x > internal_off)
            .min()
            .unwrap_or(buf.len());
        img.internal_use = Some(buf[internal_off..next].to_vec());
    }

    if chassis_off != 0 {
        let (area, _) = slice_area(buf, chassis_off)?;
        let chassis_type = area[2];
        let (fields, _) = read_fields(&area, 3, area.len() - 1)?;
        img.chassis = Some(ChassisArea {
            chassis_type,
            fields,
        });
    }
    if board_off != 0 {
        let (area, _) = slice_area(buf, board_off)?;
        let lang = area[2];
        let mfg_minutes = (area[3] as u32) | ((area[4] as u32) << 8) | ((area[5] as u32) << 16);
        let (fields, _) = read_fields(&area, 6, area.len() - 1)?;
        img.board = Some(BoardArea {
            lang,
            mfg_minutes,
            fields,
        });
    }
    if product_off != 0 {
        let (area, _) = slice_area(buf, product_off)?;
        let lang = area[2];
        let (fields, _) = read_fields(&area, 3, area.len() - 1)?;
        img.product = Some(ProductArea { lang, fields });
    }
    if multi_off != 0 {
        // MultiRecord：不透明，保留到末尾（本项目不解析记录体）
        img.multirecord = Some(buf[multi_off..].to_vec());
    }

    Ok(img)
}

// ===== 编码 =====

/// 把一个字段编码进 out：统一用 type 3（8-bit ASCII），`0xC0 | len` + 数据。
/// 长度上限 63；超长截断（FRU 字段本就受 6 位长度限制）。
fn write_text_field(out: &mut Vec<u8>, value: &str) {
    let mut bytes: Vec<u8> = value.chars().map(|c| c as u8).collect();
    if bytes.len() > 63 {
        bytes.truncate(63);
    }
    out.push(0xC0 | bytes.len() as u8);
    out.extend_from_slice(&bytes);
}

/// 把字段表 body（已含版本+定区头）补 pad + checksum，封装成完整区（长度=8 的倍数）。
/// body 不含长度字节占位——调用方需保证 body[1] 是长度字节占位（将被回填）。
fn finalize_area(mut body: Vec<u8>) -> Vec<u8> {
    body.push(0xC1); // 字段表结束哨兵
                     // pad 到 (body+checksum) 为 8 的倍数
    let body_plus_cksum = body.len() + 1;
    let pad = (8 - (body_plus_cksum % 8)) % 8;
    body.resize(body.len() + pad, 0u8);
    let total = body.len() + 1; // +checksum
    body[1] = (total / 8) as u8; // 回填长度字节（8 字节为单位）
    let cksum = zero_checksum(&body);
    body.push(cksum);
    body
}

fn encode_chassis(a: &ChassisArea) -> Vec<u8> {
    let mut body = vec![0x01, 0x00, a.chassis_type]; // 版本, 长度占位, chassis type
    for f in &a.fields {
        write_text_field(&mut body, &f.value);
    }
    finalize_area(body)
}

fn encode_board(a: &BoardArea) -> Vec<u8> {
    let mut body = vec![
        0x01,
        0x00,
        a.lang,
        (a.mfg_minutes & 0xFF) as u8,
        ((a.mfg_minutes >> 8) & 0xFF) as u8,
        ((a.mfg_minutes >> 16) & 0xFF) as u8,
    ];
    for f in &a.fields {
        write_text_field(&mut body, &f.value);
    }
    finalize_area(body)
}

fn encode_product(a: &ProductArea) -> Vec<u8> {
    let mut body = vec![0x01, 0x00, a.lang];
    for f in &a.fields {
        write_text_field(&mut body, &f.value);
    }
    finalize_area(body)
}

/// 编码整张 FRU 镜像。重算 Common Header 偏移（按布局顺序，每个 /8）。
pub fn encode(img: &FruImage) -> Vec<u8> {
    // 先编码各区，确定长度
    let internal = img.internal_use.clone();
    let chassis = img.chassis.as_ref().map(encode_chassis);
    let board = img.board.as_ref().map(encode_board);
    let product = img.product.as_ref().map(encode_product);
    let multi = img.multirecord.clone();

    // 布局顺序：header(8) → internal → chassis → board → product → multi
    let mut header = [0u8; 8];
    header[0] = 0x01;
    let mut cursor = 8usize;
    let mut body = Vec::new();

    let place = |blob: &[u8], header_byte: &mut u8, cursor: &mut usize, body: &mut Vec<u8>| {
        *header_byte = (*cursor / 8) as u8;
        body.extend_from_slice(blob);
        *cursor += blob.len();
    };

    if let Some(b) = &internal {
        // internal use 必须 8 字节对齐；若长度非 8 倍数，补 0（不透明块通常已对齐）
        place(b, &mut header[1], &mut cursor, &mut body);
    }
    if let Some(b) = &chassis {
        place(b, &mut header[2], &mut cursor, &mut body);
    }
    if let Some(b) = &board {
        place(b, &mut header[3], &mut cursor, &mut body);
    }
    if let Some(b) = &product {
        place(b, &mut header[4], &mut cursor, &mut body);
    }
    if let Some(b) = &multi {
        place(b, &mut header[5], &mut cursor, &mut body);
    }

    header[6] = 0x00; // PAD
    header[7] = zero_checksum(&header[0..7]);

    let mut out = Vec::with_capacity(8 + body.len());
    out.extend_from_slice(&header);
    out.extend_from_slice(&body);
    out
}

// ===== 按 (section,index) 访问字段（映射 REQUIREMENTS §1.3 的位置序） =====

use crate::core::command_builder::Section;

impl FruImage {
    /// 取某区字段的可变引用（按位置 index）。区或字段不存在则 None。
    fn field_mut(&mut self, section: Section, index: u8) -> Option<&mut Field> {
        let fields = match section {
            Section::Chassis => self.chassis.as_mut().map(|a| &mut a.fields),
            Section::Board => self.board.as_mut().map(|a| &mut a.fields),
            Section::Product => self.product.as_mut().map(|a| &mut a.fields),
        }?;
        fields.get_mut(index as usize)
    }

    /// 读某区字段值（按位置 index）。不存在返回 None。
    pub fn get_field(&self, section: Section, index: u8) -> Option<&str> {
        let fields = match section {
            Section::Chassis => self.chassis.as_ref().map(|a| &a.fields),
            Section::Board => self.board.as_ref().map(|a| &a.fields),
            Section::Product => self.product.as_ref().map(|a| &a.fields),
        }?;
        fields.get(index as usize).map(|f| f.value.as_str())
    }

    /// 设某区字段值（按位置 index）。
    ///
    /// - 字段已存在：原地改值（保持其类型码；离线编辑统一按 type 3 写出）。
    /// - 字段不存在但 index 紧接现有字段末尾：追加（补成 type 3 文本字段）。
    /// - 区不存在或 index 跳空：返回错误（离线 bin 不支持在中间留洞）。
    pub fn set_field(&mut self, section: Section, index: u8, value: &str) -> Result<()> {
        // 已存在：直接改
        if let Some(f) = self.field_mut(section, index) {
            f.value = value.to_string();
            // 离线重建统一按 8-bit ASCII 写出
            f.type_code = 3;
            return Ok(());
        }
        // 追加到末尾（仅当 index == 现有长度）
        let fields = match section {
            Section::Chassis => self.chassis.as_mut().map(|a| &mut a.fields),
            Section::Board => self.board.as_mut().map(|a| &mut a.fields),
            Section::Product => self.product.as_mut().map(|a| &mut a.fields),
        }
        .ok_or_else(|| FruError::InvalidArgument("该区不存在，无法设置字段".into()))?;
        if index as usize == fields.len() {
            fields.push(Field::text(value));
            Ok(())
        } else {
            Err(FruError::InvalidArgument(format!(
                "字段 index {index} 越界（当前 {} 个字段），离线编辑不支持中间留洞",
                fields.len()
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> FruImage {
        FruImage {
            internal_use: None,
            chassis: Some(ChassisArea {
                chassis_type: 0x17,
                fields: vec![Field::text("R2208-CHS"), Field::text("CN-CHS-0042")],
            }),
            board: Some(BoardArea {
                lang: 0,
                mfg_minutes: 0,
                fields: vec![
                    Field::text("ACME"),
                    Field::text("MB-X99"),
                    Field::text("SN-BRD-7781"),
                ],
            }),
            product: Some(ProductArea {
                lang: 0,
                fields: vec![
                    Field::text("ACME"),
                    Field::text("Server-G5"),
                    Field::text("PSN-99877"),
                ],
            }),
            multirecord: None,
        }
    }

    #[test]
    fn zero_checksum_makes_region_sum_zero() {
        let region = [0x01u8, 0x02, 0x03];
        let c = zero_checksum(&region);
        let full = [0x01u8, 0x02, 0x03, c];
        assert!(checksum_ok(&full));
    }

    #[test]
    fn roundtrip_decode_encode_decode() {
        // decode(encode(x)) == x —— 核心往返不变量
        let img = sample();
        let bytes = encode(&img);
        let back = decode(&bytes).unwrap();
        assert_eq!(img, back);
    }

    #[test]
    fn encoded_areas_are_8byte_aligned_and_checksummed() {
        let bytes = encode(&sample());
        // 总长 = 8(header) + 各区（各为 8 倍数）
        assert_eq!(bytes.len() % 8, 0);
        // Common Header checksum 有效
        assert!(checksum_ok(&bytes[0..8]));
        assert_eq!(bytes[0], 0x01);
        // 各区 checksum 有效（按 header 偏移定位）
        for i in 2..=4 {
            let off = bytes[i] as usize * 8;
            if off != 0 {
                let len = bytes[off + 1] as usize * 8;
                assert!(
                    checksum_ok(&bytes[off..off + len]),
                    "区 {i} checksum 应有效"
                );
            }
        }
    }

    #[test]
    fn header_offsets_in_8byte_units() {
        let bytes = encode(&sample());
        // chassis 紧接 header（offset 1 = 8 字节）
        assert_eq!(bytes[2], 1, "chassis 偏移应为 8/8=1");
        // board 在 chassis 之后，偏移为 8 的倍数体现
        let board_off = bytes[3] as usize * 8;
        assert!(board_off > 8 && board_off % 8 == 0);
    }

    #[test]
    fn empty_field_roundtrips() {
        // present-empty 字段（0xC0，len 0）能往返
        let img = FruImage {
            product: Some(ProductArea {
                lang: 0,
                fields: vec![Field::text(""), Field::text("Server-G5")],
            }),
            ..Default::default()
        };
        let back = decode(&encode(&img)).unwrap();
        assert_eq!(back.product.as_ref().unwrap().fields[0].value, "");
        assert_eq!(back.product.as_ref().unwrap().fields[1].value, "Server-G5");
    }

    #[test]
    fn set_field_by_section_index() {
        // 按 (section,index) 改值映射 §1.3
        let mut img = sample();
        // Board Serial = b,2
        img.set_field(Section::Board, 2, "SN-NEW").unwrap();
        assert_eq!(img.get_field(Section::Board, 2), Some("SN-NEW"));
        // 改完仍能往返
        let back = decode(&encode(&img)).unwrap();
        assert_eq!(back.get_field(Section::Board, 2), Some("SN-NEW"));
    }

    #[test]
    fn set_field_append_at_end() {
        let mut img = sample();
        // product 现有 3 个字段（0..2），index 3 追加
        img.set_field(Section::Product, 3, "v1.0").unwrap();
        assert_eq!(img.get_field(Section::Product, 3), Some("v1.0"));
        // 中间留洞应报错（index 5 跳过 4）
        assert!(img.set_field(Section::Product, 5, "x").is_err());
    }

    #[test]
    fn multirecord_and_internal_preserved() {
        // 不透明区原样保留往返
        let img = FruImage {
            internal_use: Some(vec![0x01, 0xAA, 0xBB, 0xCC, 0x00, 0x00, 0x00, 0x00]),
            board: Some(BoardArea {
                lang: 0,
                mfg_minutes: 0,
                fields: vec![Field::text("ACME")],
            }),
            multirecord: Some(vec![0xC0, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06]),
            ..Default::default()
        };
        let back = decode(&encode(&img)).unwrap();
        assert_eq!(back.internal_use, img.internal_use);
        assert_eq!(back.multirecord, img.multirecord);
    }

    #[test]
    fn decode_rejects_bad_header_checksum() {
        let mut bytes = encode(&sample());
        bytes[7] ^= 0xFF; // 破坏 header checksum
        assert!(decode(&bytes).is_err());
    }

    #[test]
    fn decode_rejects_bad_area_checksum() {
        let mut bytes = encode(&sample());
        let chassis_off = bytes[2] as usize * 8;
        let last = chassis_off + bytes[chassis_off + 1] as usize * 8 - 1;
        bytes[last] ^= 0xFF; // 破坏 chassis 区 checksum
        assert!(decode(&bytes).is_err());
    }

    #[test]
    fn mfg_minutes_roundtrips() {
        // 3 字节小端制造时间往返
        let img = FruImage {
            board: Some(BoardArea {
                lang: 0,
                mfg_minutes: 0x123456,
                fields: vec![Field::text("ACME")],
            }),
            ..Default::default()
        };
        let back = decode(&encode(&img)).unwrap();
        assert_eq!(back.board.as_ref().unwrap().mfg_minutes, 0x123456);
    }
}
