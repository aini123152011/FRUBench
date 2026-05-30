# Research: IPMI Platform Management FRU Information Storage Definition (binary format)

- **Query**: Precise, implementation-ready byte layout of the IPMI FRU binary format for a Rust encoder/decoder
- **Scope**: external (IPMI FRU spec knowledge) + internal mapping to `docs/REQUIREMENTS.md` §1.3
- **Date**: 2026-05-29
- **Source spec**: *Platform Management FRU Information Storage Definition*, v1.0 (Document Revision 1.3, 2013). Synthesized from spec knowledge; items I could not re-verify against the live document are marked **[VERIFY]**.

> NOTE: The exa web-search tools were unavailable in this environment, so the figures below come from spec knowledge, not a fresh fetch. The structural facts (header layout, type/length encoding, zero-checksum) are stable across spec revisions; the **[VERIFY]** tags mark the few details worth confirming against the PDF or against `ipmitool`'s `lib/ipmi_fru.c` before relying on them.

## Findings

### 0. Big picture / layout model

A FRU image is a flat byte array stored in an EEPROM (typical sizes 256 / 2048 / 8192 bytes). It begins with an 8-byte **Common Header** whose bytes are *offsets* (in 8-byte units) to up to five optional areas:

```
+0   Common Header (8 bytes, fixed)
...  Internal Use Area      (raw, optional)
...  Chassis Info Area      (type/length fields, optional)
...  Board Info Area        (type/length fields, optional)
...  Product Info Area      (type/length fields, optional)
...  MultiRecord Area       (record list, optional)
```

Key invariants used everywhere:

- **All multi-area offsets and all area lengths are expressed in multiples of 8 bytes.** A byte value of `N` means `N * 8` bytes.
- **Every area (and the header) ends with a "zero checksum" byte.**
- **Each area is zero-padded so its total size is a multiple of 8 bytes**, with the checksum as the very last byte.
- Areas need not be contiguous and need not appear in order; the only requirement is the offsets point at valid, non-overlapping regions. In practice tools emit them in header order with no gaps.

---

### 1. Common Header (8 bytes, always at offset 0)

| Byte | Field | Value / meaning |
|---|---|---|
| 0 | Format Version | bits 7:4 reserved = `0000`, bits 3:0 = format version = `0001b`. Whole byte = **`0x01`**. |
| 1 | Internal Use Area offset | starting offset / 8. `0x00` = area **not present**. |
| 2 | Chassis Info Area offset | starting offset / 8. `0x00` = not present. |
| 3 | Board Info Area offset | starting offset / 8. `0x00` = not present. |
| 4 | Product Info Area offset | starting offset / 8. `0x00` = not present. |
| 5 | MultiRecord Area offset | starting offset / 8. `0x00` = not present. |
| 6 | PAD | always `0x00`. |
| 7 | Common Header Checksum | zero checksum over bytes 0..6 (see §6). |

- **"Area not present" rule**: a zero offset means that area does not exist in the image. Offset `0x00` is unambiguous because the Common Header itself occupies bytes 0–7, so no real area can ever start at byte offset 0.
- To get a byte offset: `area_byte_offset = header[i] * 8`.
- Decoder must reject a header whose checksum does not validate (sum of bytes 0..7 mod 256 != 0).

---

### 1a. Internal Use Area (raw, optional)

| Byte | Field | Meaning |
|---|---|---|
| 0 | Format Version | `0x01` (bits 3:0). |
| 1..N | Data | opaque, board-specific raw bytes. |

- **Has no length byte and no checksum of its own.** Its size is implied by the next area's offset (or end of FRU). FRUBench should treat it as an opaque blob: read from its offset up to the next-higher non-zero offset and round-trip it unchanged. [VERIFY] (length is inferred, not stored in the area).

---

### 2. Chassis Info Area (type/length fields)

| Byte | Field | Meaning |
|---|---|---|
| 0 | Format Version | `0x01`. |
| 1 | Area Length | in 8-byte multiples. Total area bytes = `len * 8`. |
| 2 | Chassis Type | enum per *SMBIOS System Enclosure or Chassis Types* table (e.g. `0x17`=Rack Mount, `0x03`=Desktop). **Single binary byte, NOT type/length encoded.** |
| 3.. | Chassis Part Number | TYPE/LENGTH field (§5). |
| .. | Chassis Serial Number | TYPE/LENGTH field. |
| .. | Custom fields (0..n) | additional TYPE/LENGTH fields. |
| .. | `0xC1` | **end-of-fields** sentinel (§5). |
| .. | `0x00` pad | zero or more, to reach the 8-byte multiple. |
| last | Checksum | zero checksum over the whole area (§6). |

Field order (fixed): **Part Number → Serial Number → custom… → 0xC1**.

---

### 3. Board Info Area (type/length fields)

| Byte | Field | Meaning |
|---|---|---|
| 0 | Format Version | `0x01`. |
| 1 | Area Length | in 8-byte multiples. |
| 2 | Language Code | see §9. |
| 3 | Mfg Date/Time, LS byte | 24-bit little-endian, minutes since 1996-01-01 00:00 (§9). |
| 4 | Mfg Date/Time, mid byte | |
| 5 | Mfg Date/Time, MS byte | |
| 6.. | Board Manufacturer | TYPE/LENGTH field. |
| .. | Board Product Name | TYPE/LENGTH field. |
| .. | Board Serial Number | TYPE/LENGTH field. |
| .. | Board Part Number | TYPE/LENGTH field. |
| .. | FRU File ID | TYPE/LENGTH field. |
| .. | Custom fields (0..n) | additional TYPE/LENGTH fields. |
| .. | `0xC1` | end-of-fields sentinel. |
| .. | `0x00` pad | to 8-byte multiple. |
| last | Checksum | zero checksum over the area. |

Field order (fixed): **Manufacturer → Product Name → Serial Number → Part Number → FRU File ID → custom… → 0xC1**.

> Mfg Date/Time is **3 bytes little-endian**, value = minutes elapsed since 00:00 1996-01-01 UTC. A stored value of `0x000000` = **"unspecified"** (`ipmitool` prints it as such; do not interpret as a real 1996 timestamp).

---

### 4. Product Info Area (type/length fields)

| Byte | Field | Meaning |
|---|---|---|
| 0 | Format Version | `0x01`. |
| 1 | Area Length | in 8-byte multiples. |
| 2 | Language Code | see §9. |
| 3.. | Product Manufacturer | TYPE/LENGTH field. |
| .. | Product Name | TYPE/LENGTH field. |
| .. | Product Part/Model Number | TYPE/LENGTH field. |
| .. | Product Version | TYPE/LENGTH field. |
| .. | Product Serial Number | TYPE/LENGTH field. |
| .. | Asset Tag | TYPE/LENGTH field. |
| .. | FRU File ID | TYPE/LENGTH field. |
| .. | Custom fields (0..n) | additional TYPE/LENGTH fields. |
| .. | `0xC1` | end-of-fields sentinel. |
| .. | `0x00` pad | to 8-byte multiple. |
| last | Checksum | zero checksum over the area. |

Field order (fixed): **Manufacturer → Name → Part/Model Number → Version → Serial Number → Asset Tag → FRU File ID → custom… → 0xC1**.

---

### 4a. MultiRecord Area (out of scope for field editing)

A linked list of records, each with a 5-byte record header (Record Type ID, end-of-list flag + version, record length, record checksum, header checksum) followed by the record body. FRUBench's field editor does not decode record bodies, but the round-trip codec **must preserve this region byte-for-byte** if present. [VERIFY] exact header layout if MultiRecord editing is ever required.

---

### 5. TYPE/LENGTH byte encoding (the critical part)

Every variable string field in Chassis/Board/Product is preceded by exactly **one** TYPE/LENGTH byte:

```
 bit:  7 6 | 5 4 3 2 1 0
       type|     length (number of DATA bytes that follow, 0..63)
```

**Type code (bits 7:6):**

| Type | Bits | Meaning | Decode |
|---|---|---|---|
| 0 | `00` | Binary / unspecified | raw bytes; `ipmitool` shows hex. Used for non-text. |
| 1 | `01` | BCD plus | each nibble 0–9 → digit; nibble `0xA`=space, `0xB`=`-`, `0xC`=`.`; `D/E/F` reserved. 2 chars per data byte. |
| 2 | `10` | 6-bit ASCII, packed | text packed 4 chars per 3 bytes; offset by `0x20` (so stored `0` = `' '` (space), range `0x20`–`0x5F`). |
| 3 | `11` | 8-bit ASCII / Latin-1 | plain bytes, 1 char each. **This is what almost every tool writes.** |

**Length (bits 5:0):** number of *encoded data bytes following* the type/length byte (0–63), NOT the number of decoded characters. For type 3 (8-bit ASCII) they are equal. For type 2 (6-bit) the char count is `floor(len*8/6)` worth of packed data → `len` raw bytes hold `len*4/3` chars.

**The `0xC1` end-of-fields sentinel:**

- `0xC1` = type `11b` (8-bit ASCII), length `000001b` (1). On its own it would *look* like "a 1-byte ASCII field". The spec reserves this exact byte value as the **end-of-fields marker**: when a decoder reading the field list encounters a byte equal to `0xC1`, it stops — there are no more fields in this area, and the byte is consumed as the sentinel (no data follows it).
- This means a *real* 1-character 8-bit-ASCII field can never be encoded as `0xC1` followed by one data byte — that would be misread as end-of-fields. (In practice tools avoid the ambiguity because the sentinel is always written immediately where the field list ends; a genuine 1-char ASCII field is `0xC1`?  — **the spec resolves this by defining `0xC1` as the terminator, so a 1-char field is still written as `0xC1`+data and the *position* disambiguates.** [VERIFY] — safest interpretation: treat the FIRST byte that equals `0xC1` as the terminator, and never emit a genuine field whose type/length byte equals `0xC1`. ipmitool treats `0xC1` strictly as end-of-list.)
- **Practical rule for the encoder**: always write all real fields as type 3 with length 2..63, and write a single `0xC1` byte after the last field. Avoid emitting a length-1 type-3 field unless you confirm tool behavior; pad short values if needed. [VERIFY]

**Decode pseudocode:**

```text
fn read_fields(buf, mut pos, area_end):
    fields = []
    loop:
        if pos >= area_end: break          # safety
        tl = buf[pos]; pos += 1
        if tl == 0xC1: break               # end-of-fields sentinel
        typ = (tl >> 6) & 0x03
        len = tl & 0x3F
        data = buf[pos .. pos+len]; pos += len
        value = match typ {
            0 => Binary(data),                       # show as hex
            1 => decode_bcd_plus(data),
            2 => decode_6bit_ascii(data),            # len raw bytes -> chars
            3 => String::from_latin1(data),          # 1 byte = 1 char
        }
        fields.push(Field { typ, raw_len: len, value })
    return (fields, pos)   # pos now points just past 0xC1
```

**Encode (type 3, the common path):**

```text
fn write_text_field(out, s):              # 8-bit ASCII
    bytes = s.as_latin1_bytes()           # len must be 0..=63
    out.push(0xC0 | (bytes.len() as u8))  # type=11b, length=len
    out.extend(bytes)
# field list terminator:
out.push(0xC1)
```

`0xC0` = type 3, length 0 → a **present but empty** 8-bit-ASCII field (see §8).

---

### 6. Checksum algorithm (zero checksum)

Both the Common Header checksum and each area checksum use the **two's-complement "zero checksum"**: the checksum byte is chosen so that the 8-bit sum of *all bytes in the region, including the checksum byte itself*, is `0 mod 256`.

```text
fn zero_checksum(region_without_checksum: &[u8]) -> u8 {
    let s: u8 = region_without_checksum.iter().fold(0u8, |a, b| a.wrapping_add(*b));
    s.wrapping_neg()            // == (0u8.wrapping_sub(s)) == (256 - s) & 0xFF
}
```

- **Common Header checksum (byte 7)** = `zero_checksum(header[0..7])`.
- **Area checksum (last byte of area)** = `zero_checksum(area[0 .. area_len*8 - 1])`, i.e. over every byte of the area *except* the final checksum byte (the version byte, length byte, all fields, the `0xC1`, and all `0x00` pad bytes are included).

**Verify:** a region is valid iff `area.iter().fold(0u8, wrapping_add) == 0`.

---

### 7. Area length & padding

- After laying out version/length/(type-or-lang)/fields/`0xC1`, **pad with `0x00` until `(current_len + 1)` is a multiple of 8** (the `+1` reserves room for the checksum). Then append the checksum byte as the final byte.
- Concretely: let `body = bytes from version through 0xC1`. Total area must satisfy `total % 8 == 0` and `total = len_byte * 8`. So:
  ```text
  body_plus_cksum = body.len() + 1
  pad = (8 - (body_plus_cksum % 8)) % 8
  total = body.len() + pad + 1     # always multiple of 8
  len_byte = total / 8
  ```
- Write `len_byte` into area byte 1 **before** computing the checksum (it is part of the summed region).
- The checksum is always the **last byte** of the area; pad bytes come *before* it.

---

### 8. Empty vs absent fields (important for "show all fields")

There are two distinct states the codec must distinguish:

| State | On-wire representation | Meaning |
|---|---|---|
| Present, non-empty | `tl=0xC0\|len` + `len` data bytes (len≥1) | normal value |
| **Present, empty** | `0xC0` (type 3, length 0), **no data bytes** | the field exists but holds an empty string |
| **Absent** | nothing — the `0xC1` sentinel appears at/earlier than this position | field was never written; area ended early |

- The requirement "show all fields including empty ones" maps to: when the encoder must guarantee a field slot exists (e.g. Board Serial), it writes a **`0x00`-length type/length byte (`0xC0`)** rather than ending the list early. That keeps the field at its fixed positional index so later fields (and the (section,index) model) stay aligned.
- Decoder consequence: fields are **positional**. If an area's list is `[Mfg, Product, 0xC1]`, then Board Serial/Part/FRU-File-ID are *absent*, not empty. To present a full fixed field table (REQUIREMENTS §1.3), the UI layer should synthesize the missing trailing slots as empty/unset, distinct from a present-empty (`0xC0`) field.
- `ipmitool fru edit ... field` typically can only rewrite a field that **already exists and is non-empty**, because it edits in place without re-flowing the area (REQUIREMENTS.md line 72 "通常只能改已存在且非空字段"). Adding a brand-new field or growing the area needs a full re-encode + block write (`fru write`).

---

### 9. Common gotchas

- **Language code**: byte after version/length (Board byte 2, Product byte 2). The spec defines code per the *Language Identifier Codes* table. Two conventions both appear in the wild:
  - `0x00` = English (most common in real images; `ipmitool` defaults Board/Product lang to 0). **English/`0x00` also means strings are treated as 8-bit ASCII/Latin-1.**
  - `0x19` (decimal 25) = English in the language-identifier table. [VERIFY] Some specs/tools use `25` for English; many EEPROMs simply store `0`.
  - When lang code != English (specifically when it indicates a 2-byte/Unicode language), text fields encoded as 6-bit/8-bit are interpreted as 2-byte Unicode. For FRUBench's targets, assume `0x00`/English and 8-bit ASCII. [VERIFY] the exact non-zero behavior only if international FRUs must be supported.
- **Mfg Date/Time = `0x000000`** → "unspecified" (not midnight 1996-01-01). Display as "Unspecified".
- **Total FRU image size**: not stored in the header; it is the EEPROM capacity (e.g., 256/2048/8192). When emitting a `.bin` for `fru write`, the image should be the laid-out areas; whether to zero-fill to full EEPROM size depends on the BMC/tool — `ipmitool fru write` writes the file as-is from the given offset. [VERIFY] padding-to-device-size requirement per profile.
- **Offsets are /8**, so each area must begin on an 8-byte boundary. Since the header is 8 bytes and every area is a multiple of 8, contiguous layout naturally keeps every offset on an 8-byte boundary.
- **Checksum byte is included in its own region's sum** for verification (sum == 0), but excluded when *computing* the value.
- **Chassis Type byte is raw binary**, not a type/length field — a common decoding mistake.
- **Endianness**: only the 3-byte Mfg Date is multi-byte and it is **little-endian**. Everything else is single bytes.

---

### Mapping REQUIREMENTS.md §1.3 (section,index) → binary field order

The §1.3 table (`fru edit <fru_id> field <section> <index> "<value>"`) indexes match the **positional field order** within each area exactly:

| section | index | Binary field (this doc) | Area / position |
|---|---|---|---|
| `c` | 0 | Chassis Part Number | Chassis field #0 |
| `c` | 1 | Chassis Serial Number | Chassis field #1 |
| `b` | 0 | Board Manufacturer | Board field #0 |
| `b` | 1 | Board Product Name | Board field #1 |
| `b` | 2 | Board Serial Number | Board field #2 |
| `b` | 3 | Board Part Number | Board field #3 |
| `b` | 4 | Board FRU File ID | Board field #4 |
| `b` | 5 | Board Custom/Extra 1 | Board field #5 (first custom) |
| `b` | 6 | Board Custom/Extra 2 | Board field #6 (second custom) |
| `p` | 0 | Product Manufacturer | Product field #0 |
| `p` | 1 | Product Name | Product field #1 |
| `p` | 2 | Product Part/Model Number | Product field #2 |
| `p` | 3 | Product Version | Product field #3 |
| `p` | 4 | Product Serial Number | Product field #4 |
| `p` | 5 | Product Asset Tag | Product field #5 |
| `p` | 6 | Product FRU File ID | Product field #6 |
| `p` | 7 | Product Custom/Extra 1 | Product field #7 (first custom) |
| `p` | 8 | Product Custom/Extra 2 | Product field #8 (second custom) |

So `index` is exactly the **0-based ordinal of the TYPE/LENGTH field within its area** (after the fixed header bytes and, for Chassis, after the chassis-type byte). Custom fields continue the same numbering after the last named field. This makes the `ipmitool fru edit field` index and FRUBench's internal model interchangeable.

> Note: REQUIREMENTS §1.4 (Huawei OEM raw `0x30 0x90`) uses a **different** index scheme — Board index 0 = mfg time, then manufacturer=1, etc. (shifted by one because mfg time is addressable as a field there). Keep the two index maps separate per profile; only the §1.3 `fru edit` path matches the pure binary positional order above.

---

## Recommendations for FRUBench's encoder/decoder

**Data model (parse → struct):**

```text
struct FruImage {
    internal_use: Option<Vec<u8>>,        // opaque, preserved verbatim
    chassis: Option<ChassisArea>,
    board:   Option<BoardArea>,
    product: Option<ProductArea>,
    multirecord: Option<Vec<u8>>,         // opaque, preserved verbatim
    trailing: Vec<u8>,                    // any bytes after last area (e.g. EEPROM padding) preserved
}
struct ChassisArea { chassis_type: u8, fields: Vec<Field> }
struct BoardArea   { lang: u8, mfg_minutes: u32, fields: Vec<Field> }
struct ProductArea { lang: u8, fields: Vec<Field> }
struct Field { type_code: u8, value: FieldValue }  // keep original type to round-trip
```

**Round-trip strategy:**

1. **Decode**: validate Common Header checksum → for each non-zero offset, slice `[offset*8 .. offset*8 + len*8]`, validate area checksum, parse fields until `0xC1`. Preserve `internal_use`, `multirecord`, and any `trailing` bytes as opaque blobs.
2. **Edit**: mutate `fields[index].value` by (section,index). To add a field, push/insert at the correct positional index; to "show empty", model an empty field explicitly (present-empty vs absent — see §8) and decide which to emit.
3. **Re-encode**: for each present area, serialize version + (type/lang/date) + fields (each as `0xC0|len`+data for text) + `0xC1`, then compute pad (§7), set length byte, append zero checksum (§6). Recompute the Common Header offsets in laid-out order (each `byte_offset/8`), set its PAD=0 and checksum. Re-append preserved opaque regions at their (recomputed) offsets.
4. **Verify**: re-decode the freshly encoded buffer and assert it matches the struct (a property test: `decode(encode(x)) == x`). Also assert every checksum sums to 0 and every area length is a multiple of 8.

**Encoder defaults to match real-world tools / ipmitool:**

- Text fields → **type 3 (8-bit ASCII), `0xC0 | len`**. Do not use 6-bit packing on write (decode-only support is fine for reading foreign images).
- Language code → write **`0x00`** (English) for Board and Product unless an existing value must be preserved.
- Mfg date → preserve on read; on "unspecified" write `0x00 0x00 0x00`.
- Always terminate each area's field list with a single `0xC1`, then pad with `0x00`, then checksum.
- For "show all fixed fields including empty": render the full §1.3 table in the UI by treating absent trailing slots as empty; when the user fills one, append it at its positional index and re-encode the whole area (then use `fru write`, since `fru edit field` can't grow an area).

## Caveats / Not Found

- **[VERIFY]** items inline above: (a) the exact disambiguation of a legitimate 1-char type-3 field vs the `0xC1` sentinel; (b) English language-code convention `0x00` vs `25`/`0x19`; (c) whether to zero-fill the emitted `.bin` to full EEPROM size per profile; (d) MultiRecord record-header byte layout; (e) Internal Use Area length being purely offset-inferred.
- I recommend cross-checking against `ipmitool` source `lib/ipmi_fru.c` (functions `fru_area_print_chassis/board/product`, `__ipmi_fru_print`, and the `read_fru_area`/`write_fru_area` paths) and the FRU spec PDF (Rev 1.3, sections "Common Header Format", "Chassis/Board/Product Info Area Format", and "Type/Length Byte Format") to confirm the [VERIFY] points before finalizing the codec.
- Web-search tools (exa) were unavailable this session; no live URLs captured. Findings are from spec knowledge.
