//! NPC 图鉴模块：统一原版 NPC 名单、模组新增 NPC 识别、7 类改动归类、冲突与生效推测、XNB 原版立绘解码与指纹缓存。

use super::*;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::io::Read;

const MAX_JSON_BYTES: u64 = 16 * 1024 * 1024;
const MAX_XNB_DECOMPRESSED: usize = 24 * 1024 * 1024;
pub(crate) const MAX_IMAGE_BYTES: u64 = 6 * 1024 * 1024;
pub(crate) const MAX_INCLUDE_DEPTH: usize = 16;
pub(crate) const MAX_INCLUDES_PER_COMPONENT: usize = 1024;

/// 原版 NPC 静态元数据定义
#[derive(Debug, Clone, Copy)]
pub struct VanillaNpc {
    /// 规范化角色 ID
    pub id: &'static str,
    /// 英文显示名
    pub name_en: &'static str,
    /// 官方简中译名
    pub name_zh: &'static str,
    /// Content/Portraits 下的原版 XNB 文件名（不含扩展名）
    pub xnb_portrait: &'static str,
    /// 原版是否支持送礼社交
    pub giftable: bool,
    /// 内部贴图/对话资源常见别名
    pub aliases: &'static [&'static str],
}

/// 统一原版 NPC 名单（合并原 preview.rs、options.rs 与 sdv_glossary.rs，共 46 位角色）
pub const VANILLA_NPCS: &[VanillaNpc] = &[
    VanillaNpc {
        id: "Abigail",
        name_en: "Abigail",
        name_zh: "阿比盖尔",
        xnb_portrait: "Abigail",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Haley",
        name_en: "Haley",
        name_zh: "海莉",
        xnb_portrait: "Haley",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Sebastian",
        name_en: "Sebastian",
        name_zh: "塞巴斯蒂安",
        xnb_portrait: "Sebastian",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Leah",
        name_en: "Leah",
        name_zh: "莉亚",
        xnb_portrait: "Leah",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Shane",
        name_en: "Shane",
        name_zh: "谢恩",
        xnb_portrait: "Shane",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Penny",
        name_en: "Penny",
        name_zh: "潘妮",
        xnb_portrait: "Penny",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Alex",
        name_en: "Alex",
        name_zh: "亚历克斯",
        xnb_portrait: "Alex",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Sam",
        name_en: "Sam",
        name_zh: "山姆",
        xnb_portrait: "Sam",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Elliott",
        name_en: "Elliott",
        name_zh: "艾利欧特",
        xnb_portrait: "Elliott",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Emily",
        name_en: "Emily",
        name_zh: "艾米丽",
        xnb_portrait: "Emily",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Harvey",
        name_en: "Harvey",
        name_zh: "哈维",
        xnb_portrait: "Harvey",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Maru",
        name_en: "Maru",
        name_zh: "玛鲁",
        xnb_portrait: "Maru",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Caroline",
        name_en: "Caroline",
        name_zh: "卡洛琳",
        xnb_portrait: "Caroline",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Robin",
        name_en: "Robin",
        name_zh: "罗宾",
        xnb_portrait: "Robin",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Wizard",
        name_en: "Wizard",
        name_zh: "法师",
        xnb_portrait: "Wizard",
        giftable: true,
        aliases: &["Magnus", "Rasmodius", "Rasmodia"],
    },
    VanillaNpc {
        id: "Sandy",
        name_en: "Sandy",
        name_zh: "桑迪",
        xnb_portrait: "Sandy",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Jas",
        name_en: "Jas",
        name_zh: "贾斯",
        xnb_portrait: "Jas",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Clint",
        name_en: "Clint",
        name_zh: "克林特",
        xnb_portrait: "Clint",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Demetrius",
        name_en: "Demetrius",
        name_zh: "德米特里厄斯",
        xnb_portrait: "Demetrius",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Dwarf",
        name_en: "Dwarf",
        name_zh: "矮人",
        xnb_portrait: "Dwarf",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Evelyn",
        name_en: "Evelyn",
        name_zh: "艾芙琳",
        xnb_portrait: "Evelyn",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "George",
        name_en: "George",
        name_zh: "乔治",
        xnb_portrait: "George",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Gus",
        name_en: "Gus",
        name_zh: "格斯",
        xnb_portrait: "Gus",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Jodi",
        name_en: "Jodi",
        name_zh: "乔迪",
        xnb_portrait: "Jodi",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Kent",
        name_en: "Kent",
        name_zh: "肯特",
        xnb_portrait: "Kent",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Krobus",
        name_en: "Krobus",
        name_zh: "科罗布斯",
        xnb_portrait: "Krobus",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Leo",
        name_en: "Leo",
        name_zh: "雷欧",
        xnb_portrait: "ParrotBoy",
        giftable: true,
        aliases: &["ParrotBoy", "LeoMainland"],
    },
    VanillaNpc {
        id: "Lewis",
        name_en: "Lewis",
        name_zh: "刘易斯",
        xnb_portrait: "Lewis",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Linus",
        name_en: "Linus",
        name_zh: "莱纳斯",
        xnb_portrait: "Linus",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Marnie",
        name_en: "Marnie",
        name_zh: "玛妮",
        xnb_portrait: "Marnie",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Pam",
        name_en: "Pam",
        name_zh: "潘姆",
        xnb_portrait: "Pam",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Pierre",
        name_en: "Pierre",
        name_zh: "皮埃尔",
        xnb_portrait: "Pierre",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Vincent",
        name_en: "Vincent",
        name_zh: "文森特",
        xnb_portrait: "Vincent",
        giftable: true,
        aliases: &[],
    },
    VanillaNpc {
        id: "Willy",
        name_en: "Willy",
        name_zh: "威利",
        xnb_portrait: "Willy",
        giftable: true,
        aliases: &[],
    },
    // 原版不可送礼角色（带 giftable: false 标记）
    VanillaNpc {
        id: "Marlon",
        name_en: "Marlon",
        name_zh: "马龙",
        xnb_portrait: "Marlon",
        giftable: false,
        aliases: &[],
    },
    VanillaNpc {
        id: "Gil",
        name_en: "Gil",
        name_zh: "吉尔",
        xnb_portrait: "Gil",
        giftable: false,
        aliases: &[],
    },
    VanillaNpc {
        id: "Gunther",
        name_en: "Gunther",
        name_zh: "冈瑟",
        xnb_portrait: "Gunther",
        giftable: false,
        aliases: &[],
    },
    VanillaNpc {
        id: "Morris",
        name_en: "Morris",
        name_zh: "莫里斯",
        xnb_portrait: "Morris",
        giftable: false,
        aliases: &[],
    },
    VanillaNpc {
        id: "Bouncer",
        name_en: "Bouncer",
        name_zh: "保镖",
        xnb_portrait: "Bouncer",
        giftable: false,
        aliases: &[],
    },
    VanillaNpc {
        id: "Henchman",
        name_en: "Henchman",
        name_zh: "哥布林仆从",
        xnb_portrait: "Henchman",
        giftable: false,
        aliases: &[],
    },
    VanillaNpc {
        id: "Birdie",
        name_en: "Birdie",
        name_zh: "贝蒂",
        xnb_portrait: "Birdie",
        giftable: false,
        aliases: &[],
    },
    VanillaNpc {
        id: "ProfessorSnail",
        name_en: "Professor Snail",
        name_zh: "蜗牛教授",
        xnb_portrait: "SafariGuy",
        giftable: false,
        aliases: &["SafariGuy", "Professor Snail"],
    },
    VanillaNpc {
        id: "Fizz",
        name_en: "Fizz",
        name_zh: "菲兹",
        xnb_portrait: "Fizz",
        giftable: false,
        aliases: &[],
    },
    VanillaNpc {
        id: "Governor",
        name_en: "Governor",
        name_zh: "州长",
        xnb_portrait: "Governor",
        giftable: false,
        aliases: &[],
    },
    VanillaNpc {
        id: "Qi",
        name_en: "Mr. Qi",
        name_zh: "齐先生",
        xnb_portrait: "MrQi",
        giftable: false,
        aliases: &["MrQi", "Mister Qi", "Mr. Qi"],
    },
    VanillaNpc {
        id: "Grandpa",
        name_en: "Grandpa",
        name_zh: "爷爷",
        xnb_portrait: "Grandpa",
        giftable: false,
        aliases: &[],
    },
];

/// 原版 Characters / Portraits 目录下不属于独立 NPC 的贴图名（过滤 Load 误报）
const NON_NPC_VANILLA_ASSETS: &[&str] = &[
    "answeringmachine",
    "asldkfjsquaskutanfsldk",
    "assorted_fishermen",
    "assorted_fishermen_winter",
    "baby",
    "baby_dark",
    "bear",
    "cat",
    "clothestherapycharacters",
    "crow",
    "dana",
    "dog",
    "farmer",
    "gourmand",
    "horse",
    "islandparrot",
    "junimo",
    "krobusraven",
    "leahexfemale",
    "leahexmale",
    "marcello",
    "mariner",
    "marriage",
    "marriagedialogue",
    "mrs_raccoon",
    "raccoon",
    "rainy",
    "robot",
    "seamonsterkrobus",
    "template",
    "toddler",
    "toddler_dark",
    "toddler_girl",
    "toddler_girl_dark",
    "trashbear",
];

/// 按文件名或前缀匹配原版 NPC，返回规范化角色 ID（供 preview.rs 等复用）
pub fn match_vanilla_npc(label: &str) -> Option<&'static str> {
    let trimmed = label.trim();
    if let Some(v) = VANILLA_NPCS.iter().find(|v| {
        v.id.eq_ignore_ascii_case(trimmed)
            || v.aliases.iter().any(|a| a.eq_ignore_ascii_case(trimmed))
    }) {
        return Some(v.id);
    }
    let stem = trimmed.split(['_', '-', ' ', '.']).next()?;
    VANILLA_NPCS
        .iter()
        .find(|v| {
            v.id.eq_ignore_ascii_case(stem)
                || v.aliases.iter().any(|a| a.eq_ignore_ascii_case(stem))
        })
        .map(|v| v.id)
}

/// 按名称或别名匹配原版可送礼村民，返回规范化角色 ID（供 options.rs 立绘互斥候选识别复用）
pub fn match_giftable_vanilla_npc(name: &str) -> Option<&'static str> {
    let trimmed = name.trim();
    VANILLA_NPCS
        .iter()
        .find(|v| {
            v.giftable
                && (v.id.eq_ignore_ascii_case(trimmed)
                    || v.aliases.iter().any(|a| a.eq_ignore_ascii_case(trimmed)))
        })
        .map(|v| v.id)
}

pub(crate) fn is_non_npc_asset(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    NON_NPC_VANILLA_ASSETS.contains(&lower.as_str())
        || lower.starts_with("toddler_")
        || lower.starts_with("baby_")
        || lower.starts_with("farmer_")
}

// ─────────────────────── 纯 Rust XNB Texture2D 解码器 ───────────────────────

struct XnbCursor<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> XnbCursor<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }
    fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }
    fn take(&mut self, n: usize) -> AppResult<&'a [u8]> {
        if self.pos + n > self.buf.len() {
            return Err(AppError::invalid("XNB 数据长度不足"));
        }
        let s = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }
    fn read_u8(&mut self) -> AppResult<u8> {
        Ok(self.take(1)?[0])
    }
    fn read_u32(&mut self) -> AppResult<u32> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn read_7bit_usize(&mut self) -> AppResult<usize> {
        let mut result: usize = 0;
        let mut shift = 0;
        for _ in 0..5 {
            let byte = self.read_u8()?;
            result |= usize::from(byte & 0x7F) << shift;
            if byte & 0x80 == 0 {
                return Ok(result);
            }
            shift += 7;
        }
        Err(AppError::invalid("XNB 7-bit 整数溢出"))
    }
    fn read_string(&mut self) -> AppResult<&'a str> {
        let len = self.read_7bit_usize()?;
        let bytes = self.take(len)?;
        std::str::from_utf8(bytes).map_err(|_| AppError::invalid("XNB 字符串非 UTF-8"))
    }
}

/// MonoGame XNB 0x40 标志使用的原始 LZ4 块解压
fn decompress_lz4_block(src: &[u8], max_out: usize) -> AppResult<Vec<u8>> {
    let mut out = Vec::with_capacity(max_out.min(65536));
    let mut pos = 0;
    while pos < src.len() && out.len() < max_out {
        let token = src[pos];
        pos += 1;
        let mut lit_len = usize::from(token >> 4);
        if lit_len == 15 {
            loop {
                let b = *src
                    .get(pos)
                    .ok_or_else(|| AppError::invalid("LZ4 字面量越界"))?;
                pos += 1;
                lit_len = lit_len.saturating_add(usize::from(b));
                if b != 255 {
                    break;
                }
            }
        }
        let copy_lit = lit_len.min(max_out - out.len());
        let end_copy = pos.checked_add(copy_lit).ok_or_else(invalid)?;
        if end_copy > src.len() {
            return Err(AppError::invalid("LZ4 字面量长度超出输入"));
        }
        out.extend_from_slice(&src[pos..end_copy]);
        if out.len() >= max_out {
            break;
        }
        let end_lit = pos.checked_add(lit_len).ok_or_else(invalid)?;
        if end_lit > src.len() {
            return Err(AppError::invalid("LZ4 字面量长度超出输入"));
        }
        pos = end_lit;
        if pos >= src.len() {
            break;
        }
        if pos + 2 > src.len() {
            return Err(AppError::invalid("LZ4 偏移量不足"));
        }
        let offset = usize::from(u16::from_le_bytes([src[pos], src[pos + 1]]));
        pos += 2;
        if offset == 0 || offset > out.len() {
            return Err(AppError::invalid("LZ4 回溯偏移非法"));
        }
        let mut match_len = usize::from(token & 0x0F) + 4;
        if (token & 0x0F) == 15 {
            loop {
                let b = *src
                    .get(pos)
                    .ok_or_else(|| AppError::invalid("LZ4 匹配长度越界"))?;
                pos += 1;
                match_len = match_len.saturating_add(usize::from(b));
                if b != 255 {
                    break;
                }
            }
        }
        let limit = match_len.min(max_out - out.len());
        for _ in 0..limit {
            let b = out[out.len() - offset];
            out.push(b);
        }
    }
    Ok(out)
}

/// 解码 XNB Texture2D；header_only 为 true 时仅解压首帧以快速提取宽高。
fn decode_xnb_inner(bytes: &[u8], header_only: bool) -> AppResult<(u32, u32, Vec<u8>)> {
    if bytes.len() < 14 || &bytes[0..3] != b"XNB" || !matches!(bytes[4], 4 | 5) {
        return Err(AppError::invalid("不是有效的 XNB v4/v5 文件"));
    }
    let flags = bytes[5];
    let is_lzx = (flags & 0x80) != 0;
    let is_lz4 = (flags & 0x40) != 0;
    if is_lzx && is_lz4 {
        return Err(AppError::invalid("XNB 压缩标志冲突"));
    }

    let owned_payload: Vec<u8>;
    let payload: &[u8] = if is_lzx {
        let decompressed_len =
            u32::from_le_bytes([bytes[10], bytes[11], bytes[12], bytes[13]]) as usize;
        if decompressed_len == 0 || decompressed_len > MAX_XNB_DECOMPRESSED {
            return Err(AppError::invalid("XNB 解压尺寸超出安全上限"));
        }
        let target_len = if header_only {
            decompressed_len.min(1024)
        } else {
            decompressed_len
        };
        let mut out = Vec::with_capacity(target_len);
        let mut lzxd = lzxd::Lzxd::new(lzxd::WindowSize::KB64);
        let mut pos = 14;
        while pos + 2 <= bytes.len() && out.len() < target_len {
            let hi = bytes[pos];
            let (frame_size, block_size) = if hi == 0xFF {
                if pos + 5 > bytes.len() {
                    return Err(AppError::invalid("XNB LZX 帧头截断"));
                }
                let fs = usize::from(u16::from_be_bytes([bytes[pos + 1], bytes[pos + 2]]));
                let bs = usize::from(u16::from_be_bytes([bytes[pos + 3], bytes[pos + 4]]));
                pos += 5;
                (fs, bs)
            } else {
                let bs = usize::from(u16::from_be_bytes([hi, bytes[pos + 1]]));
                pos += 2;
                (0x8000, bs)
            };
            if block_size == 0 || frame_size == 0 {
                break;
            }
            if pos + block_size > bytes.len() || frame_size > 0x10000 {
                return Err(AppError::invalid("XNB LZX 数据块越界"));
            }
            let chunk = lzxd
                .decompress_next(&bytes[pos..pos + block_size], frame_size)
                .map_err(|_| AppError::invalid("XNB LZX 解压失败"))?;
            out.extend_from_slice(chunk);
            pos += block_size;
        }
        owned_payload = out;
        &owned_payload
    } else if is_lz4 {
        let decompressed_len =
            u32::from_le_bytes([bytes[10], bytes[11], bytes[12], bytes[13]]) as usize;
        if decompressed_len == 0 || decompressed_len > MAX_XNB_DECOMPRESSED {
            return Err(AppError::invalid("XNB LZ4 解压尺寸超出安全上限"));
        }
        let target_len = if header_only {
            decompressed_len.min(1024)
        } else {
            decompressed_len
        };
        owned_payload = decompress_lz4_block(&bytes[14..], target_len)?;
        &owned_payload
    } else {
        &bytes[10..]
    };

    let mut cur = XnbCursor::new(payload);
    let reader_count = cur.read_7bit_usize()?;
    if reader_count == 0 || reader_count > 32 {
        return Err(AppError::invalid("XNB TypeReader 数量异常"));
    }
    let mut first_reader_is_tex = false;
    for idx in 0..reader_count {
        let name = cur.read_string()?;
        let _ver = cur.read_u32()?;
        if idx == 0 {
            first_reader_is_tex = name.contains("Texture2DReader");
        }
    }
    if !first_reader_is_tex {
        return Err(AppError::invalid("XNB 资源类型不是 Texture2D"));
    }
    let _shared = cur.read_7bit_usize()?;
    let type_id = cur.read_7bit_usize()?;
    if type_id != 1 {
        return Err(AppError::invalid("XNB 主资源并非首个 Texture2DReader"));
    }
    let surface_format = cur.read_u32()?;
    if surface_format != 0 {
        return Err(AppError::invalid(
            "仅支持 SurfaceFormat.Color (RGBA) XNB 贴图",
        ));
    }
    let width = cur.read_u32()?;
    let height = cur.read_u32()?;
    if width == 0 || height == 0 || width > 4096 || height > 4096 {
        return Err(AppError::invalid("XNB 贴图尺寸超出合理范围"));
    }
    if header_only {
        return Ok((width, height, Vec::new()));
    }
    let mip_count = cur.read_u32()?;
    if mip_count == 0 {
        return Err(AppError::invalid("XNB 贴图缺少 Mip0 数据"));
    }
    let data_len = cur.read_u32()? as usize;
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(invalid)?;
    if data_len != expected || cur.remaining() < data_len {
        return Err(AppError::invalid("XNB 像素缓冲区大小不匹配"));
    }
    let mut rgba = cur.take(data_len)?.to_vec();
    // XNA SurfaceFormat.Color 默认使用预乘 Alpha，还原为标准直通 RGBA 以保证透明边缘清晰
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = u32::from(px[3]);
        if a > 0 && a < 255 {
            px[0] = ((u32::from(px[0]) * 255 + a / 2) / a).min(255) as u8;
            px[1] = ((u32::from(px[1]) * 255 + a / 2) / a).min(255) as u8;
            px[2] = ((u32::from(px[2]) * 255 + a / 2) / a).min(255) as u8;
        }
    }
    Ok((width, height, rgba))
}

/// 快速读取 XNB Texture2D 尺寸（仅读取并解压首帧头部，微秒级）
pub fn xnb_dimensions(path: &Path) -> Option<(u32, u32)> {
    let m = path.symlink_metadata().ok()?;
    if link(&m) || !m.is_file() || m.len() > MAX_IMAGE_BYTES {
        return None;
    }
    // 单个 LZX 压缩块最大 64KB + 19 字节帧头，无需将数 MB 的高清 XNB 全部读入内存
    let mut bytes = Vec::with_capacity(65560.min(m.len() as usize));
    fs::File::open(path)
        .ok()?
        .take(65560)
        .read_to_end(&mut bytes)
        .ok()?;
    let (w, h, _) = decode_xnb_inner(&bytes, true).ok()?;
    Some((w, h))
}

/// 将 RGBA 像素编码为 PNG 字节流
pub(crate) fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> AppResult<Vec<u8>> {
    let mut buf = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut buf, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|_| AppError::invalid("PNG 头部编码失败"))?;
        writer
            .write_image_data(rgba)
            .map_err(|_| AppError::invalid("PNG 图像编码失败"))?;
    }
    Ok(buf)
}

/// 解码本地 XNB Texture2D 文件为 PNG 字节流与宽高（供原版立绘/行走图缓存与 .xnb 美化包复用）
pub(crate) fn decode_xnb_to_png_bytes(path: &Path, limit: u64) -> AppResult<(u32, u32, Vec<u8>)> {
    let m = path.symlink_metadata()?;
    if link(&m) || !m.is_file() || m.len() > limit {
        return Err(invalid());
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(invalid());
    }
    let (w, h, rgba) = decode_xnb_inner(&bytes, false)?;
    let png_bytes = encode_rgba_png(w, h, &rgba)?;
    Ok((w, h, png_bytes))
}

/// 解码本地 XNB Texture2D 文件为 PNG Data URL（供原版立绘与 .xnb 美化包预览复用）
pub fn xnb_to_png_data_url_with_dims(path: &Path, limit: u64) -> AppResult<(u32, u32, String)> {
    let (w, h, png_bytes) = decode_xnb_to_png_bytes(path, limit)?;
    Ok((
        w,
        h,
        format!("data:image/png;base64,{}", STANDARD.encode(png_bytes)),
    ))
}

pub fn xnb_to_png_data_url(path: &Path, limit: u64) -> AppResult<String> {
    xnb_to_png_data_url_with_dims(path, limit).map(|(_, _, url)| url)
}

// ─────────────────────── CP / Portraiture / HD Portraits 解析 ───────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
enum EditKind {
    Portrait,
    Appearance,
    Dialogue,
    Schedule,
    CharacterData,
    GiftTastes,
    Events,
}

impl EditKind {
    const ALL: [EditKind; 7] = [
        EditKind::Portrait,
        EditKind::Appearance,
        EditKind::Dialogue,
        EditKind::Schedule,
        EditKind::CharacterData,
        EditKind::GiftTastes,
        EditKind::Events,
    ];

    fn key(self) -> &'static str {
        match self {
            EditKind::Portrait => "portrait",
            EditKind::Appearance => "appearance",
            EditKind::Dialogue => "dialogue",
            EditKind::Schedule => "schedule",
            EditKind::CharacterData => "character_data",
            EditKind::GiftTastes => "gift_tastes",
            EditKind::Events => "events",
        }
    }

    fn label_zh(self) -> &'static str {
        match self {
            EditKind::Portrait => "立绘",
            EditKind::Appearance => "外观（行走图）",
            EditKind::Dialogue => "对话",
            EditKind::Schedule => "日程",
            EditKind::CharacterData => "角色数据",
            EditKind::GiftTastes => "礼物喜好",
            EditKind::Events => "事件",
        }
    }

    fn bump(self, counts: &mut NpcEditCounts) {
        match self {
            EditKind::Portrait => counts.portrait += 1,
            EditKind::Appearance => counts.appearance += 1,
            EditKind::Dialogue => counts.dialogue += 1,
            EditKind::Schedule => counts.schedule += 1,
            EditKind::CharacterData => counts.character_data += 1,
            EditKind::GiftTastes => counts.gift_tastes += 1,
            EditKind::Events => counts.events += 1,
        }
    }
}

/// 缓存结构：按扫描指纹保存完整 NPC 卡片与详情分组
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct NpcCache {
    pub fingerprint: String,
    pub scan_ms: u64,
    pub cards: Vec<NpcSummaryCard>,
    pub details: HashMap<String, Vec<NpcEditCategoryGroup>>,
}

#[derive(Default)]
struct I18nDict {
    loaded: bool,
    zh: HashMap<String, String>,
    default: HashMap<String, String>,
}

impl I18nDict {
    fn ensure_loaded(&mut self, dir: &Path) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        let Ok(i18n_dir) = checked(dir, "i18n") else {
            return;
        };
        let Ok(entries) = fs::read_dir(&i18n_dir) else {
            return;
        };
        let mut items: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        items.sort();
        for p in items {
            let Ok(meta) = p.symlink_metadata() else {
                continue;
            };
            if link(&meta) {
                continue;
            }
            let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let lower = name.to_ascii_lowercase();
            if meta.is_file() && lower.ends_with(".json") {
                if lower == "default.json" {
                    Self::merge_json_file(&p, &mut self.default);
                } else if lower == "zh.json" || lower.starts_with("zh-") || lower.starts_with("zh_")
                {
                    Self::merge_json_file(&p, &mut self.zh);
                }
            } else if meta.is_dir() {
                // 兼容 SMAPI 4.0+ 拆分式 i18n 子目录（如 East Scarp NPCs/i18n/Zh/*.json）
                if lower == "default" {
                    Self::merge_json_dir(&p, &mut self.default);
                } else if lower == "zh" || lower.starts_with("zh-") || lower.starts_with("zh_") {
                    Self::merge_json_dir(&p, &mut self.zh);
                }
            }
        }
    }

    fn merge_json_dir(dir: &Path, dst: &mut HashMap<String, String>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        let mut files: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        files.sort();
        for f in files {
            if f.symlink_metadata().is_ok_and(|m| !link(&m) && m.is_file())
                && f.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            {
                Self::merge_json_file(&f, dst);
            }
        }
    }

    fn merge_json_file(path: &Path, dst: &mut HashMap<String, String>) {
        let Some(val) = read_json_bounded(path) else {
            return;
        };
        if let Some(obj) = val.as_object() {
            for (k, v) in obj {
                if let Some(s) = v.as_str() {
                    let trimmed = s.trim();
                    if !trimmed.is_empty() {
                        dst.insert(k.to_ascii_lowercase(), trimmed.to_owned());
                    }
                }
            }
        }
    }

    /// 解析含 {{i18n:key}} 的显示名，分别返回 (英文回落, 中文译名)
    fn resolve_display_name(&mut self, dir: &Path, raw: &str) -> (Option<String>, Option<String>) {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return (None, None);
        }
        // 处理 [LocalizedText Strings\Characters:Name] 形式
        if let Some(cap) = re!(r"(?i)^\[LocalizedText\s+[^:\]]+:([^\]]+)\]$").captures(trimmed) {
            let fallback = cap[1].trim().to_owned();
            return (Some(fallback), None);
        }
        if !re!(r"(?i)\{\{\s*i18n\s*:").is_match(trimmed) {
            if trimmed.contains("{{") || trimmed.contains("}}") {
                return (None, None);
            }
            if has_cjk(trimmed) {
                return (None, Some(trimmed.to_owned()));
            }
            return (Some(trimmed.to_owned()), None);
        }
        self.ensure_loaded(dir);
        let expand_with = |prefer_zh: bool| -> Option<String> {
            let mut unresolved = false;
            let out = re!(r"\{\{([^}]+)\}\}").replace_all(trimmed, |c: &regex::Captures| {
                let inner = c[1].trim();
                let Some(rest) = inner
                    .strip_prefix("i18n:")
                    .or_else(|| inner.strip_prefix("I18n:"))
                    .or_else(|| inner.strip_prefix("I18N:"))
                else {
                    unresolved = true;
                    return String::new();
                };
                // 剥离管道参数如 {{i18n:Name.Foo |default=Foo}}
                let mut parts = rest.split('|');
                let key = parts.next().unwrap_or("").trim().to_ascii_lowercase();
                let mut default_pipe = None;
                for p in parts {
                    if let Some(d) = p.trim().strip_prefix("default=") {
                        default_pipe = Some(d.trim().to_owned());
                    }
                }
                if prefer_zh {
                    if let Some(v) = self.zh.get(&key) {
                        return v.clone();
                    }
                    if let Some(v) = self.default.get(&key).filter(|v| has_cjk(v)) {
                        return v.clone();
                    }
                    unresolved = true;
                    String::new()
                } else if let Some(v) = self.default.get(&key) {
                    v.clone()
                } else if let Some(d) = default_pipe {
                    d
                } else if let Some(v) = self.zh.get(&key) {
                    v.clone()
                } else {
                    unresolved = true;
                    String::new()
                }
            });
            let cleaned = out.trim();
            if unresolved || cleaned.is_empty() || cleaned.contains("{{") {
                None
            } else {
                Some(cleaned.to_owned())
            }
        };
        let zh = expand_with(true);
        let en = expand_with(false);
        (en, zh)
    }
}

fn has_cjk(s: &str) -> bool {
    s.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

/// 单遍扫描清洗 SMAPI / Newtonsoft.Json 宽松语法（支持注释、多重尾逗号、单引号字符串、无引号标识符/数字键如 0:、字符串内 \' 及裸控制符）
fn sanitize_smapi_json_bytes(b: &[u8]) -> Vec<u8> {
    let start = if b.starts_with(&[0xEF, 0xBB, 0xBF]) {
        3
    } else {
        0
    };
    let mut out = Vec::with_capacity(b.len() + 32);
    let mut comma_indices: Vec<usize> = Vec::new();
    let mut last_sig: u8 = 0;
    let mut i = start;
    while i < b.len() {
        match b[i] {
            b'"' => {
                comma_indices.clear();
                out.push(b'"');
                i += 1;
                while i < b.len() {
                    match b[i] {
                        b'\\' => {
                            if let Some(&next) = b.get(i + 1) {
                                if next == b'\'' {
                                    // Newtonsoft.Json 允许双引号字符串中出现 \'，RFC 8259 需还原为单引号
                                    out.push(b'\'');
                                } else {
                                    out.push(b'\\');
                                    out.push(next);
                                }
                                i += 2;
                            } else {
                                i += 1;
                            }
                        }
                        b'"' => {
                            out.push(b'"');
                            i += 1;
                            break;
                        }
                        b'\t' => {
                            out.extend_from_slice(b"\\t");
                            i += 1;
                        }
                        b'\r' => {
                            out.extend_from_slice(b"\\r");
                            i += 1;
                        }
                        b'\n' => {
                            out.extend_from_slice(b"\\n");
                            i += 1;
                        }
                        c if c < 0x20 => {
                            i += 1;
                        }
                        c => {
                            out.push(c);
                            i += 1;
                        }
                    }
                }
                last_sig = b'"';
                continue;
            }
            b'\'' => {
                // Newtonsoft.Json 单引号字符串转换为合法双引号字符串
                comma_indices.clear();
                out.push(b'"');
                i += 1;
                while i < b.len() {
                    match b[i] {
                        b'\\' => {
                            if let Some(&next) = b.get(i + 1) {
                                if next == b'\'' {
                                    out.push(b'\'');
                                } else if next == b'"' {
                                    out.extend_from_slice(b"\\\"");
                                } else {
                                    out.push(b'\\');
                                    out.push(next);
                                }
                                i += 2;
                            } else {
                                i += 1;
                            }
                        }
                        b'\'' => {
                            out.push(b'"');
                            i += 1;
                            break;
                        }
                        b'"' => {
                            out.extend_from_slice(b"\\\"");
                            i += 1;
                        }
                        b'\t' => {
                            out.extend_from_slice(b"\\t");
                            i += 1;
                        }
                        b'\r' => {
                            out.extend_from_slice(b"\\r");
                            i += 1;
                        }
                        b'\n' => {
                            out.extend_from_slice(b"\\n");
                            i += 1;
                        }
                        c if c < 0x20 => {
                            i += 1;
                        }
                        c => {
                            out.push(c);
                            i += 1;
                        }
                    }
                }
                last_sig = b'"';
                continue;
            }
            b'/' if b.get(i + 1) == Some(&b'/') => {
                i += 2;
                while i < b.len() && !matches!(b[i], b'\n' | b'\r') {
                    i += 1;
                }
                continue;
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                i += 2;
                while i + 1 < b.len() && &b[i..i + 2] != b"*/" {
                    i += 1;
                }
                i = (i + 2).min(b.len());
                continue;
            }
            b',' => {
                comma_indices.push(out.len());
                out.push(b',');
                last_sig = b',';
            }
            b']' | b'}' => {
                for idx in comma_indices.drain(..) {
                    out[idx] = b' ';
                }
                out.push(b[i]);
                last_sig = b[i];
            }
            c if c.is_ascii_whitespace() => {
                out.push(c);
            }
            c if matches!(last_sig, b'{' | b',')
                && (c.is_ascii_alphanumeric() || matches!(c, b'_' | b'$' | b'-' | b'.')) =>
            {
                // 检测对象属性位置未加引号的标识符或数字键（例如 SVE Susan.json 中的 `0: "388 20"`）
                let mut end = i + 1;
                while end < b.len()
                    && (b[end].is_ascii_alphanumeric()
                        || matches!(b[end], b'_' | b'$' | b'-' | b'.'))
                {
                    end += 1;
                }
                let mut peek = end;
                while peek < b.len() {
                    if b[peek].is_ascii_whitespace() {
                        peek += 1;
                    } else if b[peek] == b'/' && b.get(peek + 1) == Some(&b'/') {
                        peek += 2;
                        while peek < b.len() && !matches!(b[peek], b'\n' | b'\r') {
                            peek += 1;
                        }
                    } else if b[peek] == b'/' && b.get(peek + 1) == Some(&b'*') {
                        peek += 2;
                        while peek + 1 < b.len() && &b[peek..peek + 2] != b"*/" {
                            peek += 1;
                        }
                        peek = (peek + 2).min(b.len());
                    } else {
                        break;
                    }
                }
                if b.get(peek) == Some(&b':') {
                    comma_indices.clear();
                    out.push(b'"');
                    out.extend_from_slice(&b[i..end]);
                    out.push(b'"');
                    last_sig = b'"';
                    i = end;
                    continue;
                }
                comma_indices.clear();
                out.push(c);
                last_sig = c;
            }
            c => {
                comma_indices.clear();
                out.push(c);
                last_sig = c;
            }
        }
        i += 1;
    }
    out
}

/// 快速判断一段 UTF-8 JSON 文本是否可能含有任何 NPC 相关规则、Include 或动态 Token
fn has_npc_json_keywords(s: &str) -> bool {
    re!(
        r"(?i)include|dynamictokens|portraits|characters|npcdispositions|npcgifttastes|engagementdialogue|schedules|data[/\\]events"
    )
    .is_match(s)
}

pub(crate) fn read_json_bounded_inner(path: &Path, filter_npc_keywords: bool) -> Option<Value> {
    let meta = path.symlink_metadata().ok()?;
    if link(&meta) || !meta.is_file() || meta.len() > MAX_JSON_BYTES {
        return None;
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    fs::File::open(path)
        .ok()?
        .take(MAX_JSON_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 > MAX_JSON_BYTES {
        return None;
    }
    // 完全不含任何 NPC 相关关键字、Include 或 DynamicTokens 的 JSON 直接秒跳，避免解析大型家具/作物/地图文件
    if filter_npc_keywords {
        if let Ok(s) = std::str::from_utf8(&bytes) {
            if !has_npc_json_keywords(s) {
                return None;
            }
        }
    }
    if !bytes.starts_with(&[0xFF, 0xFE]) && !bytes.starts_with(&[0xFE, 0xFF]) {
        let sanitized = sanitize_smapi_json_bytes(&bytes);
        if let Ok(v) = serde_json::from_slice::<Value>(&sanitized) {
            return Some(v);
        }
    }
    jsonc::parse(bytes).ok()
}

pub(crate) fn read_json_bounded(path: &Path) -> Option<Value> {
    read_json_bounded_inner(path, false)
}

/// 快速判定相对路径分段安全性（仅在疑似 Windows 保留设备名前缀时回退完整正则，避免数万文件遍历中的正则开销）
fn is_safe_index_segment(s: &str) -> bool {
    if s.is_empty()
        || s.ends_with(['.', ' '])
        || s.contains(['/', '\\', ':', '?', '*', '"', '|', '<', '>'])
        || s.bytes().any(|b| b < 0x20 || b == 0x7F)
    {
        return false;
    }
    let first = s.as_bytes()[0].to_ascii_lowercase();
    if matches!(first, b'c' | b'p' | b'a' | b'n' | b'l') {
        let stem = s.split('.').next().unwrap_or(s).trim_end_matches(' ');
        if (3..=6).contains(&stem.len()) {
            return leaf(s).is_ok();
        }
    }
    true
}

/// 组件目录内全量安全文件内存索引（仅在首次解析 Include 或图片/事件 FromFile 时按需惰性构建）
pub(crate) struct CompFileIndex {
    /// 小写规范相对路径 -> (绝对路径, 原始相对路径)
    by_lower: HashMap<String, (PathBuf, String)>,
}

impl CompFileIndex {
    pub(crate) fn scan(comp_dir: &Path) -> Self {
        let mut by_lower = HashMap::new();
        for entry in walkdir::WalkDir::new(comp_dir)
            .follow_links(false)
            .follow_root_links(false)
            .into_iter()
            .filter_entry(|e| {
                !e.file_type().is_symlink()
                    && (e.depth() == 0
                        || !e.file_type().is_dir()
                        || !e.path().join("manifest.json").is_file())
            })
            .flatten()
        {
            if !entry.file_type().is_file() {
                continue;
            }
            // 仅索引 CP Include / 事件 JSON 与图片贴图后缀，跳过大量音频 (.ogg/.wav) 与地图 (.tmx/.tbin)
            let keep_ext = entry
                .path()
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| {
                    matches!(
                        e.to_ascii_lowercase().as_str(),
                        "json" | "png" | "xnb" | "webp" | "jpg" | "jpeg"
                    )
                });
            if !keep_ext {
                continue;
            }
            if entry.metadata().map_or(true, |m| link(&m)) {
                continue;
            }
            let path = entry.into_path();
            let Ok(rel_os) = path.strip_prefix(comp_dir) else {
                continue;
            };
            let rel_str = txt(rel_os).replace('\\', "/");
            if !rel_str.split('/').all(is_safe_index_segment) {
                continue;
            }
            by_lower.insert(rel_str.to_ascii_lowercase(), (path, rel_str));
        }
        Self { by_lower }
    }

    pub(crate) fn get(&self, rel: &str) -> Option<&(PathBuf, String)> {
        self.by_lower.get(&rel.to_ascii_lowercase())
    }
}

/// 按需惰性构建的组件文件索引包装器（纯内联 EditData 模组零磁盘目录遍历）
pub(crate) struct LazyCompFiles<'a> {
    pub(crate) mods_root: &'a Path,
    pub(crate) comp_dir: &'a Path,
    cell: std::cell::OnceCell<CompFileIndex>,
}

impl<'a> LazyCompFiles<'a> {
    pub(crate) fn new(mods_root: &'a Path, comp_dir: &'a Path) -> Self {
        Self {
            mods_root,
            comp_dir,
            cell: std::cell::OnceCell::new(),
        }
    }

    pub(crate) fn index(&self) -> &CompFileIndex {
        self.cell.get_or_init(|| CompFileIndex::scan(self.comp_dir))
    }
}

/// 在双花括号 token 外部按逗号切分多目标或多文件列表
pub(crate) fn split_outside_tokens(raw: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = raw.as_bytes();
    let mut depth: usize = 0;
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        if i + 1 < bytes.len() && bytes[i] == b'{' && bytes[i + 1] == b'{' {
            depth += 1;
            i += 2;
            continue;
        }
        if i + 1 < bytes.len() && bytes[i] == b'}' && bytes[i + 1] == b'}' {
            depth = depth.saturating_sub(1);
            i += 2;
            continue;
        }
        if bytes[i] == b',' && depth == 0 {
            let piece = raw[start..i].trim();
            if !piece.is_empty() {
                out.push(piece);
            }
            start = i + 1;
        }
        i += 1;
    }
    let tail = raw[start..].trim();
    if !tail.is_empty() {
        out.push(tail);
    }
    out
}

#[derive(Default, Clone)]
struct TokenContext {
    /// 小写 token 名 -> 展开值
    values: HashMap<String, String>,
    /// 来自 config.json 或 ConfigSchema 的本地配置值（用于判断本地开关是否关闭及生成条件说明）
    config_keys: HashMap<String, String>,
    /// 当前整个模组库中已启用组件的小写 UniqueID 集合（用于静态求值 HasMod 互斥开关）
    enabled_uids: Arc<HashSet<String>>,
    /// 带有 When 条件的动态 token 名集合
    conditional_tokens: HashSet<String>,
}

impl TokenContext {
    fn from_root_doc(
        dir: &Path,
        unique_id: &str,
        doc: &Value,
        enabled_uids: Arc<HashSet<String>>,
    ) -> Self {
        let mut ctx = Self {
            enabled_uids,
            ..Self::default()
        };
        ctx.values
            .insert("modid".into(), unique_id.trim().to_owned());
        if let Some(schema) = scanner::field(doc, "ConfigSchema").as_object() {
            for (k, spec) in schema {
                if let Some(def) = json_scalar_str(scanner::field(spec, "Default")) {
                    let key = k.trim().to_ascii_lowercase();
                    ctx.config_keys.insert(key.clone(), def.clone());
                    ctx.values.insert(key, def);
                }
            }
        }
        if let Ok(cfg_path) = checked(dir, "config.json") {
            if let Some(cfg) = read_json_bounded(&cfg_path) {
                if let Some(obj) = cfg.as_object() {
                    for (k, v) in obj {
                        if let Some(val) = json_scalar_str(v) {
                            let key = k.trim().to_ascii_lowercase();
                            ctx.config_keys.insert(key.clone(), val.clone());
                            ctx.values.insert(key, val);
                        }
                    }
                }
            }
        }
        ctx.ingest_dynamic_tokens(doc);
        ctx
    }

    fn ingest_dynamic_tokens(&mut self, doc: &Value) {
        let Some(arr) = scanner::field(doc, "DynamicTokens").as_array() else {
            return;
        };
        for item in arr {
            let Some(name) = scanner::field(item, "Name").as_str() else {
                continue;
            };
            let Some(val_raw) = json_scalar_str(scanner::field(item, "Value")) else {
                continue;
            };
            let key = name.trim().to_ascii_lowercase();
            let when = scanner::field(item, "When");
            if when.is_null() {
                let (expanded, _, _) = self.expand(&val_raw, None, Some("Spring"));
                self.values.insert(key, expanded);
            } else {
                self.conditional_tokens.insert(key.clone());
                // 若此前尚无默认值，且 When 仅依赖本地配置且满足条件，则采纳该值作为回落预览值
                if !self.values.contains_key(&key) && self.eval_local_when(when) != Some(false) {
                    let (expanded, _, _) = self.expand(&val_raw, None, Some("Spring"));
                    if !expanded.contains("{{") {
                        self.values.insert(key, expanded);
                    }
                }
            }
        }
    }

    /// 评估 When 对象是否被本地 config 或当前启用模组集（HasMod）明确禁用：Some(false) 表示当前环境下明确不生效
    fn eval_local_when(&self, when: &Value) -> Option<bool> {
        let obj = when.as_object()?;
        let mut all_local = true;
        for (raw_k, raw_v) in obj {
            let Some(expected_str) = json_scalar_str(raw_v) else {
                all_local = false;
                continue;
            };
            let mut parts = raw_k.split('|');
            let key_base = parts.next().unwrap_or(raw_k).trim().to_ascii_lowercase();
            let mut contains_arg: Option<&str> = None;
            for p in parts {
                let pt = p.trim();
                if pt.len() >= "contains=".len()
                    && pt[.."contains=".len()].eq_ignore_ascii_case("contains=")
                {
                    contains_arg = Some(pt["contains=".len()..].trim());
                }
            }

            if key_base == "hasmod" {
                if let Some(arg) = contains_arg {
                    let any_present = arg
                        .split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .any(|u| self.enabled_uids.contains(&u.to_ascii_lowercase()));
                    let actual_bool = if any_present { "true" } else { "false" };
                    if !expected_str.eq_ignore_ascii_case(actual_bool) {
                        return Some(false);
                    }
                    continue;
                } else {
                    let any_present = expected_str
                        .split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .any(|u| self.enabled_uids.contains(&u.to_ascii_lowercase()));
                    if !any_present {
                        return Some(false);
                    }
                    continue;
                }
            }

            let Some(actual) = self.config_keys.get(&key_base) else {
                all_local = false;
                continue;
            };
            if contains_arg.is_some() {
                all_local = false;
                continue;
            }
            let matched = expected_str
                .split(',')
                .map(str::trim)
                .any(|cand| cand.eq_ignore_ascii_case(actual));
            if !matched {
                return Some(false);
            }
        }
        if all_local {
            Some(true)
        } else {
            None
        }
    }

    /// 展开简单 token：返回 (展开后字符串, 是否遇到季节/条件型动态 token, 是否仍有未展开 token)
    fn expand(
        &self,
        input: &str,
        target: Option<&str>,
        season_fallback: Option<&str>,
    ) -> (String, bool, bool) {
        if !input.contains("{{") {
            return (input.to_owned(), false, false);
        }
        let mut used_conditional = false;
        let mut current = input.to_owned();
        for _ in 0..4 {
            if !current.contains("{{") {
                break;
            }
            let mut changed = false;
            let next = re!(r"\{\{([^{}]+)\}\}").replace_all(&current, |c: &regex::Captures| {
                let raw_expr = c[1].trim();
                let mut parts = raw_expr.split('|');
                let head = parts.next().unwrap_or("").trim();
                let lower = head.to_ascii_lowercase();
                let resolved = match lower.as_str() {
                    "season" => {
                        used_conditional = true;
                        season_fallback.map(str::to_owned)
                    }
                    "target" => target.map(|t| t.replace('\\', "/")),
                    "targetwithoutpath" => {
                        target.map(|t| t.rsplit(['/', '\\']).next().unwrap_or(t).to_owned())
                    }
                    "targetpathonly" => target.map(|t| {
                        t.rsplit_once(['/', '\\'])
                            .map(|(p, _)| p.replace('\\', "/"))
                            .unwrap_or_default()
                    }),
                    _ if lower.starts_with("lowercase:") => {
                        Some(head["lowercase:".len()..].trim().to_ascii_lowercase())
                    }
                    _ => {
                        if self.conditional_tokens.contains(&lower) {
                            used_conditional = true;
                        }
                        self.values.get(&lower).cloned()
                    }
                };
                if let Some(mut val) = resolved {
                    for pipe in parts {
                        let p = pipe.trim();
                        if p.eq_ignore_ascii_case("lowercase") {
                            val = val.to_ascii_lowercase();
                        }
                    }
                    changed = true;
                    val
                } else {
                    c[0].to_owned()
                }
            });
            current = next.into_owned();
            if !changed {
                break;
            }
        }
        let has_unresolved = current.contains("{{") && current.contains("}}");
        (current, used_conditional, has_unresolved)
    }
}

pub(crate) fn json_scalar_str(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.trim().to_owned()),
        Value::Bool(b) => Some(if *b { "true" } else { "false" }.into()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// 解析 Content Patcher Priority 字符串为可比较整数
pub(crate) fn parse_cp_priority(raw: Option<&str>) -> (i32, String) {
    let Some(s) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return (0, "Default".into());
    };
    let lower = s.to_ascii_lowercase();
    if let Ok(n) = lower.parse::<i32>() {
        return (n, s.to_owned());
    }
    let (base_name, offset) = if let Some((b, off)) = lower.split_once('+') {
        (b.trim(), off.trim().parse::<i32>().unwrap_or(0))
    } else if let Some((b, off)) = lower.split_once('-') {
        (b.trim(), -off.trim().parse::<i32>().unwrap_or(0))
    } else {
        (lower.as_str(), 0)
    };
    let base = match base_name {
        "lowest" => -1000,
        "early" | "soon" | "low" => -100,
        "default" | "medium" => 0,
        "high" => 100,
        "late" | "highest" => 1000,
        "exclusive" => 10000,
        _ => 0,
    };
    (base + offset, s.to_owned())
}

/// 生成简明可读的 When 条件中文提示
fn summarize_when(when: &Value, ctx: &TokenContext) -> Option<String> {
    let obj = when.as_object()?;
    if obj.is_empty() {
        return None;
    }
    let mut tags = Vec::new();
    for k in obj.keys() {
        let base = k.split(['|', ':']).next().unwrap_or(k).trim();
        let lower = base.to_ascii_lowercase();
        let tag = if lower == "season" {
            "季节条件"
        } else if lower.contains("weather") {
            "天气条件"
        } else if lower.contains("hearts") || lower.contains("relationship") {
            "好感/关系条件"
        } else if lower.contains("hasseenevent") || lower == "dayevent" {
            "事件/节日条件"
        } else if lower == "hasmod" {
            "联动模组条件"
        } else if lower.contains("location") || lower.contains("indoors") {
            "地点/室内外条件"
        } else if ctx.config_keys.contains_key(&lower) {
            "配置项开关"
        } else if lower == "hasfile" {
            continue;
        } else {
            "动态条件"
        };
        if !tags.contains(&tag) {
            tags.push(tag);
        }
    }
    if tags.is_empty() {
        Some("按条件生效".into())
    } else {
        Some(tags.join(" · "))
    }
}

#[derive(Clone)]
struct DiscoveredCharDef {
    npc_id: String,
    name_en: Option<String>,
    name_zh: Option<String>,
    is_full_definition: bool,
    can_receive_gifts: Option<bool>,
    texture_aliases: Vec<String>,
    /// `CanSocialize` 明确写成 true / false（含 "FALSE" 字符串）；游戏状态查询等动态写法为 None
    can_socialize: Option<bool>,
    /// 这条定义带 DisplayName 时，它是否只是占位（"???"、空串、只有标点）
    placeholder_name: Option<bool>,
}

#[derive(Clone)]
struct RawPatchRecord {
    action: String,
    /// 1 = CP, 2 = HDPortraits, 3 = Portraiture
    framework_rank: u8,
    priority_num: i32,
    priority_label: String,
    is_conditional: bool,
    condition_note: Option<String>,
    config_disabled: bool,
    partial_area: bool,
    /// 是否为事件临时道具/空白占位/野生小动物贴图（仅阻止阶段 2B 凭空新建假角色）
    skip_load_discovery: bool,
    target_raw: String,
    target_lower: String,
    /// EditData 触及的角色条目 key 与字段说明
    data_entries: Vec<(String, Vec<String>)>,
    /// Data/Events/* 提及的候选角色标识符
    event_actors: Vec<String>,
    /// 解析出的本地预览图片
    preview_assets: Vec<PreviewAssetItem>,
}

#[derive(Default)]
struct ComponentExtract {
    suite_key: String,
    suite_name: String,
    suite_category: String,
    suite_tier: String,
    is_translation_mod: bool,
    has_custom_companions_in_suite: bool,
    component_uid: String,
    component_rel_path: String,
    enabled: bool,
    dep_uids_lower: Vec<String>,
    char_defs: Vec<DiscoveredCharDef>,
    patches: Vec<RawPatchRecord>,
}

pub(crate) fn png_dimensions(p: &Path) -> (u32, u32) {
    let mut h = [0u8; 24];
    if fs::File::open(p)
        .and_then(|mut f| f.read_exact(&mut h))
        .is_err()
        || !h.starts_with(b"\x89PNG\r\n\x1a\n")
        || &h[12..16] != b"IHDR"
    {
        return (0, 0);
    }
    (
        u32::from_be_bytes([h[16], h[17], h[18], h[19]]),
        u32::from_be_bytes([h[20], h[21], h[22], h[23]]),
    )
}

fn build_preview_asset(
    mods_root: &Path,
    comp_dir: &Path,
    file_path: &Path,
    is_portrait_target: bool,
    group_hint: &str,
) -> Option<PreviewAssetItem> {
    let meta = file_path.symlink_metadata().ok()?;
    if link(&meta) || !meta.is_file() || meta.len() > MAX_IMAGE_BYTES {
        return None;
    }
    let ext = staging::ext(file_path);
    let (width, height) = match ext.as_str() {
        "png" => png_dimensions(file_path),
        "xnb" => xnb_dimensions(file_path)?,
        "jpg" | "jpeg" | "webp" => (0, 0),
        _ => return None,
    };
    let asset_id = txt(file_path.strip_prefix(mods_root).ok()?).replace('\\', "/");
    let rel_path = txt(file_path.strip_prefix(comp_dir).ok()?).replace('\\', "/");
    let label = file_path.file_stem()?.to_str()?.to_owned();
    // 宽度 >= 128 的立绘贴图均为 2 列 × N 行表情表（64×64 单格原版配角立绘仅 1 列，不裁切）
    let is_portrait_sheet = is_portrait_target && width >= 128 && height >= 64;
    let is_pixel_art = width > 0 && width <= 512 && height <= 1024;
    Some(PreviewAssetItem {
        asset_id,
        rel_path,
        label,
        group: group_hint.to_owned(),
        width,
        height,
        is_portrait_sheet,
        is_pixel_art,
        size_bytes: meta.len(),
    })
}

/// 在组件根目录范围内规范化带 . / .. 的相对路径；若试图越界逃出组件根目录则返回 None
pub(crate) fn normalize_rel_path(base_dir: &str, rel: &str) -> Option<String> {
    let mut stack: Vec<&str> = Vec::new();
    for seg in base_dir.split(['/', '\\']).chain(rel.split(['/', '\\'])) {
        match seg {
            "" | "." => {}
            ".." => {
                stack.pop()?;
            }
            other => stack.push(other),
        }
    }
    (!stack.is_empty()).then(|| stack.join("/"))
}

/// 按 FromFile 解析组件目录下的美化图片文件（基于按需惰性内存文件索引支持零冗余系统调用补全 .png / .xnb 与季节展开）
fn resolve_from_files(
    files: &LazyCompFiles<'_>,
    include_parent_rel: &str,
    from_raw: &str,
    target: &str,
    ctx: &TokenContext,
    is_portrait: bool,
) -> (Vec<PreviewAssetItem>, bool, bool) {
    let mut assets: Vec<PreviewAssetItem> = Vec::new();
    let mut used_cond = false;
    let mut unresolved = false;
    let group_hint = target.rsplit('/').next().unwrap_or(target);

    for part in split_outside_tokens(from_raw) {
        let seasons: &[Option<&str>] = if re!(r"(?i)\{\{\s*season\s*\}\}").is_match(part) {
            used_cond = true;
            &[Some("Spring"), Some("Summer"), Some("Fall"), Some("Winter")]
        } else {
            &[Some("Spring")]
        };
        for &season in seasons {
            let (expanded, cond, unres) = ctx.expand(part, Some(target), season);
            used_cond |= cond;
            if unres {
                unresolved = true;
                continue;
            }
            let clean_rel = expanded.replace('\\', "/");
            let clean_rel = clean_rel.trim();
            if clean_rel.is_empty() {
                continue;
            }
            let mut candidates = Vec::with_capacity(2);
            if !include_parent_rel.is_empty() {
                if let Some(norm) = normalize_rel_path(include_parent_rel, clean_rel) {
                    candidates.push(norm);
                }
            }
            if let Some(norm) = normalize_rel_path("", clean_rel) {
                if !candidates.contains(&norm) {
                    candidates.push(norm);
                }
            }

            let idx = files.index();
            let mut found = None;
            'outer: for base_rel in candidates {
                let has_ext = Path::new(&base_rel).extension().is_some();
                let tries: &[&str] = if has_ext {
                    &[""]
                } else {
                    &["", ".png", ".xnb", ".webp", ".jpg"]
                };
                for suffix in tries {
                    let try_rel = format!("{base_rel}{suffix}");
                    if let Some((full, _)) = idx.get(&try_rel) {
                        found = Some(full.as_path());
                        break 'outer;
                    }
                }
            }
            if let Some(full_path) = found {
                if let Some(item) = build_preview_asset(
                    files.mods_root,
                    files.comp_dir,
                    full_path,
                    is_portrait,
                    group_hint,
                ) {
                    if !assets.iter().any(|a| a.asset_id == item.asset_id) {
                        assets.push(item);
                    }
                }
            }
        }
    }
    (assets, used_cond, unresolved)
}

/// 从事件脚本键和值中提取真正参与事件的 NPC 标识符（避免将英文对话中的普通单词如 June / apples 误判为角色）
fn extract_event_actors_from_value(v: &Value, out: &mut HashSet<String>) {
    match v {
        Value::Object(map) => {
            for (k, val) in map {
                extract_event_key_preconditions(k, out);
                if let Some(script) = val.as_str() {
                    extract_event_script_commands(script, out);
                } else {
                    extract_event_actors_from_value(val, out);
                }
            }
        }
        Value::Array(arr) => {
            for item in arr {
                extract_event_actors_from_value(item, out);
            }
        }
        Value::String(s) => extract_event_script_commands(s, out),
        _ => {}
    }
}

fn extract_event_key_preconditions(key: &str, out: &mut HashSet<String>) {
    for seg in key.split('/').skip(1) {
        let mut iter = seg.split_whitespace();
        let Some(cmd) = iter.next() else {
            continue;
        };
        if matches!(cmd, "f" | "O" | "D" | "p") {
            if let Some(actor) = iter.next() {
                push_clean_actor(actor, out);
            }
        }
    }
}

fn extract_event_script_commands(script: &str, out: &mut HashSet<String>) {
    for (idx, seg) in script.split('/').enumerate() {
        let trimmed = seg.trim();
        if trimmed.is_empty() {
            continue;
        }
        // 标准事件第 3 段（idx == 2）为初始演员坐标列表：Actor X Y Dir ...
        if idx == 2 {
            let tokens: Vec<&str> = trimmed.split_whitespace().collect();
            if tokens.len() >= 4 && tokens.len().is_multiple_of(4) {
                let looks_like_coords = tokens
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|c| c[1].parse::<i32>().is_ok() && c[2].parse::<i32>().is_ok());
                if looks_like_coords {
                    for chunk in tokens.as_chunks::<4>().0 {
                        if !chunk[0].eq_ignore_ascii_case("farmer") {
                            push_clean_actor(chunk[0], out);
                        }
                    }
                    continue;
                }
            }
        }
        let mut words = trimmed.split_whitespace();
        let Some(cmd) = words.next() else {
            continue;
        };
        if matches!(
            cmd,
            "speak"
                | "splitSpeak"
                | "move"
                | "advancedMove"
                | "warp"
                | "emote"
                | "jump"
                | "faceDirection"
                | "showFrame"
                | "animate"
                | "positionOffset"
                | "shake"
                | "speed"
                | "textAboveHead"
        ) {
            if let Some(actor) = words.next() {
                if !actor.eq_ignore_ascii_case("farmer") {
                    push_clean_actor(actor, out);
                }
            }
        }
    }
}

fn push_clean_actor(raw: &str, out: &mut HashSet<String>) {
    let cleaned = raw.trim_matches(|c: char| !c.is_alphanumeric() && c != '_' && c != '-');
    if cleaned.len() >= 2
        && cleaned
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
    {
        out.insert(cleaned.to_owned());
    }
}

/// 中文总结 Data/Characters 修改的字段名称
fn translate_char_field(field_name: &str) -> &'static str {
    match field_name.to_ascii_lowercase().as_str() {
        "displayname" => "显示名",
        "birthseason" | "birthday" => "生日",
        "canberomanced" | "loveinterest" => "可结婚设定",
        "canreceivegifts" | "cansocialize" => "社交送礼权限",
        "home" | "homeregion" => "住处位置",
        "spouseroom" | "spousepatio" => "婚后房间/庭院",
        "appearance" | "texturename" => "外观切换规则",
        "friendsandfamily" => "亲友关系",
        "calendar" | "socialtab" => "日历与社交栏显示",
        "winterstargifts" => "冬日星礼物",
        "customfields" => "扩展自定义字段",
        _ => "角色属性",
    }
}

/// 判断一条 Load 规则是否属于事件临时道具/空白占位图/伴生小动物贴图（仅阻止阶段 2B 凭空新建假角色，不影响已注册角色的改动统计）
fn is_non_npc_load_hint(
    log_name: Option<&str>,
    from_file: Option<&str>,
    current_rel_dir: &str,
) -> bool {
    if let Some(ln) = log_name {
        if re!(r"(?i)placebo|temporary\s+actor|temp\s+actor|dummy").is_match(ln) {
            return true;
        }
    }
    if re!(
        r"(?i)(?:^|/)(?:eventfiles|events|tempactors|animals|critters|monsters|companions|miscellaneous|props)(?:/|$)"
    )
    .is_match(&current_rel_dir.replace('\\', "/"))
    {
        return true;
    }
    if let Some(ff) = from_file {
        let norm = ff.replace('\\', "/");
        if re!(
            r"(?i)(?:^|/)(?:eventfiles|tempactors|temporaryactors|animals|critters|monsters|companions|miscellaneous|props)/"
        )
        .is_match(&norm)
        {
            return true;
        }
        let stem = norm
            .rsplit('/')
            .next()
            .unwrap_or(&norm)
            .split('.')
            .next()
            .unwrap_or("")
            .trim();
        if matches!(
            stem.to_ascii_lowercase().as_str(),
            "blank" | "empty" | "null" | "invisible" | "transparent" | "placeholder" | "dummy"
        ) {
            return true;
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn parse_cp_doc(
    files: &LazyCompFiles<'_>,
    current_rel_dir: &str,
    doc: &Value,
    ctx: &mut TokenContext,
    i18n: &mut I18nDict,
    visited: &mut HashSet<String>,
    depth: usize,
    inherited_cond: bool,
    inherited_note: Option<&str>,
    inherited_disabled: bool,
    out: &mut ComponentExtract,
) {
    if depth > MAX_INCLUDE_DEPTH || visited.len() > MAX_INCLUDES_PER_COMPONENT {
        return;
    }
    ctx.ingest_dynamic_tokens(doc);
    let Some(changes) = scanner::field(doc, "Changes").as_array() else {
        return;
    };

    for change in changes {
        let Some(action_raw) = scanner::field(change, "Action").as_str() else {
            continue;
        };
        let action_trimmed = action_raw.trim();
        let action_lower = action_trimmed.to_ascii_lowercase();
        let when_val = scanner::field(change, "When");
        let has_when = !when_val.is_null();
        let local_eval = if has_when {
            ctx.eval_local_when(when_val)
        } else {
            None
        };
        let config_disabled = inherited_disabled || local_eval == Some(false);
        let own_note = if has_when {
            summarize_when(when_val, ctx)
        } else {
            None
        };
        let combined_note = match (inherited_note, own_note.as_deref()) {
            (Some(a), Some(b)) if a != b => Some(format!("{a} · {b}")),
            (Some(a), _) => Some(a.to_owned()),
            (None, Some(b)) => Some(b.to_owned()),
            (None, None) => None,
        };
        let patch_cond = inherited_cond || has_when;

        if action_lower == "include" {
            let Some(from_raw) = scanner::field(change, "FromFile").as_str() else {
                continue;
            };
            let idx = files.index();
            for piece in split_outside_tokens(from_raw) {
                if visited.len() >= MAX_INCLUDES_PER_COMPONENT {
                    break;
                }
                let (expanded, tok_cond, unres) = ctx.expand(piece, None, Some("Spring"));
                if unres || !expanded.to_ascii_lowercase().ends_with(".json") {
                    continue;
                }
                let rel_clean = expanded.replace('\\', "/");
                let rel_clean = rel_clean.trim();
                let mut candidates = Vec::with_capacity(2);
                if !current_rel_dir.is_empty() {
                    if let Some(norm) = normalize_rel_path(current_rel_dir, rel_clean) {
                        candidates.push(norm);
                    }
                }
                if let Some(norm) = normalize_rel_path("", rel_clean) {
                    if !candidates.contains(&norm) {
                        candidates.push(norm);
                    }
                }

                let mut resolved_rel_and_path = None;
                for cand in candidates {
                    if let Some((full, exact_rel)) = idx.get(&cand) {
                        resolved_rel_and_path = Some((exact_rel.clone(), full.clone()));
                        break;
                    }
                }
                let Some((norm_rel, inc_path)) = resolved_rel_and_path else {
                    continue;
                };
                let visit_key = norm_rel.to_ascii_lowercase();
                if !visited.insert(visit_key) {
                    // 防环：跳过已访问过的 Include 文件
                    continue;
                }
                if let Some(inc_doc) = read_json_bounded_inner(&inc_path, true) {
                    let next_dir = norm_rel.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
                    parse_cp_doc(
                        files,
                        next_dir,
                        &inc_doc,
                        ctx,
                        i18n,
                        visited,
                        depth + 1,
                        patch_cond || tok_cond,
                        combined_note.as_deref(),
                        config_disabled,
                        out,
                    );
                }
            }
            continue;
        }

        if !matches!(action_lower.as_str(), "load" | "editimage" | "editdata") {
            continue;
        }
        let Some(targets_str) = scanner::field(change, "Target").as_str() else {
            continue;
        };
        let (priority_num, priority_label) =
            parse_cp_priority(scanner::field(change, "Priority").as_str());
        let partial_area = !scanner::field(change, "ToArea").is_null();
        let from_file_raw = scanner::field(change, "FromFile").as_str();
        let log_name_raw = scanner::field(change, "LogName").as_str();
        let skip_load_discovery = action_lower == "load"
            && (out.has_custom_companions_in_suite
                || is_non_npc_load_hint(log_name_raw, from_file_raw, current_rel_dir));

        for raw_t in split_outside_tokens(targets_str) {
            let (expanded_t, target_tok_cond, target_unres) =
                ctx.expand(raw_t, None, Some("Spring"));
            let norm_t = expanded_t
                .replace('\\', "/")
                .trim()
                .trim_matches('/')
                .to_owned();
            let lower_t = norm_t.to_ascii_lowercase();

            let relevant = lower_t.starts_with("portraits/")
                || lower_t.starts_with("mods/hdportraits/")
                || (lower_t.starts_with("characters/")
                    && !lower_t.starts_with("characters/farmer/")
                    && !lower_t.starts_with("characters/monsters/")
                    && lower_t != "characters/farmer")
                || lower_t.starts_with("strings/schedules/")
                || lower_t == "data/characters"
                || lower_t == "data/npcdispositions"
                || lower_t == "data/npcgifttastes"
                || lower_t == "data/engagementdialogue"
                || lower_t.starts_with("data/events/");
            if !relevant {
                continue;
            }

            let mut is_cond = patch_cond || target_tok_cond || target_unres;
            let mut data_entries = Vec::new();
            let mut event_actors = Vec::new();
            let mut preview_assets = Vec::new();

            if lower_t == "data/characters" || lower_t == "data/npcdispositions" {
                collect_character_data_changes(
                    files.comp_dir,
                    change,
                    lower_t == "data/characters",
                    ctx,
                    i18n,
                    &mut out.char_defs,
                    &mut data_entries,
                );
            } else if lower_t == "data/npcgifttastes" || lower_t == "data/engagementdialogue" {
                collect_keyed_data_targets(change, ctx, &mut data_entries);
            } else if lower_t.starts_with("data/events/") {
                let mut actors = HashSet::new();
                for field_key in ["Entries", "Fields", "TextOperations"] {
                    extract_event_actors_from_value(scanner::field(change, field_key), &mut actors);
                }
                if action_lower == "load" {
                    if let Some(ff) = from_file_raw {
                        let (exp_ff, ff_cond, ff_unres) =
                            ctx.expand(ff, Some(&norm_t), Some("Spring"));
                        is_cond |= ff_cond || ff_unres;
                        if !ff_unres {
                            let idx = files.index();
                            let clean = exp_ff.replace('\\', "/");
                            let resolved = normalize_rel_path(current_rel_dir, &clean)
                                .and_then(|c| idx.get(&c))
                                .or_else(|| {
                                    normalize_rel_path("", &clean).and_then(|c| idx.get(&c))
                                })
                                .map(|(p, _)| p.as_path());
                            if let Some(p) = resolved {
                                if let Some(ev_doc) = read_json_bounded(p) {
                                    extract_event_actors_from_value(&ev_doc, &mut actors);
                                }
                            }
                        }
                    }
                }
                event_actors.extend(actors);
            } else if matches!(action_lower.as_str(), "load" | "editimage")
                && (lower_t.starts_with("portraits/")
                    || lower_t.starts_with("mods/hdportraits/")
                    || (lower_t.starts_with("characters/")
                        && !lower_t.starts_with("characters/dialogue/")
                        && !lower_t.starts_with("characters/schedules/")))
            {
                let is_portrait =
                    lower_t.starts_with("portraits/") || lower_t.starts_with("mods/hdportraits/");
                if let Some(ff) = from_file_raw {
                    let (assets, ff_cond, ff_unres) =
                        resolve_from_files(files, current_rel_dir, ff, &norm_t, ctx, is_portrait);
                    is_cond |= ff_cond || ff_unres;
                    preview_assets = assets;
                }
            }

            let action_canonical = match action_lower.as_str() {
                "load" => "Load",
                "editimage" => "EditImage",
                _ => "EditData",
            }
            .to_owned();

            out.patches.push(RawPatchRecord {
                action: action_canonical,
                framework_rank: if lower_t.starts_with("mods/hdportraits/") {
                    2
                } else {
                    1
                },
                priority_num,
                priority_label: priority_label.clone(),
                is_conditional: is_cond,
                condition_note: combined_note
                    .clone()
                    .or_else(|| is_cond.then(|| "动态 Token 条件".to_owned())),
                config_disabled,
                partial_area,
                skip_load_discovery,
                target_raw: norm_t,
                target_lower: lower_t,
                data_entries,
                event_actors,
                preview_assets,
            });
        }
    }
}

pub(crate) fn target_field_strings(change: &Value) -> Vec<String> {
    scanner::field(change, "TargetField")
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(json_scalar_str)
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn clean_npc_key(raw: &str, ctx: &TokenContext) -> Option<String> {
    let (expanded, _, unres) = ctx.expand(raw, None, Some("Spring"));
    if unres {
        return None;
    }
    let trimmed = expanded.trim();
    if trimmed.is_empty()
        || trimmed.contains(['/', '\\', '*', '?', '"', '<', '>', '|', ':'])
        || is_non_npc_asset(trimmed)
    {
        return None;
    }
    Some(trimmed.to_owned())
}

fn collect_character_data_changes(
    comp_dir: &Path,
    change: &Value,
    is_v16_characters: bool,
    ctx: &TokenContext,
    i18n: &mut I18nDict,
    char_defs: &mut Vec<DiscoveredCharDef>,
    data_entries: &mut Vec<(String, Vec<String>)>,
) {
    let tf = target_field_strings(change);
    if !tf.is_empty() {
        // TargetField: ["Sophia", "DisplayName"] 或 ["Sophia", "Appearance", ...]
        if let Some(npc_id) = clean_npc_key(&tf[0], ctx) {
            let mut touched = Vec::new();
            if let Some(field_name) = tf.get(1) {
                touched.push(translate_char_field(field_name).to_owned());
                if field_name.eq_ignore_ascii_case("DisplayName") {
                    if let Some(entries_obj) = scanner::field(change, "Entries").as_object() {
                        for v in entries_obj.values() {
                            if let Some(raw_dn) = v.as_str() {
                                let (en, zh) = i18n.resolve_display_name(comp_dir, raw_dn);
                                char_defs.push(DiscoveredCharDef {
                                    npc_id: npc_id.clone(),
                                    name_en: en,
                                    name_zh: zh,
                                    is_full_definition: false,
                                    can_receive_gifts: None,
                                    texture_aliases: Vec::new(),
                                    can_socialize: None,
                                    placeholder_name: Some(is_placeholder_display_name(raw_dn)),
                                });
                            }
                        }
                    }
                }
            } else if let Some(entries_obj) = scanner::field(change, "Entries").as_object() {
                for k in entries_obj.keys() {
                    let label = translate_char_field(k).to_owned();
                    if !touched.contains(&label) {
                        touched.push(label);
                    }
                    if k.eq_ignore_ascii_case("DisplayName") {
                        if let Some(raw_dn) = entries_obj[k].as_str() {
                            let (en, zh) = i18n.resolve_display_name(comp_dir, raw_dn);
                            char_defs.push(DiscoveredCharDef {
                                npc_id: npc_id.clone(),
                                name_en: en,
                                name_zh: zh,
                                is_full_definition: false,
                                can_receive_gifts: None,
                                texture_aliases: Vec::new(),
                                can_socialize: None,
                                placeholder_name: Some(is_placeholder_display_name(raw_dn)),
                            });
                        }
                    }
                }
            }
            data_entries.push((npc_id, touched));
        }
        return;
    }

    // Entries: 新增角色完整条目或整条替换
    if let Some(entries) = scanner::field(change, "Entries").as_object() {
        for (raw_key, val) in entries {
            let Some(npc_id) = clean_npc_key(raw_key, ctx) else {
                continue;
            };
            if val.is_null() {
                continue;
            }
            if is_v16_characters {
                if let Some(obj) = val.as_object() {
                    let raw_dn = scanner::field(val, "DisplayName").as_str();
                    let (name_en, name_zh) = raw_dn
                        .map(|s| {
                            let (exp, _, _) = ctx.expand(s, None, Some("Spring"));
                            i18n.resolve_display_name(comp_dir, &exp)
                        })
                        .unwrap_or((None, None));
                    let is_full = obj.keys().any(|k| {
                        matches!(
                            k.to_ascii_lowercase().as_str(),
                            "home" | "birthseason" | "gender" | "manner" | "cansocialize"
                        )
                    });
                    let can_receive_gifts = parse_can_receive_gifts(val);
                    let mut texture_aliases = Vec::new();
                    if let Some(tex) = scanner::field(val, "TextureName")
                        .as_str()
                        .map(str::trim)
                        .filter(|s| !s.is_empty() && !s.contains("{{"))
                    {
                        texture_aliases.push(tex.replace('\\', "/"));
                    }
                    if let Some(apps) = scanner::field(val, "Appearance").as_array() {
                        for app in apps {
                            for (fk, prefix) in
                                [("Portrait", "portraits/"), ("Sprite", "characters/")]
                            {
                                if let Some(p) = scanner::field(app, fk)
                                    .as_str()
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty() && !s.contains("{{"))
                                {
                                    let norm = p.replace('\\', "/");
                                    let stripped = if norm.to_ascii_lowercase().starts_with(prefix)
                                    {
                                        norm[prefix.len()..].to_owned()
                                    } else {
                                        norm
                                    };
                                    if !stripped.is_empty() && !texture_aliases.contains(&stripped)
                                    {
                                        texture_aliases.push(stripped);
                                    }
                                }
                            }
                        }
                    }
                    let mut touched = Vec::new();
                    if is_full {
                        touched.push("角色基础定义".into());
                    }
                    for k in obj.keys() {
                        let label = translate_char_field(k).to_owned();
                        if label != "角色属性" && !touched.contains(&label) {
                            touched.push(label);
                        }
                    }
                    char_defs.push(DiscoveredCharDef {
                        npc_id: npc_id.clone(),
                        name_en,
                        name_zh,
                        is_full_definition: is_full,
                        can_receive_gifts,
                        texture_aliases,
                        can_socialize: parse_explicit_bool(scanner::field(val, "CanSocialize")),
                        placeholder_name: raw_dn.map(is_placeholder_display_name),
                    });
                    data_entries.push((npc_id, touched));
                }
            } else if let Some(disp) = val.as_str() {
                // 1.5 Data/NPCDispositions: 第 12 段（索引 11）为 DisplayName
                let segments: Vec<&str> = disp.split('/').collect();
                let (name_en, name_zh) = segments
                    .get(11)
                    .map(|s| i18n.resolve_display_name(comp_dir, s))
                    .unwrap_or((None, None));
                char_defs.push(DiscoveredCharDef {
                    npc_id: npc_id.clone(),
                    name_en,
                    name_zh,
                    is_full_definition: segments.len() >= 5,
                    can_receive_gifts: None,
                    texture_aliases: Vec::new(),
                    can_socialize: None,
                    placeholder_name: segments.get(11).map(|n| is_placeholder_display_name(n)),
                });
                data_entries.push((npc_id, vec!["旧版角色定义 (NPCDispositions)".into()]));
            }
        }
    }

    // Fields: 修改既有角色的部分字段
    if let Some(fields) = scanner::field(change, "Fields").as_object() {
        for (raw_key, val) in fields {
            let Some(npc_id) = clean_npc_key(raw_key, ctx) else {
                continue;
            };
            let mut touched = Vec::new();
            if let Some(obj) = val.as_object() {
                for (fk, fv) in obj {
                    let label = if fk == "11" && !is_v16_characters {
                        "显示名".to_owned()
                    } else {
                        translate_char_field(fk).to_owned()
                    };
                    if !touched.contains(&label) {
                        touched.push(label);
                    }
                    if fk.eq_ignore_ascii_case("DisplayName") || (fk == "11" && !is_v16_characters)
                    {
                        if let Some(raw_dn) = fv.as_str() {
                            let (en, zh) = i18n.resolve_display_name(comp_dir, raw_dn);
                            char_defs.push(DiscoveredCharDef {
                                npc_id: npc_id.clone(),
                                name_en: en,
                                name_zh: zh,
                                is_full_definition: false,
                                can_receive_gifts: None,
                                texture_aliases: Vec::new(),
                                can_socialize: None,
                                placeholder_name: Some(is_placeholder_display_name(raw_dn)),
                            });
                        }
                    }
                }
            }
            data_entries.push((npc_id, touched));
        }
    }

    collect_text_operations_targets(change, ctx, data_entries);
}

/// 教室座位、站位之类的占位槽（SEAT1~SEAT17、Slot_3），不是角色。
fn is_placeholder_npc(name: &str) -> bool {
    re!(r"(?i)^(?:seat|slot|chair|spot|position)[_\-]?\d+$").is_match(name.trim())
}

/// 名字里带独立的 Fake 词（ScarlettFake、collectorcp_FakeDrone）：剧情用的假人替身，不是角色。
fn is_fake_double(name: &str) -> bool {
    re!(r"(?:^|[^A-Za-z]|[a-z0-9])Fake(?:[^a-z]|$)").is_match(name)
        || re!(r"(?i)(?:^|[_.\-\s])fake(?:[_.\-\s]|$)").is_match(name)
}

/// 名字是某位原版角色加前后缀（MarlonFay、MorrisJoja、SVE_Henchman、…_TheMrQi）时返回该原版角色的 key。
fn vanilla_variant_owner(name: &str) -> Option<String> {
    let mut best: Option<(usize, &'static str)> = None;
    for v in VANILLA_NPCS {
        for known in std::iter::once(v.id).chain(v.aliases.iter().copied()) {
            let k = known.to_ascii_lowercase();
            if is_name_variant_of(name, &k) && best.is_none_or(|(len, _)| k.len() > len) {
                best = Some((k.len(), v.id));
            }
        }
    }
    best.map(|(_, id)| id.to_ascii_lowercase())
}

/// 字段明确写成布尔或 "true" / "false" 字符串（不分大小写）时取值，其余（游戏状态查询等）为 None。
fn parse_explicit_bool(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::String(s) if s.trim().eq_ignore_ascii_case("false") => Some(false),
        Value::String(s) if s.trim().eq_ignore_ascii_case("true") => Some(true),
        _ => None,
    }
}

/// 显示名只是占位：空串、"???"、只有标点或符号（没有任何字母、数字、汉字）。
pub(super) fn is_placeholder_display_name(raw: &str) -> bool {
    !raw.chars().any(char::is_alphanumeric)
}

fn parse_can_receive_gifts(val: &Value) -> Option<bool> {
    for key in ["CanReceiveGifts", "CanSocialize"] {
        let f = scanner::field(val, key);
        match f {
            Value::Bool(false) => return Some(false),
            Value::String(s) if s.trim().eq_ignore_ascii_case("false") => return Some(false),
            _ => {}
        }
    }
    for key in ["CanReceiveGifts", "CanSocialize"] {
        let f = scanner::field(val, key);
        match f {
            Value::Bool(true) => return Some(true),
            Value::String(s) if s.trim().eq_ignore_ascii_case("true") => return Some(true),
            _ => {}
        }
    }
    None
}

fn collect_keyed_data_targets(
    change: &Value,
    ctx: &TokenContext,
    data_entries: &mut Vec<(String, Vec<String>)>,
) {
    let tf = target_field_strings(change);
    if let Some(first) = tf.first() {
        if let Some(npc_id) = clean_npc_key(first, ctx) {
            data_entries.push((npc_id, Vec::new()));
        }
    }
    for section in ["Entries", "Fields"] {
        if let Some(obj) = scanner::field(change, section).as_object() {
            for raw_k in obj.keys() {
                if let Some(npc_id) = clean_npc_key(raw_k, ctx) {
                    if !data_entries
                        .iter()
                        .any(|(id, _)| id.eq_ignore_ascii_case(&npc_id))
                    {
                        data_entries.push((npc_id, Vec::new()));
                    }
                }
            }
        }
    }
    collect_text_operations_targets(change, ctx, data_entries);
}

fn collect_text_operations_targets(
    change: &Value,
    ctx: &TokenContext,
    data_entries: &mut Vec<(String, Vec<String>)>,
) {
    let Some(ops) = scanner::field(change, "TextOperations").as_array() else {
        return;
    };
    for op in ops {
        let Some(target_arr) = scanner::field(op, "Target").as_array() else {
            continue;
        };
        if target_arr.len() >= 2 {
            let head = target_arr[0].as_str().unwrap_or("");
            if head.eq_ignore_ascii_case("Entries") || head.eq_ignore_ascii_case("Fields") {
                if let Some(raw_npc) = target_arr[1].as_str() {
                    if let Some(npc_id) = clean_npc_key(raw_npc, ctx) {
                        if !data_entries
                            .iter()
                            .any(|(id, _)| id.eq_ignore_ascii_case(&npc_id))
                        {
                            data_entries.push((npc_id, Vec::new()));
                        }
                    }
                }
            }
        }
    }
}

/// 扫描 Portraiture（含 Mods/Portraiture/Portraits/<包名>/*.png 及 ContentPackFor Portraiture）与 HD Portraits 内容包
fn collect_portrait_framework_pack(
    mods_root: &Path,
    comp_dir: &Path,
    framework_label: &str,
    framework_rank: u8,
    only_portraits_subdir: bool,
    out: &mut ComponentExtract,
) {
    let scan_root = if only_portraits_subdir {
        let Ok(p) = checked(comp_dir, "Portraits") else {
            return;
        };
        if !p.is_dir() {
            return;
        }
        p
    } else {
        comp_dir.to_owned()
    };

    let mut files: Vec<PathBuf> = walkdir::WalkDir::new(&scan_root)
        .follow_links(false)
        .follow_root_links(false)
        .max_depth(4)
        .into_iter()
        .filter_entry(|e| {
            !e.file_type().is_symlink()
                && e.path().symlink_metadata().is_ok_and(|m| !link(&m))
                && (e.depth() == 0
                    || !e.file_type().is_dir()
                    || !e.path().join("manifest.json").exists())
        })
        .flatten()
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .collect();
    files.sort();

    for path in files {
        let ext = staging::ext(&path);
        if !matches!(ext.as_str(), "png" | "webp" | "jpg" | "jpeg" | "xnb") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        // 跳过备份或说明类图片（如 (original)AminaSBV.png、preview.png、icon.png）
        if stem.starts_with('(')
            || stem.starts_with('.')
            || matches!(
                stem.to_ascii_lowercase().as_str(),
                "icon" | "preview" | "thumbnail" | "cover" | "avatar"
            )
        {
            continue;
        }
        let pack_note = path
            .strip_prefix(&scan_root)
            .ok()
            .and_then(|rel| rel.components().next())
            .and_then(|c| {
                let s = c.as_os_str().to_str()?;
                (path.parent() != Some(scan_root.as_path())).then(|| format!("立绘包：{s}"))
            });
        let Some(asset) = build_preview_asset(mods_root, comp_dir, &path, true, stem) else {
            continue;
        };
        let target_raw = format!("Portraits/{stem}");
        let target_lower = target_raw.to_ascii_lowercase();
        out.patches.push(RawPatchRecord {
            action: framework_label.to_owned(),
            framework_rank,
            priority_num: 0,
            priority_label: framework_label.to_owned(),
            is_conditional: false,
            condition_note: pack_note,
            config_disabled: false,
            partial_area: false,
            skip_load_discovery: false,
            target_raw,
            target_lower,
            data_entries: Vec::new(),
            event_actors: Vec::new(),
            preview_assets: vec![asset],
        });
    }
}

fn extract_component(
    mods_root: &Path,
    suite: &ModSuite,
    comp: &ModComponent,
    enabled_uids: &Arc<HashSet<String>>,
) -> ComponentExtract {
    let has_custom_companions_in_suite = suite.components.iter().any(|c| {
        c.dependencies.iter().any(|d| {
            d.is_content_pack_for
                && d.unique_id
                    .eq_ignore_ascii_case("PeacefulEnd.CustomCompanions")
        })
    });
    let mut out = ComponentExtract {
        suite_key: suite.suite_key.clone(),
        suite_name: suite.display_name.clone(),
        suite_category: suite.category.clone(),
        suite_tier: suite.priority_tier.clone(),
        is_translation_mod: suite.localization_mode == "standalone_translation_mod"
            || scanner::standalone(comp),
        has_custom_companions_in_suite,
        component_uid: comp.unique_id.clone(),
        component_rel_path: comp.rel_path.clone(),
        enabled: comp.enabled,
        dep_uids_lower: comp
            .dependencies
            .iter()
            .map(|d| d.unique_id.to_ascii_lowercase())
            .collect(),
        ..Default::default()
    };
    let Ok(comp_dir) = checked(mods_root, &comp.rel_path) else {
        return out;
    };
    if comp.is_builtin {
        return out;
    }

    let uid_lower = comp.unique_id.to_ascii_lowercase();
    if uid_lower == "platonymous.portraiture" || uid_lower.ends_with(".portraiture") {
        collect_portrait_framework_pack(mods_root, &comp_dir, "Portraiture", 3, true, &mut out);
    }

    let cp_pack = comp.dependencies.iter().any(|d| {
        d.is_content_pack_for
            && d.unique_id
                .eq_ignore_ascii_case("Pathoschild.ContentPatcher")
    });
    let portraiture_pack = comp.dependencies.iter().any(|d| {
        d.is_content_pack_for
            && (d.unique_id.eq_ignore_ascii_case("Platonymous.Portraiture")
                || d.unique_id.to_ascii_lowercase().ends_with(".portraiture"))
    });
    let hd_portraits_pack = comp.dependencies.iter().any(|d| {
        d.is_content_pack_for
            && (d
                .unique_id
                .eq_ignore_ascii_case("tlitookilakin.HDPortraits")
                || d.unique_id.to_ascii_lowercase().ends_with(".hdportraits"))
    });

    if portraiture_pack {
        collect_portrait_framework_pack(mods_root, &comp_dir, "Portraiture", 3, false, &mut out);
    }
    if hd_portraits_pack {
        collect_portrait_framework_pack(mods_root, &comp_dir, "HDPortraits", 2, false, &mut out);
    }
    if cp_pack {
        if let Ok(content_path) = checked(&comp_dir, "content.json") {
            // 根 content.json 同样走关键字快速预筛，纯物品/建筑/家具/地图 CP 包零 JSON 解析、零目录遍历
            if let Some(root_doc) = read_json_bounded_inner(&content_path, true) {
                let files = LazyCompFiles::new(mods_root, &comp_dir);
                let mut ctx = TokenContext::from_root_doc(
                    &comp_dir,
                    &comp.unique_id,
                    &root_doc,
                    enabled_uids.clone(),
                );
                let mut i18n = I18nDict::default();
                let mut visited = HashSet::new();
                visited.insert("content.json".into());
                parse_cp_doc(
                    &files,
                    "",
                    &root_doc,
                    &mut ctx,
                    &mut i18n,
                    &mut visited,
                    0,
                    false,
                    None,
                    false,
                    &mut out,
                );
            }
        }
    }
    out
}

// ─────────────────────── 角色注册表、归类聚合、冲突与赢家计算 ───────────────────────

#[derive(Clone)]
struct RegisteredNpc {
    id: String,
    name_en: String,
    name_zh: Option<String>,
    is_vanilla: bool,
    vanilla_xnb: Option<&'static str>,
    source_suite_key: Option<String>,
    source_suite_name: Option<String>,
    source_component_uid_lower: Option<String>,
    source_enabled: bool,
    source_rank: (u8, u8, u8),
    can_receive_gifts: bool,
    /// 在 Data/Characters 或 Data/NPCDispositions 里有过定义
    from_char_def: bool,
    /// 合并所有定义后的 CanSocialize（任一处明确为 true 即 true）
    can_socialize: Option<bool>,
    /// 所有带 DisplayName 的定义都只是占位名
    placeholder_name: Option<bool>,
}

impl RegisteredNpc {
    /// 并入一条 Data/Characters / NPCDispositions 定义里与「幕后角色」判定有关的字段
    fn absorb_def(&mut self, def: &DiscoveredCharDef) {
        self.from_char_def = true;
        match def.can_socialize {
            Some(true) => self.can_socialize = Some(true),
            Some(false) if self.can_socialize.is_none() => self.can_socialize = Some(false),
            _ => {}
        }
        if let Some(p) = def.placeholder_name {
            self.placeholder_name = Some(self.placeholder_name.unwrap_or(true) && p);
        }
    }
}

struct NpcRegistry {
    /// 小写规范 ID -> RegisteredNpc
    by_id: HashMap<String, RegisteredNpc>,
    /// 小写别名（如 parrotboy、aminasbv/aminasbv） -> 小写规范 ID
    aliases: HashMap<String, String>,
    /// 按长度降序排列的已知键（用于将 <KnownNpc>_<Variant> 精准归入对应角色）
    known_prefixes_desc: Vec<(String, String)>,
}

impl NpcRegistry {
    fn new() -> Self {
        let mut by_id = HashMap::new();
        let mut aliases = HashMap::new();
        for v in VANILLA_NPCS {
            let key = v.id.to_ascii_lowercase();
            aliases.insert(key.clone(), key.clone());
            for &a in v.aliases {
                aliases.insert(a.to_ascii_lowercase(), key.clone());
            }
            by_id.insert(
                key,
                RegisteredNpc {
                    id: v.id.to_owned(),
                    name_en: v.name_en.to_owned(),
                    name_zh: Some(v.name_zh.to_owned()),
                    is_vanilla: true,
                    vanilla_xnb: Some(v.xnb_portrait),
                    source_suite_key: None,
                    source_suite_name: None,
                    source_component_uid_lower: None,
                    source_enabled: true,
                    source_rank: (255, 255, 255),
                    can_receive_gifts: v.giftable,
                    from_char_def: false,
                    can_socialize: None,
                    placeholder_name: None,
                },
            );
        }
        Self {
            by_id,
            aliases,
            known_prefixes_desc: Vec::new(),
        }
    }

    fn rebuild_prefix_index(&mut self) {
        let mut pairs: Vec<(String, String)> = self
            .aliases
            .iter()
            .map(|(alias, canon)| (alias.clone(), canon.clone()))
            .collect();
        pairs.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.0.cmp(&b.0)));
        self.known_prefixes_desc = pairs;
    }

    /// 将贴图或对话路径尾巴（如 "Abigail_Beach"、"ParrotBoy_Winter"、"AminaSBV/AminaSBV_Winter"）解析到规范角色 key
    fn match_asset_subject(&self, raw_tail: &str) -> Option<String> {
        let clean = raw_tail.trim().trim_matches('/');
        if clean.is_empty() {
            return None;
        }
        // 剥离对话语言后缀（如 Abigail.zh-CN -> Abigail）
        let clean =
            re!(r"(?i)\.(?:zh-cn|de-de|es-es|fr-fr|hu-hu|it-it|ja-jp|ko-kr|pt-br|ru-ru|tr-tr)$")
                .replace(clean, "");
        let lower = clean.to_ascii_lowercase();
        if let Some(canon) = self.aliases.get(&lower) {
            return Some(canon.clone());
        }
        // 按最长已知角色或别名匹配 <Known>_<Variant>（如 Maddie_Merida -> Maddie, Krobus_Trenchcoat -> Krobus）
        for (alias, canon) in &self.known_prefixes_desc {
            if lower.len() > alias.len()
                && lower.starts_with(alias.as_str())
                && matches!(lower.as_bytes()[alias.len()], b'_' | b'-' | b'.')
            {
                return Some(canon.clone());
            }
        }
        if let Some((head, _)) = lower.split_once(['_', '-', '.']) {
            if let Some(canon) = self.aliases.get(head) {
                return Some(canon.clone());
            }
        }
        // 若路径形如 Folder/File_Variant，再尝试末段文件名匹配（如 Mods/Portraiture 或子目录贴图）
        if let Some((_, leaf_part)) = lower.rsplit_once('/') {
            if let Some(canon) = self.aliases.get(leaf_part) {
                return Some(canon.clone());
            }
            for (alias, canon) in &self.known_prefixes_desc {
                if leaf_part.len() > alias.len()
                    && leaf_part.starts_with(alias.as_str())
                    && matches!(leaf_part.as_bytes()[alias.len()], b'_' | b'-' | b'.')
                {
                    return Some(canon.clone());
                }
            }
        }
        None
    }
}

impl NpcRegistry {
    /// 名字是否为某个已识别角色（规范 ID、别名或英文显示名）加后缀 / 前缀得到的变体；取最长且唯一的那个角色
    fn variant_owner(&self, name: &str) -> Option<String> {
        let mut best: Option<(usize, &str)> = None;
        let mut tie = false;
        let names_en = self
            .by_id
            .iter()
            .map(|(k, r)| (r.name_en.to_ascii_lowercase(), k.as_str()));
        let aliases = self.aliases.iter().map(|(a, k)| (a.clone(), k.as_str()));
        for (known, canon) in aliases.chain(names_en) {
            if !is_name_variant_of(name, &known) {
                continue;
            }
            match best {
                Some((len, c)) if known.len() < len || (known.len() == len && c == canon) => {}
                Some((len, _)) if known.len() == len => tie = true,
                _ => {
                    best = Some((known.len(), canon));
                    tie = false;
                }
            }
        }
        if tie {
            return None;
        }
        best.map(|(_, c)| c.to_owned())
    }
}

/// `name` 是否为 `known_lower`（小写、纯字母数字、≥ 3 个字符）加后缀或前缀得到的贴图名：
/// 后缀式 Known + 大写 / 数字 / 分隔符（ClaireJoja、AriMarket、Abigail2）；
/// 前缀式 前缀 + 分隔符或驼峰边界 + Known（WinterIndoor_LuoTianYi、TempMadDog）。
/// 驼峰边界避免把 Samantha 当成 Sam 的变体。
fn is_name_variant_of(name: &str, known_lower: &str) -> bool {
    let k = known_lower.len();
    let n = name.as_bytes();
    if k < 3 || n.len() <= k || !known_lower.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return false;
    }
    let is_sep = |b: u8| matches!(b, b'_' | b'-' | b'.' | b' ');
    if name
        .get(..k)
        .is_some_and(|h| h.eq_ignore_ascii_case(known_lower))
    {
        let next = n[k];
        if is_sep(next)
            || next.is_ascii_digit()
            || (next.is_ascii_uppercase() && !n[k - 1].is_ascii_uppercase())
        {
            return true;
        }
    }
    let start = n.len() - k;
    if name
        .get(start..)
        .is_some_and(|t| t.eq_ignore_ascii_case(known_lower))
    {
        let prev = n[start - 1];
        if is_sep(prev)
            || (n[start].is_ascii_uppercase()
                && (prev.is_ascii_lowercase() || prev.is_ascii_digit()))
        {
            return true;
        }
    }
    false
}

/// 剧情临时演员贴图：Temp / Tmp 开头，后面紧跟大写、数字或分隔符（TempMadDog、Tmp_Guard；不含 Tempest）
fn is_temp_actor(name: &str) -> bool {
    let n = name.as_bytes();
    ["temp", "tmp"].iter().any(|p| {
        let k = p.len();
        n.len() > k
            && name.get(..k).is_some_and(|h| h.eq_ignore_ascii_case(p))
            && (matches!(n[k], b'_' | b'-' | b'.')
                || n[k].is_ascii_digit()
                || (n[k].is_ascii_uppercase() && n[1..k].iter().all(u8::is_ascii_lowercase)))
    })
}

fn tier_weight(tier: &str) -> u8 {
    match tier {
        "expansion" => 3,
        "normal" => 2,
        "cosmetic" => 1,
        _ => 0,
    }
}

/// 计算组件拓扑加载顺序：被依赖的前置排前，依赖它的补丁排后，同层按 SMAPI OrdinalIgnoreCase 路径排序
fn compute_component_load_order(extracts: &[ComponentExtract]) -> HashMap<String, usize> {
    let mut indices: Vec<usize> = (0..extracts.len()).collect();
    indices.sort_by(|&a, &b| {
        extracts[a]
            .component_rel_path
            .to_ascii_uppercase()
            .cmp(&extracts[b].component_rel_path.to_ascii_uppercase())
            .then_with(|| {
                extracts[a]
                    .component_uid
                    .to_ascii_uppercase()
                    .cmp(&extracts[b].component_uid.to_ascii_uppercase())
            })
    });

    let mut uid_to_pos = HashMap::<String, usize>::new();
    for (pos, &idx) in indices.iter().enumerate() {
        uid_to_pos
            .entry(extracts[idx].component_uid.to_ascii_lowercase())
            .or_insert(pos);
    }

    let n = indices.len();
    let mut indegree = vec![0usize; n];
    let mut adj = vec![Vec::<usize>::new(); n];
    for (pos, &idx) in indices.iter().enumerate() {
        for dep in &extracts[idx].dep_uids_lower {
            if let Some(&dep_pos) = uid_to_pos.get(dep) {
                if dep_pos != pos {
                    adj[dep_pos].push(pos);
                    indegree[pos] += 1;
                }
            }
        }
    }

    // 使用最小堆保持无依赖关系时的字母序稳定性
    let mut ready = std::collections::BinaryHeap::<std::cmp::Reverse<usize>>::new();
    for (pos, &deg) in indegree.iter().enumerate() {
        if deg == 0 {
            ready.push(std::cmp::Reverse(pos));
        }
    }
    let mut order_rank = HashMap::with_capacity(n);
    let mut rank_counter = 0usize;
    let mut visited = vec![false; n];
    while let Some(std::cmp::Reverse(u)) = ready.pop() {
        visited[u] = true;
        let idx = indices[u];
        order_rank.insert(extracts[idx].component_rel_path.clone(), rank_counter);
        rank_counter += 1;
        for &v in &adj[u] {
            indegree[v] = indegree[v].saturating_sub(1);
            if indegree[v] == 0 {
                ready.push(std::cmp::Reverse(v));
            }
        }
    }
    for (u, &seen) in visited.iter().enumerate() {
        if !seen {
            let idx = indices[u];
            order_rank.insert(extracts[idx].component_rel_path.clone(), rank_counter);
            rank_counter += 1;
        }
    }
    order_rank
}

#[derive(Default)]
struct SuiteCategoryBucket {
    suite_key: String,
    display_name: String,
    category: String,
    enabled: bool,
    actions: Vec<String>,
    targets: Vec<String>,
    /// 目标资源小写路径 -> 该启用套件在其上发起 Load 的最高 Priority
    load_targets_prio: HashMap<String, i32>,
    char_fields_touched: Vec<String>,
    best_framework_rank: u8,
    best_base_full: bool,
    best_action_phase: u8,
    best_priority_num: i32,
    best_priority_label: String,
    best_load_order: usize,
    has_active_visual_patch: bool,
    all_conditional: bool,
    any_conditional: bool,
    condition_notes: Vec<String>,
    is_rough: bool,
    preview_assets: Vec<PreviewAssetItem>,
    initialized: bool,
}

impl SuiteCategoryBucket {
    #[allow(clippy::too_many_arguments)]
    fn record(
        &mut self,
        comp: &ComponentExtract,
        load_order: usize,
        action: &str,
        framework_rank: u8,
        priority_num: i32,
        priority_label: &str,
        target_display: &str,
        target_lower: &str,
        is_base_visual: bool,
        partial_area: bool,
        is_conditional: bool,
        condition_note: Option<&str>,
        config_disabled: bool,
        char_fields: &[String],
        is_rough: bool,
        assets: &[PreviewAssetItem],
    ) {
        if !self.initialized {
            self.initialized = true;
            self.suite_key = comp.suite_key.clone();
            self.display_name = comp.suite_name.clone();
            self.category = comp.suite_category.clone();
            self.enabled = comp.enabled;
            self.all_conditional = is_conditional;
            self.best_priority_num = priority_num;
            self.best_priority_label = priority_label.to_owned();
        } else {
            self.enabled |= comp.enabled;
            self.all_conditional &= is_conditional;
        }
        self.any_conditional |= is_conditional;
        self.is_rough |= is_rough;

        if !self.actions.iter().any(|a| a == action) {
            self.actions.push(action.to_owned());
        }
        if !target_display.is_empty()
            && !self
                .targets
                .iter()
                .any(|t| t.eq_ignore_ascii_case(target_display))
        {
            self.targets.push(target_display.to_owned());
        }
        if action == "Load" && comp.enabled && !config_disabled && !target_lower.is_empty() {
            self.load_targets_prio
                .entry(target_lower.to_owned())
                .and_modify(|cur| *cur = (*cur).max(priority_num))
                .or_insert(priority_num);
        }
        if let Some(note) = condition_note {
            if !note.is_empty() && !self.condition_notes.iter().any(|n| n == note) {
                self.condition_notes.push(note.to_owned());
            }
        }
        for f in char_fields {
            if !self.char_fields_touched.contains(f) {
                self.char_fields_touched.push(f.clone());
            }
        }

        // 记录该模组在立绘/外观覆盖链上的最高生效优先级
        if comp.enabled && !config_disabled {
            let action_phase = match action {
                "Portraiture" | "HDPortraits" | "EditImage" => 2,
                "Load" => 1,
                _ => 0,
            };
            let base_full = is_base_visual && !partial_area;
            let cand_key = (
                framework_rank,
                base_full,
                action_phase,
                priority_num,
                load_order,
            );
            let cur_key = (
                self.best_framework_rank,
                self.best_base_full,
                self.best_action_phase,
                self.best_priority_num,
                self.best_load_order,
            );
            if !self.has_active_visual_patch || cand_key >= cur_key {
                self.has_active_visual_patch = true;
                self.best_framework_rank = framework_rank;
                self.best_base_full = base_full;
                self.best_action_phase = action_phase;
                self.best_priority_num = priority_num;
                self.best_priority_label = priority_label.to_owned();
                self.best_load_order = load_order;
            }
        }

        // 被本地配置关闭的分支素材排在有效素材后面
        for a in assets {
            if !self.preview_assets.iter().any(|x| x.asset_id == a.asset_id) {
                if config_disabled {
                    self.preview_assets.push(a.clone());
                } else {
                    // 优先将当前激活分支的基础图放前面
                    let insert_front = is_base_visual
                        && !re!(r"(?i)winter|beach|hospital|joja|alt").is_match(&a.label);
                    if insert_front && !self.preview_assets.is_empty() {
                        self.preview_assets.insert(0, a.clone());
                    } else {
                        self.preview_assets.push(a.clone());
                    }
                }
            }
        }
    }

    fn build_summary(&self, kind: EditKind, is_source_mod: bool) -> String {
        match kind {
            EditKind::Portrait => {
                if self.actions.iter().any(|a| a == "Portraiture") {
                    format!(
                        "Portraiture 高清立绘（{} 张贴图）",
                        self.preview_assets.len().max(self.targets.len())
                    )
                } else if self.actions.iter().any(|a| a == "HDPortraits") {
                    "HD Portraits 高清立绘包".into()
                } else {
                    summarize_visual_variants("立绘", &self.targets, &self.actions, is_source_mod)
                }
            }
            EditKind::Appearance => {
                summarize_visual_variants("行走图外观", &self.targets, &self.actions, is_source_mod)
            }
            EditKind::Dialogue => {
                let has_marriage = self.targets.iter().any(|t| {
                    t.to_ascii_lowercase().contains("marriagedialogue")
                        || t.to_ascii_lowercase().contains("engagementdialogue")
                });
                let has_daily = self.targets.iter().any(|t| {
                    !t.to_ascii_lowercase().contains("marriagedialogue")
                        && !t.to_ascii_lowercase().contains("engagementdialogue")
                });
                match (has_daily, has_marriage) {
                    (true, true) => "修改日常与婚后对话".into(),
                    (false, true) => "修改婚后/订婚对话".into(),
                    _ => {
                        if is_source_mod {
                            "载入角色初始日常对话".into()
                        } else {
                            "修改或扩展日常对话".into()
                        }
                    }
                }
            }
            EditKind::Schedule => {
                if is_source_mod && self.actions.iter().any(|a| a == "Load") {
                    "定义角色初始行动日程".into()
                } else {
                    "修改每日行动日程".into()
                }
            }
            EditKind::CharacterData => {
                if self.char_fields_touched.is_empty() {
                    if is_source_mod {
                        "新增角色基础定义".into()
                    } else {
                        "修改角色数据条目".into()
                    }
                } else {
                    let preview: Vec<&str> = self
                        .char_fields_touched
                        .iter()
                        .map(String::as_str)
                        .take(5)
                        .collect();
                    if is_source_mod {
                        format!("新增角色定义（{}）", preview.join("、"))
                    } else {
                        format!("修改角色数据：{}", preview.join("、"))
                    }
                }
            }
            EditKind::GiftTastes => {
                if is_source_mod {
                    "定义角色礼物喜好".into()
                } else {
                    "修改礼物喜好条目".into()
                }
            }
            EditKind::Events => {
                let locs: Vec<String> = self
                    .targets
                    .iter()
                    .filter_map(|t| t.rsplit('/').next())
                    .take(4)
                    .map(str::to_owned)
                    .collect();
                if locs.is_empty() {
                    "事件脚本提及该角色（粗略识别）".into()
                } else {
                    format!(
                        "事件脚本提及（粗略）：{}{}",
                        locs.join("、"),
                        if self.targets.len() > 4 {
                            format!(" 等 {} 处场景", self.targets.len())
                        } else {
                            String::new()
                        }
                    )
                }
            }
        }
    }
}

fn summarize_visual_variants(
    noun: &str,
    targets: &[String],
    actions: &[String],
    is_source_mod: bool,
) -> String {
    let mut has_base = false;
    let mut variants = Vec::new();
    for t in targets {
        let lower = t.to_ascii_lowercase();
        if lower.contains("_beach") {
            if !variants.contains(&"海滩") {
                variants.push("海滩");
            }
        } else if lower.contains("_winter") {
            if !variants.contains(&"冬季") {
                variants.push("冬季");
            }
        } else if lower.contains("_spring") || lower.contains("_summer") || lower.contains("_fall")
        {
            if !variants.contains(&"四季换装") {
                variants.push("四季换装");
            }
        } else if lower.contains("_hospital") || lower.contains("_joja") || lower.contains("_work")
        {
            if !variants.contains(&"工作装") {
                variants.push("工作装");
            }
        } else if lower.contains('_') {
            if !variants.contains(&"特殊服饰") {
                variants.push("特殊服饰");
            }
        } else {
            has_base = true;
        }
    }
    let verb = if is_source_mod && actions.iter().all(|a| a == "Load") {
        "载入初始"
    } else if actions.iter().any(|a| a == "Load") {
        "整图载入 (Load) "
    } else {
        "替换"
    };
    let mut parts = Vec::new();
    if has_base {
        parts.push("默认");
    }
    parts.extend(variants);
    if parts.is_empty() {
        format!("{verb}{noun}")
    } else {
        format!("{verb}{}{noun}", parts.join("、"))
    }
}

/// 计算模组库与本地 config.json 状态的组合指纹
fn compute_fingerprint(game_dir: &str, mods_root: &Path, suites: &[ModSuite]) -> String {
    let mut buf = format!("npc_v2|{game_dir}|{}|", txt(mods_root));
    for s in suites.iter().filter(|s| !s.is_builtin) {
        buf.push_str(&s.suite_key);
        buf.push(':');
        buf.push_str(&s.enabled_state);
        buf.push(';');
        for c in &s.components {
            let cfg_stamp = if c.has_config {
                mods_root
                    .join(&c.rel_path)
                    .join("config.json")
                    .metadata()
                    .ok()
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0)
            } else {
                0
            };
            buf.push_str(&format!(
                "{}:{}:{}:{}:{};",
                c.rel_path, c.enabled as u8, c.installed_version, c.disk_bytes, cfg_stamp
            ));
        }
    }
    buf
}

fn build_npc_cache(
    game_dir: &Path,
    mods_root: &Path,
    suites: &[ModSuite],
    fingerprint: String,
) -> NpcCache {
    let started = Instant::now();
    let enabled_uids: Arc<HashSet<String>> = Arc::new(
        suites
            .iter()
            .flat_map(|s| &s.components)
            .filter(|c| c.enabled)
            .map(|c| c.unique_id.trim().to_ascii_lowercase())
            .collect(),
    );
    let pairs: Vec<(&ModSuite, &ModComponent)> = suites
        .iter()
        .flat_map(|s| s.components.iter().map(move |c| (s, c)))
        .collect();

    // 阶段 1：多线程并发提取每个组件的 CP / Portraiture / HD Portraits 规则
    let extracts: Vec<ComponentExtract> = pairs
        .par_iter()
        .map(|(s, c)| extract_component(mods_root, s, c, &enabled_uids))
        .collect();

    let load_order = compute_component_load_order(&extracts);
    let mut registry = NpcRegistry::new();
    let mut excluded_keys = HashSet::<String>::new();

    // 阶段 2A：注册 Data/Characters 与 Data/NPCDispositions 新增角色及贴图别名
    for comp in &extracts {
        for def in &comp.char_defs {
            let key = def.npc_id.to_ascii_lowercase();
            // 过滤大型集市/过场模组中以 .数字 结尾且不可社交的背景路人/家禽克隆体（如 Passersby.1..24、Chicken.1..6），并记入排除集防止阶段 2B Load 误捞回
            if def.can_receive_gifts == Some(false) && re!(r"\.\d+$").is_match(&def.npc_id) {
                excluded_keys.insert(key);
                continue;
            }
            if excluded_keys.contains(&key) {
                continue;
            }
            // 原版角色的替身（MarlonFay、MorrisJoja、SVE_Henchman 等），没写明可以社交的，并进原版角色而不单独成卡
            if !registry.aliases.contains_key(&key) && def.can_receive_gifts != Some(true) {
                if let Some(owner) = vanilla_variant_owner(&def.npc_id) {
                    registry.aliases.insert(key, owner);
                    continue;
                }
            }
            let resolved_key = registry.aliases.get(&key).cloned().unwrap_or(key);
            let cand_rank = (
                u8::from(comp.enabled),
                u8::from(!comp.is_translation_mod),
                u8::from(def.is_full_definition) * 10 + tier_weight(&comp.suite_tier),
            );

            if let Some(existing) = registry.by_id.get_mut(&resolved_key) {
                if !existing.is_vanilla {
                    let depends_on_existing = existing
                        .source_component_uid_lower
                        .as_ref()
                        .is_some_and(|src_uid| comp.dep_uids_lower.contains(src_uid));
                    if !depends_on_existing && cand_rank > existing.source_rank {
                        existing.source_suite_key = Some(comp.suite_key.clone());
                        existing.source_suite_name = Some(comp.suite_name.clone());
                        existing.source_component_uid_lower =
                            Some(comp.component_uid.to_ascii_lowercase());
                        existing.source_enabled = comp.enabled;
                        existing.source_rank = cand_rank;
                    } else if existing.source_suite_key.as_deref() == Some(&comp.suite_key) {
                        existing.source_enabled |= comp.enabled;
                    }
                    if let Some(zh) = &def.name_zh {
                        if existing.name_zh.is_none() || (comp.enabled && comp.is_translation_mod) {
                            existing.name_zh = Some(zh.clone());
                        }
                    }
                    if let Some(en) = &def.name_en {
                        if existing.name_en == existing.id && !has_cjk(en) {
                            existing.name_en = en.clone();
                        }
                    }
                    if let Some(gift) = def.can_receive_gifts {
                        if comp.enabled || !existing.source_enabled {
                            existing.can_receive_gifts = gift;
                        }
                    }
                }
            } else {
                let name_en = def
                    .name_en
                    .clone()
                    .filter(|s| !has_cjk(s))
                    .unwrap_or_else(|| def.npc_id.clone());
                let name_zh = def.name_zh.clone();
                registry
                    .aliases
                    .insert(resolved_key.clone(), resolved_key.clone());
                registry.by_id.insert(
                    resolved_key.clone(),
                    RegisteredNpc {
                        id: def.npc_id.clone(),
                        name_en,
                        name_zh,
                        is_vanilla: false,
                        vanilla_xnb: None,
                        source_suite_key: Some(comp.suite_key.clone()),
                        source_suite_name: Some(comp.suite_name.clone()),
                        source_component_uid_lower: Some(comp.component_uid.to_ascii_lowercase()),
                        source_enabled: comp.enabled,
                        source_rank: cand_rank,
                        can_receive_gifts: def.can_receive_gifts.unwrap_or(true),
                        from_char_def: false,
                        can_socialize: None,
                        placeholder_name: None,
                    },
                );
            }
            if let Some(r) = registry.by_id.get_mut(&resolved_key) {
                r.absorb_def(def);
            }

            for alias in &def.texture_aliases {
                registry
                    .aliases
                    .entry(alias.to_ascii_lowercase())
                    .or_insert_with(|| resolved_key.clone());
            }
        }
    }
    registry.rebuild_prefix_index();

    // 阶段 2B：补充仅通过 Action: "Load" 新增 Characters/<名字> 或 Portraits/<名字> 的自定义角色
    // 统计拥有对话、日程或礼物喜好的名称集合，用于排除仅 Load Characters/<道具/动物> 的非角色临时贴图
    let mut has_npc_behavior = HashSet::<String>::new();
    for comp in &extracts {
        for p in &comp.patches {
            let tl = p.target_lower.as_str();
            if tl.starts_with("characters/dialogue/") || tl.starts_with("strings/schedules/") {
                let raw_tail = if tl.starts_with("characters/dialogue/") {
                    &p.target_raw["characters/dialogue/".len()..]
                } else {
                    &p.target_raw["strings/schedules/".len()..]
                };
                let stripped = if raw_tail
                    .to_ascii_lowercase()
                    .starts_with("marriagedialogue")
                {
                    raw_tail["marriagedialogue".len()..].trim_start_matches('_')
                } else {
                    raw_tail
                };
                let clean = re!(
                    r"(?i)\.(?:zh-cn|de-de|es-es|fr-fr|hu-hu|it-it|ja-jp|ko-kr|pt-br|ru-ru|tr-tr)$"
                )
                .replace(stripped.trim(), "");
                has_npc_behavior.insert(strip_common_variant_suffix(&clean).to_ascii_lowercase());
            } else if tl.starts_with("characters/schedules/") {
                let tail = p.target_raw["characters/schedules/".len()..].trim();
                has_npc_behavior.insert(strip_common_variant_suffix(tail).to_ascii_lowercase());
            } else if tl == "data/npcgifttastes" {
                for (entry_npc, _) in &p.data_entries {
                    has_npc_behavior.insert(entry_npc.to_ascii_lowercase());
                }
            }
        }
    }

    let mut load_candidates: Vec<(&ComponentExtract, &str, bool)> = Vec::new();
    for comp in &extracts {
        for p in &comp.patches {
            if p.action != "Load" || p.skip_load_discovery {
                continue;
            }
            let (tail, is_portrait) = if p.target_lower.starts_with("portraits/") {
                (&p.target_raw["portraits/".len()..], true)
            } else if p.target_lower.starts_with("characters/")
                && !p.target_lower.starts_with("characters/dialogue/")
                && !p.target_lower.starts_with("characters/schedules/")
            {
                (&p.target_raw["characters/".len()..], false)
            } else {
                continue;
            };
            let tail = tail.trim();
            // 仅顶层无子目录且无未展开 token 的合法名称参与 Load 新角色发现
            if tail.is_empty()
                || tail.contains(['/', '\\', '{', '}', '*', '?', ':', '"', '<', '>', '|'])
                || is_non_npc_asset(tail)
            {
                continue;
            }
            load_candidates.push((comp, tail, is_portrait));
        }
    }
    // 无下划线的基础角色名与立绘资源排在前面，保证先注册 Foo，随后的 Foo_Winter 自动归为季节变体
    load_candidates.sort_by_key(|(comp, name, is_portrait)| {
        (
            !comp.enabled,
            !is_portrait,
            name.contains('_'),
            name.len(),
            name.to_ascii_lowercase(),
        )
    });
    // 分两轮：第一轮先注册基础名；名字形如「另一个候选名 + 后缀 / 前缀」的（如 WinterIndoor_LuoTianYi、TempMadDog2）
    // 推迟到第二轮，那时基础角色已注册，可以直接归为它的外观 / 立绘变体
    let candidate_bases: Vec<String> = load_candidates
        .iter()
        .map(|(_, n, _)| strip_common_variant_suffix(n).to_ascii_lowercase())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    let mut deferred = Vec::new();
    for pass in 0..2 {
        let batch = if pass == 0 {
            std::mem::take(&mut load_candidates)
        } else {
            std::mem::take(&mut deferred)
        };
        for (comp, raw_name, is_portrait) in batch {
            if excluded_keys.contains(&raw_name.to_ascii_lowercase())
                || registry.match_asset_subject(raw_name).is_some()
            {
                continue;
            }
            let base_name = strip_common_variant_suffix(raw_name);
            let key = base_name.to_ascii_lowercase();
            if excluded_keys.contains(&key)
                || is_non_npc_asset(base_name)
                || registry.match_asset_subject(base_name).is_some()
            {
                continue;
            }
            // 没在 Data/Characters 里声明、只 Load 了贴图，且名字是「已识别角色名 + 后缀 / 前缀」的
            // （AriMarket、ClaireJoja、MateoMine、WinterIndoor_LuoTianYi）是该角色的换装或场景立绘，不单独成卡
            if let Some(owner) = registry.variant_owner(base_name) {
                registry.aliases.insert(key, owner);
                continue;
            }
            if pass == 0
                && candidate_bases
                    .iter()
                    .any(|b| *b != key && is_name_variant_of(base_name, b))
            {
                deferred.push((comp, raw_name, is_portrait));
                continue;
            }
            // 剧情临时演员（TempMadDog、Tmp_Guard 等）不成卡
            if is_temp_actor(base_name) {
                excluded_keys.insert(key);
                continue;
            }
            // 过滤商店柜台画像、空白占位图、农夫立绘，以及既无立绘又无对话/日程/送礼行为的纯行走图道具或野生动物
            if re!(r"(?i)(?:shop|vendor|portrait|blank|farmer)$").is_match(base_name) {
                continue;
            }
            if !is_portrait && !has_npc_behavior.contains(&key) {
                continue;
            }
            // 若已有 Data/Characters 角色的唯一英文显示名与该贴图名一致（如 JosephineK 显示名为 Josephine），直接绑为别名
            let matching_existing: Vec<String> = registry
                .by_id
                .iter()
                .filter(|(_, r)| r.name_en.eq_ignore_ascii_case(base_name))
                .map(|(k, _)| k.clone())
                .collect();
            if matching_existing.len() == 1 {
                registry.aliases.insert(key, matching_existing[0].clone());
                continue;
            }

            registry.aliases.insert(key.clone(), key.clone());
            registry.by_id.insert(
                key,
                RegisteredNpc {
                    id: base_name.to_owned(),
                    name_en: base_name.to_owned(),
                    name_zh: None,
                    is_vanilla: false,
                    vanilla_xnb: None,
                    source_suite_key: Some(comp.suite_key.clone()),
                    source_suite_name: Some(comp.suite_name.clone()),
                    source_component_uid_lower: Some(comp.component_uid.to_ascii_lowercase()),
                    source_enabled: comp.enabled,
                    source_rank: (u8::from(comp.enabled), 1, tier_weight(&comp.suite_tier)),
                    can_receive_gifts: true,
                    from_char_def: false,
                    can_socialize: None,
                    placeholder_name: None,
                },
            );
        }
    }
    registry.rebuild_prefix_index();

    // 阶段 3：将所有改动归入 (npc_key, EditKind, suite_key)
    let mut buckets: HashMap<String, BTreeMap<EditKind, BTreeMap<String, SuiteCategoryBucket>>> =
        HashMap::new();

    for comp in &extracts {
        let ord = load_order
            .get(&comp.component_rel_path)
            .copied()
            .unwrap_or(0);
        for p in &comp.patches {
            let tl = p.target_lower.as_str();
            if tl == "data/characters" || tl == "data/npcdispositions" {
                for (entry_npc, fields) in &p.data_entries {
                    if let Some(npc_key) = registry.match_asset_subject(entry_npc) {
                        let b = buckets
                            .entry(npc_key)
                            .or_default()
                            .entry(EditKind::CharacterData)
                            .or_default()
                            .entry(comp.suite_key.clone())
                            .or_default();
                        b.record(
                            comp,
                            ord,
                            &p.action,
                            p.framework_rank,
                            p.priority_num,
                            &p.priority_label,
                            &p.target_raw,
                            tl,
                            false,
                            false,
                            p.is_conditional,
                            p.condition_note.as_deref(),
                            p.config_disabled,
                            fields,
                            false,
                            &[],
                        );
                    }
                }
            } else if tl == "data/npcgifttastes" {
                for (entry_npc, _) in &p.data_entries {
                    if let Some(npc_key) = registry.match_asset_subject(entry_npc) {
                        let b = buckets
                            .entry(npc_key)
                            .or_default()
                            .entry(EditKind::GiftTastes)
                            .or_default()
                            .entry(comp.suite_key.clone())
                            .or_default();
                        b.record(
                            comp,
                            ord,
                            &p.action,
                            p.framework_rank,
                            p.priority_num,
                            &p.priority_label,
                            &p.target_raw,
                            tl,
                            false,
                            false,
                            p.is_conditional,
                            p.condition_note.as_deref(),
                            p.config_disabled,
                            &[],
                            false,
                            &[],
                        );
                    }
                }
            } else if tl == "data/engagementdialogue" {
                for (entry_key, _) in &p.data_entries {
                    let stripped = entry_key.trim_end_matches(|c: char| c.is_ascii_digit());
                    if let Some(npc_key) = registry.match_asset_subject(stripped) {
                        let b = buckets
                            .entry(npc_key)
                            .or_default()
                            .entry(EditKind::Dialogue)
                            .or_default()
                            .entry(comp.suite_key.clone())
                            .or_default();
                        b.record(
                            comp,
                            ord,
                            &p.action,
                            p.framework_rank,
                            p.priority_num,
                            &p.priority_label,
                            &p.target_raw,
                            tl,
                            false,
                            false,
                            p.is_conditional,
                            p.condition_note.as_deref(),
                            p.config_disabled,
                            &[],
                            false,
                            &[],
                        );
                    }
                }
            } else if tl.starts_with("data/events/") {
                for actor in &p.event_actors {
                    let actor_lower = actor.to_ascii_lowercase();
                    let Some(npc_key) = registry.aliases.get(&actor_lower).cloned() else {
                        continue;
                    };
                    let b = buckets
                        .entry(npc_key)
                        .or_default()
                        .entry(EditKind::Events)
                        .or_default()
                        .entry(comp.suite_key.clone())
                        .or_default();
                    b.record(
                        comp,
                        ord,
                        &p.action,
                        p.framework_rank,
                        p.priority_num,
                        &p.priority_label,
                        &p.target_raw,
                        tl,
                        false,
                        false,
                        p.is_conditional,
                        p.condition_note.as_deref(),
                        p.config_disabled,
                        &[],
                        true,
                        &[],
                    );
                }
            } else if tl.starts_with("portraits/") || tl.starts_with("mods/hdportraits/") {
                let tail = if tl.starts_with("portraits/") {
                    &p.target_raw["portraits/".len()..]
                } else {
                    &p.target_raw["mods/hdportraits/".len()..]
                };
                if let Some(npc_key) = registry.match_asset_subject(tail) {
                    let is_base = registry
                        .aliases
                        .get(&tail.trim().to_ascii_lowercase())
                        .is_some_and(|c| c == &npc_key);
                    let b = buckets
                        .entry(npc_key)
                        .or_default()
                        .entry(EditKind::Portrait)
                        .or_default()
                        .entry(comp.suite_key.clone())
                        .or_default();
                    b.record(
                        comp,
                        ord,
                        &p.action,
                        p.framework_rank,
                        p.priority_num,
                        &p.priority_label,
                        &p.target_raw,
                        tl,
                        is_base,
                        p.partial_area,
                        p.is_conditional,
                        p.condition_note.as_deref(),
                        p.config_disabled,
                        &[],
                        false,
                        &p.preview_assets,
                    );
                }
            } else if tl.starts_with("characters/dialogue/") || tl.starts_with("strings/schedules/")
            {
                let raw_tail = if tl.starts_with("characters/dialogue/") {
                    &p.target_raw["characters/dialogue/".len()..]
                } else {
                    &p.target_raw["strings/schedules/".len()..]
                };
                let stripped = if raw_tail
                    .to_ascii_lowercase()
                    .starts_with("marriagedialogue")
                {
                    raw_tail["marriagedialogue".len()..].trim_start_matches('_')
                } else {
                    raw_tail
                };
                if let Some(npc_key) = registry.match_asset_subject(stripped) {
                    let b = buckets
                        .entry(npc_key)
                        .or_default()
                        .entry(EditKind::Dialogue)
                        .or_default()
                        .entry(comp.suite_key.clone())
                        .or_default();
                    b.record(
                        comp,
                        ord,
                        &p.action,
                        p.framework_rank,
                        p.priority_num,
                        &p.priority_label,
                        &p.target_raw,
                        tl,
                        false,
                        false,
                        p.is_conditional,
                        p.condition_note.as_deref(),
                        p.config_disabled,
                        &[],
                        false,
                        &[],
                    );
                }
            } else if tl.starts_with("characters/schedules/") {
                let tail = &p.target_raw["characters/schedules/".len()..];
                if let Some(npc_key) = registry.match_asset_subject(tail) {
                    let b = buckets
                        .entry(npc_key)
                        .or_default()
                        .entry(EditKind::Schedule)
                        .or_default()
                        .entry(comp.suite_key.clone())
                        .or_default();
                    b.record(
                        comp,
                        ord,
                        &p.action,
                        p.framework_rank,
                        p.priority_num,
                        &p.priority_label,
                        &p.target_raw,
                        tl,
                        false,
                        false,
                        p.is_conditional,
                        p.condition_note.as_deref(),
                        p.config_disabled,
                        &[],
                        false,
                        &[],
                    );
                }
            } else if tl.starts_with("characters/") {
                let tail = &p.target_raw["characters/".len()..];
                if let Some(npc_key) = registry.match_asset_subject(tail) {
                    let is_base = registry
                        .aliases
                        .get(&tail.trim().to_ascii_lowercase())
                        .is_some_and(|c| c == &npc_key);
                    let b = buckets
                        .entry(npc_key)
                        .or_default()
                        .entry(EditKind::Appearance)
                        .or_default()
                        .entry(comp.suite_key.clone())
                        .or_default();
                    b.record(
                        comp,
                        ord,
                        &p.action,
                        p.framework_rank,
                        p.priority_num,
                        &p.priority_label,
                        &p.target_raw,
                        tl,
                        is_base,
                        p.partial_area,
                        p.is_conditional,
                        p.condition_note.as_deref(),
                        p.config_disabled,
                        &[],
                        false,
                        &p.preview_assets,
                    );
                }
            }
        }
    }

    // 阶段 4：构建全部 NPC 卡片与详情分组（含冲突判定、赢家推测与原版 XNB 头像回落）
    let mut cards = Vec::with_capacity(registry.by_id.len());
    let mut details = HashMap::with_capacity(registry.by_id.len());

    let mut reg_list: Vec<(String, RegisteredNpc)> = registry.by_id.into_iter().collect();
    reg_list.sort_by_key(|a| a.1.id.to_ascii_lowercase());

    for (npc_key, reg) in reg_list {
        let mut counts = NpcEditCounts::default();
        let mut disabled_counts = NpcEditCounts::default();
        let mut enabled_suites = HashSet::<String>::new();
        let mut disabled_suites = HashSet::<String>::new();
        let mut npc_has_conflict = false;
        let mut groups = Vec::new();
        let mut mod_avatar: Option<NpcAvatarRef> = None;

        let mut npc_buckets = buckets.remove(&npc_key).unwrap_or_default();
        // 座位/站位占位槽、Fake 假人替身都不是图鉴里的角色
        if !reg.is_vanilla && (is_placeholder_npc(&reg.id) || is_fake_double(&reg.id)) {
            continue;
        }

        for kind in EditKind::ALL {
            let Some(suite_map) = npc_buckets.remove(&kind) else {
                continue;
            };
            if suite_map.is_empty() {
                continue;
            }

            // 统计同一目标资源被多个已启用套件在相同最高 Load Priority 下同时 Load 的冲突（兼容 CP 1.19+ Low/Default 覆盖分层）
            let mut load_owners: HashMap<String, Vec<(String, i32)>> = HashMap::new();
            for b in suite_map.values().filter(|b| b.enabled) {
                for (t, &prio) in &b.load_targets_prio {
                    load_owners
                        .entry(t.clone())
                        .or_default()
                        .push((b.suite_key.clone(), prio));
                }
            }
            let conflict_target_prios: HashMap<String, i32> = load_owners
                .into_iter()
                .filter_map(|(t, owners)| {
                    let max_prio = owners.iter().map(|(_, p)| *p).max()?;
                    let top_count = owners.iter().filter(|(_, p)| *p == max_prio).count();
                    (top_count > 1).then_some((t, max_prio))
                })
                .collect();

            // 针对立绘和外观推测最终生效模组
            let winner_suite_key = if matches!(kind, EditKind::Portrait | EditKind::Appearance) {
                suite_map
                    .values()
                    .filter(|b| b.enabled && b.has_active_visual_patch)
                    .max_by_key(|b| {
                        (
                            b.best_framework_rank,
                            b.best_base_full,
                            b.best_action_phase,
                            b.best_priority_num,
                            b.best_load_order,
                        )
                    })
                    .map(|b| b.suite_key.clone())
            } else {
                None
            };

            let mut items = Vec::with_capacity(suite_map.len());
            let mut group_has_conflict = false;
            let mut enabled_count = 0u64;
            let mut disabled_count = 0u64;

            for (_, b) in suite_map {
                let is_source_mod = reg.source_suite_key.as_deref() == Some(&b.suite_key);
                let mut conflict_targets: Vec<String> = b
                    .targets
                    .iter()
                    .filter(|t| {
                        let lower = t.to_ascii_lowercase();
                        conflict_target_prios
                            .get(&lower)
                            .is_some_and(|max_p| b.load_targets_prio.get(&lower) == Some(max_p))
                    })
                    .cloned()
                    .collect();
                conflict_targets.sort();
                let has_conflict = b.enabled && !conflict_targets.is_empty();
                group_has_conflict |= has_conflict;
                npc_has_conflict |= has_conflict;

                if b.enabled {
                    enabled_count += 1;
                    kind.bump(&mut counts);
                    enabled_suites.insert(b.suite_key.clone());
                } else {
                    disabled_count += 1;
                    kind.bump(&mut disabled_counts);
                    disabled_suites.insert(b.suite_key.clone());
                }

                let is_effective_winner = winner_suite_key.as_deref() == Some(b.suite_key.as_str());
                let summary = b.build_summary(kind, is_source_mod);
                let condition_note =
                    (!b.condition_notes.is_empty()).then(|| b.condition_notes.join(" · "));

                items.push(NpcModEditItem {
                    suite_key: b.suite_key,
                    display_name: b.display_name,
                    category: b.category,
                    enabled: b.enabled,
                    is_source_mod,
                    actions: b.actions,
                    targets: b.targets,
                    summary,
                    priority: b.best_priority_label,
                    is_conditional: b.any_conditional,
                    condition_note,
                    has_conflict,
                    conflict_targets,
                    is_effective_winner,
                    is_rough: b.is_rough || kind == EditKind::Events,
                    preview_assets: b.preview_assets,
                });
            }

            items.sort_by(|a, b| {
                (
                    !a.enabled,
                    !a.is_effective_winner,
                    !a.has_conflict,
                    &a.display_name,
                )
                    .cmp(&(
                        !b.enabled,
                        !b.is_effective_winner,
                        !b.has_conflict,
                        &b.display_name,
                    ))
            });

            if kind == EditKind::Portrait {
                // 优先采用推测生效立绘模组的首张立绘，若无文件则回落其他有立绘文件的已启用模组
                if let Some(chosen) = items
                    .iter()
                    .find(|i| i.enabled && i.is_effective_winner && !i.preview_assets.is_empty())
                    .or_else(|| {
                        items
                            .iter()
                            .find(|i| i.enabled && !i.preview_assets.is_empty())
                    })
                {
                    let asset = &chosen.preview_assets[0];
                    mod_avatar = Some(NpcAvatarRef {
                        source: "mod".into(),
                        suite_key: Some(chosen.suite_key.clone()),
                        suite_name: Some(chosen.display_name.clone()),
                        asset_id: Some(asset.asset_id.clone()),
                        data_url: None,
                        width: asset.width,
                        height: asset.height,
                        is_portrait_sheet: asset.is_portrait_sheet,
                        is_pixel_art: asset.is_pixel_art,
                    });
                }
            }

            groups.push(NpcEditCategoryGroup {
                kind: kind.key().into(),
                label_zh: kind.label_zh().into(),
                is_rough: kind == EditKind::Events,
                has_conflict: group_has_conflict,
                effective_suite_key: winner_suite_key,
                enabled_count,
                disabled_count,
                items,
            });
        }

        // 若某套件既有启用组件又有停用组件，仅计入已启用集合避免重复计数
        for k in &enabled_suites {
            disabled_suites.remove(k);
        }

        let avatar = mod_avatar.or_else(|| {
            let xnb_name = reg.vanilla_xnb?;
            decode_vanilla_portrait_ref(game_dir, xnb_name)
        });

        let display_name = reg.name_zh.clone().unwrap_or_else(|| reg.name_en.clone());
        let backstage_kind = backstage_kind(&reg, &counts, &disabled_counts);

        cards.push(NpcSummaryCard {
            id: reg.id.clone(),
            display_name,
            name_en: reg.name_en,
            name_zh: reg.name_zh,
            source: if reg.is_vanilla { "vanilla" } else { "mod" }.into(),
            source_suite_key: reg.source_suite_key,
            source_suite_name: reg.source_suite_name,
            source_enabled: reg.source_enabled,
            can_receive_gifts: reg.can_receive_gifts,
            avatar,
            counts,
            disabled_counts,
            has_conflict: npc_has_conflict,
            enabled_mod_count: enabled_suites.len() as u64,
            disabled_mod_count: disabled_suites.len() as u64,
            backstage_kind: backstage_kind.map(String::from),
        });
        details.insert(npc_key, groups);
    }

    // 排序：剧情 / 幕后角色排最后 → 当前有效角色排前 → 有冲突优先 → 原版村民优先 → 影响模组数降序 → 英文 ID 升序
    cards.sort_by(|a, b| {
        (
            a.backstage_kind.is_some(),
            !a.source_enabled,
            !a.has_conflict,
            a.source != "vanilla",
            std::cmp::Reverse(a.enabled_mod_count),
            a.id.to_ascii_lowercase(),
        )
            .cmp(&(
                b.backstage_kind.is_some(),
                !b.source_enabled,
                !b.has_conflict,
                b.source != "vanilla",
                std::cmp::Reverse(b.enabled_mod_count),
                b.id.to_ascii_lowercase(),
            ))
    });

    NpcCache {
        fingerprint,
        scan_ms: started.elapsed().as_millis() as u64,
        cards,
        details,
    }
}

/// 剧情 / 幕后角色分组（不删卡，只是图鉴默认不显示）：
/// - `story_actor`：非原版、没有 Data/Characters / NPCDispositions 定义，也没有日程、礼物喜好、对话，
///   只靠 Load / EditImage 了 Portraits 或 Characters 贴图（剧情演员、事件立绘、商店头像）；
/// - `hidden_npc`：有 Data/Characters 定义，但 CanSocialize 明确为 false、没有礼物喜好，
///   并且显示名是占位（"???"、空、只有标点）（遗迹之灵这类幕后角色）。
///   不看 `SocialTab: HiddenAlways`：1.6 里不可送礼的模组 NPC 普遍这样写（SVE 的 Peaches、Camilla 等），它们是真角色。
fn backstage_kind(
    reg: &RegisteredNpc,
    on: &NpcEditCounts,
    off: &NpcEditCounts,
) -> Option<&'static str> {
    if reg.is_vanilla {
        return None;
    }
    let any = |f: fn(&NpcEditCounts) -> u64| f(on) + f(off) > 0;
    let gifts = any(|c| c.gift_tastes);
    let behavior = any(|c| c.character_data) || any(|c| c.schedule) || any(|c| c.dialogue) || gifts;
    let textures = any(|c| c.portrait) || any(|c| c.appearance);
    if !reg.from_char_def && !behavior && textures {
        return Some("story_actor");
    }
    if reg.from_char_def
        && reg.can_socialize == Some(false)
        && !gifts
        && reg.placeholder_name == Some(true)
    {
        return Some("hidden_npc");
    }
    None
}

fn strip_common_variant_suffix(name: &str) -> &str {
    if let Some(m) = re!(
        r"(?i)^([A-Za-z0-9]+?)_(?:winter|beach|spring|summer|fall|hospital|jojamart|trenchcoat|indoor|outdoor|makeup|flowerdance|spiritseve|swimsuit|wedding|work|alt)$"
    )
    .captures(name)
    {
        m.get(1).map_or(name, |g| g.as_str())
    } else {
        name
    }
}

pub(crate) fn decode_vanilla_portrait_ref(game_dir: &Path, xnb_stem: &str) -> Option<NpcAvatarRef> {
    if !game_dir.is_absolute() {
        return None;
    }
    let path = checked(game_dir, &format!("Content/Portraits/{xnb_stem}.xnb")).ok()?;
    let (width, height, data_url) = xnb_to_png_data_url_with_dims(&path, MAX_IMAGE_BYTES).ok()?;
    Some(NpcAvatarRef {
        source: "vanilla".into(),
        suite_key: None,
        suite_name: None,
        asset_id: None,
        data_url: Some(data_url),
        width,
        height,
        is_portrait_sheet: width >= 128 && height >= 64,
        is_pixel_art: true,
    })
}

// ─────────────────────── Engine IPC 命令入口 ───────────────────────

impl Engine {
    /// 复用角色图鉴的模组新增非幕后角色识别结果（已建图鉴缓存时直接零开销复用；未建缓存时跳过原版 XNB 立绘解码且不提前污染 `from_cache`）。
    pub(crate) fn collect_custom_npcs_by_suite(
        &self,
        suites: &[ModSuite],
    ) -> HashMap<String, Vec<String>> {
        let mut out: HashMap<String, Vec<String>> = HashMap::new();
        if suites.is_empty() {
            return out;
        }
        let mods_root = self.mods();
        let fp = compute_fingerprint(&self.cfg.public.game_dir, mods_root, suites);
        let cards: Vec<NpcSummaryCard> = if let Some(cached) =
            self.npc_cache.as_ref().filter(|c| c.fingerprint == fp)
        {
            cached.cards.clone()
        } else if let Ok(Some(persisted)) = self.db.get::<NpcCache>("meta", "npc_gallery_cache_v1")
        {
            if persisted.fingerprint == fp {
                persisted.cards
            } else {
                build_npc_cache(Path::new(""), mods_root, suites, String::new()).cards
            }
        } else {
            build_npc_cache(Path::new(""), mods_root, suites, String::new()).cards
        };

        for card in cards {
            if card.source == "mod" && card.backstage_kind.is_none() {
                if let Some(sk) = card.source_suite_key {
                    out.entry(sk).or_default().push(card.display_name);
                }
            }
        }
        out
    }

    /// 供 `save_guard` 反查索引使用：返回全库模组新增角色的 `(内部角色 ID, 来源 suite_key)` 列表（优先复用已建图鉴缓存，零额外扫描开销）。
    pub(crate) fn collect_custom_npc_ids_by_suite(
        &self,
        suites: &[ModSuite],
    ) -> Vec<(String, String)> {
        if suites.is_empty() {
            return Vec::new();
        }
        let mods_root = self.mods();
        let fp = compute_fingerprint(&self.cfg.public.game_dir, mods_root, suites);
        let cards: Vec<NpcSummaryCard> = if let Some(cached) =
            self.npc_cache.as_ref().filter(|c| c.fingerprint == fp)
        {
            cached.cards.clone()
        } else if let Ok(Some(persisted)) = self.db.get::<NpcCache>("meta", "npc_gallery_cache_v1")
        {
            if persisted.fingerprint == fp {
                persisted.cards
            } else {
                build_npc_cache(Path::new(""), mods_root, suites, String::new()).cards
            }
        } else {
            build_npc_cache(Path::new(""), mods_root, suites, String::new()).cards
        };

        cards
            .into_iter()
            .filter_map(|card| {
                if card.source == "mod" {
                    card.source_suite_key.map(|sk| (card.id, sk))
                } else {
                    None
                }
            })
            .collect()
    }

    pub(crate) fn ensure_npc_cache(&mut self) -> AppResult<(Arc<NpcCache>, bool)> {
        let suites = self.lib()?.suites.clone();
        let game_dir_str = self.cfg.public.game_dir.clone();
        let mods_root = self.mods().to_owned();
        let fp = compute_fingerprint(&game_dir_str, &mods_root, &suites);

        if let Some(cached) = &self.npc_cache {
            if cached.fingerprint == fp {
                return Ok((cached.clone(), true));
            }
        }
        // 尝试读取 SQLite 持久化指纹缓存
        if let Ok(Some(persisted)) = self.db.get::<NpcCache>("meta", "npc_gallery_cache_v1") {
            if persisted.fingerprint == fp {
                let arc = Arc::new(persisted);
                self.npc_cache = Some(arc.clone());
                return Ok((arc, true));
            }
        }

        let built = build_npc_cache(Path::new(&game_dir_str), &mods_root, &suites, fp);
        let _ = self.db.put("meta", "npc_gallery_cache_v1", &built);
        let arc = Arc::new(built);
        self.npc_cache = Some(arc.clone());
        Ok((arc, false))
    }

    pub fn list_npcs(&mut self) -> AppResult<NpcListResponse> {
        let t0 = Instant::now();
        let (cache, from_cache) = self.ensure_npc_cache()?;
        let vanilla_count = cache.cards.iter().filter(|c| c.source == "vanilla").count() as u64;
        // 剧情 / 幕后角色不算进总人数、模组新增和冲突计数，单独给出数量
        let shown = || cache.cards.iter().filter(|c| c.backstage_kind.is_none());
        let backstage_count = cache.cards.len() as u64 - shown().count() as u64;
        let custom_active_count = shown()
            .filter(|c| c.source == "mod" && c.source_enabled)
            .count() as u64;
        let custom_disabled_count = shown()
            .filter(|c| c.source == "mod" && !c.source_enabled)
            .count() as u64;
        let conflict_npc_count = shown()
            .filter(|c| c.source_enabled && c.has_conflict)
            .count() as u64;
        Ok(NpcListResponse {
            items: cache.cards.clone(),
            total_active_npcs: vanilla_count + custom_active_count,
            vanilla_count,
            custom_active_count,
            custom_disabled_count,
            conflict_npc_count,
            backstage_count,
            scan_ms: if from_cache {
                t0.elapsed().as_millis() as u64
            } else {
                cache.scan_ms
            },
            from_cache,
        })
    }

    pub fn get_npc_detail(&mut self, p: NpcDetailRequest) -> AppResult<NpcDetailResponse> {
        let q = p.npc_id.trim();
        if q.is_empty() {
            return Err(invalid());
        }
        let (cache, _) = self.ensure_npc_cache()?;
        let q_lower = q.to_ascii_lowercase();
        let canonical_lower = match_vanilla_npc(q)
            .map(str::to_ascii_lowercase)
            .unwrap_or(q_lower);

        let card = cache
            .cards
            .iter()
            .find(|c| c.id.eq_ignore_ascii_case(&canonical_lower))
            .cloned()
            .ok_or_else(|| AppError::not_found(q))?;

        let key_lower = card.id.to_ascii_lowercase();
        let groups = cache.details.get(&key_lower).cloned().unwrap_or_default();

        // 原版角色在详情页额外提供原版默认立绘 Data URL，方便与美化模组对照
        let (
            vanilla_portrait_data_url,
            vanilla_portrait_width,
            vanilla_portrait_height,
            vanilla_is_portrait_sheet,
        ) = if let Some(v) = VANILLA_NPCS
            .iter()
            .find(|v| v.id.eq_ignore_ascii_case(&card.id))
        {
            if let Some(av) = card.avatar.as_ref().filter(|a| a.source == "vanilla") {
                (
                    av.data_url.clone(),
                    av.width,
                    av.height,
                    av.is_portrait_sheet,
                )
            } else if let Some(av) =
                decode_vanilla_portrait_ref(Path::new(&self.cfg.public.game_dir), v.xnb_portrait)
            {
                (av.data_url, av.width, av.height, av.is_portrait_sheet)
            } else {
                (None, 0, 0, false)
            }
        } else {
            (None, 0, 0, false)
        };

        Ok(NpcDetailResponse {
            npc: card,
            vanilla_portrait_data_url,
            vanilla_portrait_width,
            vanilla_portrait_height,
            vanilla_is_portrait_sheet,
            groups,
        })
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;
    use crate::tests::sandbox;

    fn write_file(p: impl AsRef<Path>, data: impl AsRef<[u8]>) -> AppResult<()> {
        let p = p.as_ref();
        fs::create_dir_all(p.parent().ok_or_else(invalid)?)?;
        fs::write(p, data)?;
        Ok(())
    }

    fn sample_png(w: u32, h: u32) -> AppResult<Vec<u8>> {
        let rgba = vec![180u8; (w as usize) * (h as usize) * 4];
        encode_rgba_png(w, h, &rgba)
    }

    fn push_7bit(buf: &mut Vec<u8>, mut v: usize) {
        while v >= 0x80 {
            buf.push(((v as u8) & 0x7F) | 0x80);
            v >>= 7;
        }
        buf.push(v as u8);
    }

    /// 构造用于单测的合法 XNB v5 Texture2D 文件（支持未压缩 0x01 与 LZ4 0x41）
    fn sample_xnb_texture2d(w: u32, h: u32, use_lz4: bool) -> Vec<u8> {
        let mut payload = Vec::new();
        push_7bit(&mut payload, 1); // 1 个 TypeReader
        let reader = b"Microsoft.Xna.Framework.Content.Texture2DReader";
        push_7bit(&mut payload, reader.len());
        payload.extend_from_slice(reader);
        payload.extend_from_slice(&0u32.to_le_bytes()); // reader version
        push_7bit(&mut payload, 0); // shared resources
        push_7bit(&mut payload, 1); // primary asset reader #1
        payload.extend_from_slice(&0u32.to_le_bytes()); // SurfaceFormat.Color
        payload.extend_from_slice(&w.to_le_bytes());
        payload.extend_from_slice(&h.to_le_bytes());
        payload.extend_from_slice(&1u32.to_le_bytes()); // mip_count = 1
        let pixels = vec![120u8; (w as usize) * (h as usize) * 4];
        payload.extend_from_slice(&(pixels.len() as u32).to_le_bytes());
        payload.extend_from_slice(&pixels);

        let mut out = Vec::new();
        out.extend_from_slice(b"XNBw\x05");
        if use_lz4 {
            out.push(0x41);
            // 构造纯字面量单块 LZ4 流（无回溯匹配，末尾直接结束）
            let mut lz4 = Vec::new();
            let len = payload.len();
            if len < 15 {
                lz4.push((len as u8) << 4);
            } else {
                lz4.push(0xF0);
                let mut rem = len - 15;
                while rem >= 255 {
                    lz4.push(255);
                    rem -= 255;
                }
                lz4.push(rem as u8);
            }
            lz4.extend_from_slice(&payload);
            let total_size = (14 + lz4.len()) as u32;
            out.extend_from_slice(&total_size.to_le_bytes());
            out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            out.extend_from_slice(&lz4);
        } else {
            out.push(0x01);
            let total_size = (10 + payload.len()) as u32;
            out.extend_from_slice(&total_size.to_le_bytes());
            out.extend_from_slice(&payload);
        }
        out
    }

    #[test]
    fn unified_vanilla_npcs_giftable_flags_and_xnb_fallback() -> AppResult<()> {
        let (tmp, mut e) = sandbox()?;
        // 为原版 Dwarf 与 Leo (ParrotBoy.xnb) 写入未压缩与 LZ4 XNB 立绘
        write_file(
            tmp.path().join("Content/Portraits/Dwarf.xnb"),
            sample_xnb_texture2d(128, 64, false),
        )?;
        write_file(
            tmp.path().join("Content/Portraits/ParrotBoy.xnb"),
            sample_xnb_texture2d(128, 192, true),
        )?;

        let res = e.list_npcs()?;
        assert_eq!(res.vanilla_count, 46);
        assert!(!res.from_cache);

        // 二次调用命中指纹缓存
        let cached = e.list_npcs()?;
        assert!(cached.from_cache);

        for giftable_id in [
            "Abigail", "Krobus", "Dwarf", "Wizard", "Sandy", "Leo", "Kent",
        ] {
            let c = res
                .items
                .iter()
                .find(|i| i.id == giftable_id)
                .expect(giftable_id);
            assert!(c.can_receive_gifts, "{giftable_id}");
            assert_eq!(c.source, "vanilla");
        }
        for non_gift_id in [
            "Marlon",
            "Gunther",
            "Morris",
            "Qi",
            "ProfessorSnail",
            "Fizz",
            "Birdie",
        ] {
            let c = res
                .items
                .iter()
                .find(|i| i.id == non_gift_id)
                .expect(non_gift_id);
            assert!(!c.can_receive_gifts, "{non_gift_id}");
        }

        // 验证原版 XNB 头像回落与别名查询
        let leo = e.get_npc_detail(NpcDetailRequest {
            npc_id: "ParrotBoy".into(),
        })?;
        assert_eq!(leo.npc.id, "Leo");
        assert_eq!(leo.npc.name_zh.as_deref(), Some("雷欧"));
        let av = leo.npc.avatar.expect("Leo 原版 XNB 头像");
        assert_eq!(av.source, "vanilla");
        assert_eq!((av.width, av.height), (128, 192));
        assert!(av.is_portrait_sheet);
        assert!(av
            .data_url
            .as_deref()
            .is_some_and(|u| u.starts_with("data:image/png;base64,")));
        Ok(())
    }

    #[test]
    fn custom_npc_discovery_i18n_fallback_and_load_variants() -> AppResult<()> {
        let (_tmp, mut e) = sandbox()?;
        let sve = e.mods().join("大型拓展/FakeSVE");
        write_file(
            sve.join("manifest.json"),
            json!({
                "Name": "Fake SVE",
                "UniqueID": "Test.FakeSVE",
                "Version": "1.0.0",
                "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
            })
            .to_string(),
        )?;
        // 测试标准 i18n/zh.json 优先，缺失键回落 i18n/default.json
        write_file(
            sve.join("i18n/default.json"),
            json!({
                "Name.Sophia": "Sophia",
                "Name.Lance": "Lance",
                "Name.OldHero": "Old Hero"
            })
            .to_string(),
        )?;
        write_file(
            sve.join("i18n/zh.json"),
            json!({
                "Name.Sophia": "索菲亚"
            })
            .to_string(),
        )?;
        write_file(sve.join("assets/Sophia.png"), sample_png(128, 192)?)?;
        write_file(sve.join("assets/Bard.png"), sample_png(128, 192)?)?;
        write_file(
            sve.join("content.json"),
            json!({
                "Format": "2.0.0",
                "Changes": [
                    {
                        "Action": "EditData",
                        "Target": "Data/Characters",
                        "Entries": {
                            "Sophia": {
                                "DisplayName": "{{i18n:Name.Sophia}}",
                                "BirthSeason": "Winter",
                                "CanBeRomanced": true
                            },
                            "Lance": {
                                "DisplayName": "{{i18n:Name.Lance}}",
                                "BirthSeason": "Spring",
                                "TextureName": "LanceSub/LanceTex"
                            },
                            "Peaches": {
                                "DisplayName": "桃子精灵",
                                "HomeRegion": "Other",
                                "CanSocialize": false
                            }
                        }
                    },
                    {
                        "Action": "EditData",
                        "Target": "Data/NPCDispositions",
                        "Entries": {
                            "OldHero": "adult/polite/outgoing/neutral/male/not-datable/null/Town/spring 5//Town 10 10/{{i18n:Name.OldHero}}"
                        }
                    },
                    {
                        "Action": "Load",
                        "Target": "Portraits/Sophia",
                        "FromFile": "assets/Sophia.png"
                    },
                    {
                        "Action": "EditImage",
                        "Target": "Portraits/LanceSub/LanceTex_Winter",
                        "FromFile": "assets/Sophia.png"
                    },
                    {
                        "Action": "Load",
                        "Target": "Portraits/MysteryBard, Characters/MysteryBard_Winter, Characters/Farmer/farmer_base, Portraits/Bear",
                        "FromFile": "assets/Bard.png"
                    }
                ]
            })
            .to_string(),
        )?;

        // 另测 SMAPI 4.0 拆分式 i18n/Zh/*.json 子目录
        let es = e.mods().join("大型拓展/FakeEastScarp");
        write_file(
            es.join("manifest.json"),
            json!({
                "Name": "Fake East Scarp",
                "UniqueID": "Test.FakeES",
                "Version": "1.0.0",
                "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
            })
            .to_string(),
        )?;
        write_file(
            es.join("i18n/Default/names.json"),
            json!({"Name.Aideen": "Aideen"}).to_string(),
        )?;
        write_file(
            es.join("i18n/Zh/names.json"),
            json!({"Name.Aideen": "艾蒂安"}).to_string(),
        )?;
        write_file(
            es.join("content.json"),
            json!({
                "Changes": [{
                    "Action": "EditData",
                    "Target": "Data/Characters",
                    "Entries": {
                        "Aideen": { "DisplayName": "{{i18n:Name.Aideen}}", "BirthSeason": "Summer" }
                    }
                }]
            })
            .to_string(),
        )?;

        let res = e.list_npcs()?;
        // V1.3.1：MysteryBard 只 Load 了立绘 / 行走图，没有角色数据、日程、对话、礼物喜好 → 归入剧情 / 幕后分组，
        // 不再计入「模组新增」（改前 6，改后 5 + 剧情 / 幕后 1）
        assert_eq!(res.custom_active_count, 5);
        assert_eq!(res.backstage_count, 1);

        let sophia = res.items.iter().find(|i| i.id == "Sophia").expect("Sophia");
        assert_eq!(sophia.display_name, "索菲亚");
        assert_eq!(sophia.name_en, "Sophia");
        assert_eq!(sophia.source_suite_name.as_deref(), Some("Fake SVE"));

        let lance = res.items.iter().find(|i| i.id == "Lance").expect("Lance");
        assert_eq!(lance.display_name, "Lance");
        assert_eq!(lance.name_zh, None);
        // TextureName 子路径别名应归入 Lance 的立绘改动，而非新建 LanceTex 角色
        assert_eq!(lance.counts.portrait, 1);
        assert!(!res.items.iter().any(|i| i.id.contains("LanceTex")));

        let peaches = res
            .items
            .iter()
            .find(|i| i.id == "Peaches")
            .expect("Peaches");
        assert!(!peaches.can_receive_gifts);
        assert_eq!(peaches.display_name, "桃子精灵");
        // 不可社交，但显示名正常 → 仍是普通卡片
        assert_eq!(peaches.backstage_kind, None);

        let old_hero = res
            .items
            .iter()
            .find(|i| i.id == "OldHero")
            .expect("OldHero");
        assert_eq!(old_hero.display_name, "Old Hero");

        let bard = res
            .items
            .iter()
            .find(|i| i.id == "MysteryBard")
            .expect("MysteryBard");
        assert_eq!(bard.counts.portrait, 1);
        assert_eq!(bard.counts.appearance, 1);
        assert_eq!(bard.backstage_kind.as_deref(), Some("story_actor"));
        // Farmer 与 Bear 不得被误判为新 NPC
        assert!(!res
            .items
            .iter()
            .any(|i| i.id.eq_ignore_ascii_case("Bear") || i.id.contains("farmer")));

        let aideen = res.items.iter().find(|i| i.id == "Aideen").expect("Aideen");
        assert_eq!(aideen.display_name, "艾蒂安");
        assert_eq!(aideen.name_en, "Aideen");
        Ok(())
    }

    #[test]
    fn recursive_include_cycle_guard_tokens_and_categories() -> AppResult<()> {
        let (_tmp, mut e) = sandbox()?;
        let pack = e.mods().join("美化/DeepPack");
        write_file(
            pack.join("manifest.json"),
            json!({
                "Name": "Deep Pack",
                "UniqueID": "Test.DeepPack",
                "Version": "1.0.0",
                "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
            })
            .to_string(),
        )?;
        write_file(
            pack.join("config.json"),
            json!({ "StyleDir": "Anime", "EnableHaley": "true" }).to_string(),
        )?;
        // 测试无扩展名 .xnb FromFile + PNG FromFile
        write_file(
            pack.join("assets/Anime/Abigail_Spring.png"),
            sample_png(128, 320)?,
        )?;
        write_file(
            pack.join("assets/Anime/Haley.xnb"),
            sample_xnb_texture2d(128, 192, false),
        )?;
        write_file(
            pack.join("content.json"),
            json!({
                "Format": "2.0.0",
                "ConfigSchema": {
                    "StyleDir": { "AllowValues": "Classic, Anime", "Default": "Classic" },
                    "EnableHaley": { "AllowValues": "true, false", "Default": "true" }
                },
                "DynamicTokens": [
                    { "Name": "SubPath", "Value": "{{StyleDir}}" }
                ],
                "Changes": [
                    {
                        "Action": "Include",
                        "FromFile": "data/layer1.json"
                    }
                ]
            })
            .to_string(),
        )?;
        // layer1 -> sub/layer2 -> ../layer1（故意制造环路验证防环）
        write_file(
            pack.join("data/layer1.json"),
            json!({
                "Changes": [
                    {
                        "Action": "Include",
                        "FromFile": "sub/layer2.json"
                    },
                    {
                        "Action": "EditImage",
                        "Target": "Portraits/Haley",
                        "FromFile": "../assets/{{SubPath}}/Haley",
                        "When": { "EnableHaley": "true" }
                    }
                ]
            })
            .to_string(),
        )?;
        write_file(
            pack.join("data/sub/layer2.json"),
            json!({
                "Changes": [
                    {
                        "Action": "Include",
                        "FromFile": "../layer1.json"
                    },
                    {
                        "Action": "EditImage",
                        "Target": "Portraits/Abigail, Portraits/Shane",
                        "FromFile": "../../assets/{{SubPath}}/{{TargetWithoutPath}}_{{Season}}.png"
                    },
                    {
                        "Action": "EditData",
                        "Target": "Data/Characters",
                        "TargetField": ["Abigail", "CanBeRomanced"],
                        "Entries": { "CanBeRomanced": "true" }
                    },
                    {
                        "Action": "EditData",
                        "Target": "Data/NPCGiftTastes",
                        "TextOperations": [
                            { "Operation": "Append", "Target": ["Fields", "Abigail", 1], "Value": "128" }
                        ]
                    },
                    {
                        "Action": "EditData",
                        "Target": "Characters/Dialogue/MarriageDialogueAbigail, Characters/schedules/Abigail",
                        "Entries": { "Rainy_Day_1": "Hi!" }
                    },
                    {
                        "Action": "EditData",
                        "Target": "Data/Events/SeedShop",
                        "Entries": {
                            "99001/f Abigail 1000": "music/0 0/farmer 5 5 0 Pierre 6 5 2/speak Abigail \"In June we picked apples.\"/end"
                        }
                    }
                ]
            })
            .to_string(),
        )?;

        let detail = e.get_npc_detail(NpcDetailRequest {
            npc_id: "Abigail".into(),
        })?;
        assert_eq!(detail.npc.counts.portrait, 1);
        assert_eq!(detail.npc.counts.dialogue, 1);
        assert_eq!(detail.npc.counts.schedule, 1);
        assert_eq!(detail.npc.counts.character_data, 1);
        assert_eq!(detail.npc.counts.gift_tastes, 1);
        assert_eq!(detail.npc.counts.events, 1);

        let portrait_group = detail
            .groups
            .iter()
            .find(|g| g.kind == "portrait")
            .expect("Abigail 立绘组");
        let item = &portrait_group.items[0];
        assert!(item.is_conditional, "含 {{Season}} 应标按条件生效");
        assert_eq!(item.preview_assets.len(), 1);
        assert!(item.preview_assets[0]
            .rel_path
            .ends_with("assets/Anime/Abigail_Spring.png"));

        let events_group = detail
            .groups
            .iter()
            .find(|g| g.kind == "events")
            .expect("Abigail 事件组");
        assert!(events_group.is_rough);

        // Pierre 在演员头坐标中被提及，应命中事件；而对话文本中的英文单词 June 不应误触发无关角色
        let pierre = e.get_npc_detail(NpcDetailRequest {
            npc_id: "Pierre".into(),
        })?;
        assert_eq!(pierre.npc.counts.events, 1);

        // 验证 Haley 无扩展名 FromFile 自动命中 Haley.xnb 且可通过 read_preview_images 解码为 PNG Data URL
        let haley = e.get_npc_detail(NpcDetailRequest {
            npc_id: "Haley".into(),
        })?;
        let haley_portrait = &haley
            .groups
            .iter()
            .find(|g| g.kind == "portrait")
            .expect("Haley 立绘")
            .items[0];
        assert!(haley_portrait.is_conditional);
        let xnb_asset = &haley_portrait.preview_assets[0];
        assert_eq!((xnb_asset.width, xnb_asset.height), (128, 192));
        let imgs = e.read_preview_images(ReadPreviewImagesRequest {
            suite_key: haley_portrait.suite_key.clone(),
            asset_ids: vec![xnb_asset.asset_id.clone()],
        })?;
        assert!(imgs[&xnb_asset.asset_id].starts_with("data:image/png;base64,"));
        Ok(())
    }

    #[test]
    fn load_conflicts_editimage_priority_winner_portraiture_and_disabled() -> AppResult<()> {
        let (_tmp, mut e) = sandbox()?;

        // 1. 两个启用模组同时 Load Portraits/Abigail -> 标记冲突
        for (folder, uid) in [("美化/LoadA", "Test.LoadA"), ("美化/LoadB", "Test.LoadB")] {
            let d = e.mods().join(folder);
            write_file(
                d.join("manifest.json"),
                json!({
                    "Name": uid, "UniqueID": uid, "Version": "1.0",
                    "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
                })
                .to_string(),
            )?;
            write_file(d.join("a.png"), sample_png(128, 192)?)?;
            write_file(
                d.join("content.json"),
                json!({
                    "Changes": [{ "Action": "Load", "Target": "Portraits/Abigail", "FromFile": "a.png" }]
                })
                .to_string(),
            )?;
        }

        // 2. 已停用模组也 Load Portraits/Abigail，但不应算进启用冲突，且应返回 enabled=false
        let dis = e.mods().join("美化/.DisabledPack");
        write_file(
            dis.join("manifest.json"),
            json!({
                "Name": "Disabled Portrait", "UniqueID": "Test.Disabled", "Version": "1.0",
                "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
            })
            .to_string(),
        )?;
        write_file(
            dis.join("content.json"),
            json!({
                "Changes": [{
                    "Action": "EditImage", "Priority": "Exclusive",
                    "Target": "Portraits/Abigail, Portraits/Haley", "FromFile": "a.png"
                }]
            })
            .to_string(),
        )?;

        // 3. Haley 测试 EditImage Priority 与依赖加载顺序：Low < Default(Base) < Default(Addon depends on Base) < High
        for (folder, uid, prio, dep) in [
            ("美化/Z_Low", "Test.Low", "Low", None),
            ("美化/M_Base", "Test.Base", "Default", None),
            ("美化/A_Addon", "Test.Addon", "Default", Some("Test.Base")),
        ] {
            let d = e.mods().join(folder);
            let mut m = json!({
                "Name": uid, "UniqueID": uid, "Version": "1.0",
                "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
            });
            if let Some(dep_id) = dep {
                m["Dependencies"] = json!([{ "UniqueID": dep_id }]);
            }
            write_file(d.join("manifest.json"), m.to_string())?;
            write_file(d.join("h.png"), sample_png(128, 192)?)?;
            write_file(
                d.join("content.json"),
                json!({
                    "Changes": [{
                        "Action": "EditImage", "Priority": prio,
                        "Target": "Portraits/Haley", "FromFile": "h.png"
                    }]
                })
                .to_string(),
            )?;
        }

        // 4. Portraiture 本体目录下的非内容包文件夹 + Portraiture 内容包
        let port = e.mods().join("Portraiture");
        write_file(
            port.join("manifest.json"),
            json!({
                "Name": "Portraiture", "UniqueID": "Platonymous.Portraiture",
                "Version": "1.12.0", "EntryDll": "Portraiture.dll"
            })
            .to_string(),
        )?;
        write_file(
            port.join("Portraits/HDAnime/Sebastian.png"),
            sample_png(512, 768)?,
        )?;

        let ppack = e.mods().join("美化/PortraiturePack");
        write_file(
            ppack.join("manifest.json"),
            json!({
                "Name": "Leah Portraiture Pack", "UniqueID": "Test.LeahPortPack", "Version": "1.0",
                "ContentPackFor": { "UniqueID": "Platonymous.Portraiture" }
            })
            .to_string(),
        )?;
        write_file(ppack.join("Portraits/Leah.png"), sample_png(256, 384)?)?;

        // 校验 Abigail：存在 Load 冲突，且包含 1 个已停用模组
        let abigail = e.get_npc_detail(NpcDetailRequest {
            npc_id: "Abigail".into(),
        })?;
        assert!(abigail.npc.has_conflict);
        assert_eq!(abigail.npc.counts.portrait, 2);
        assert_eq!(abigail.npc.disabled_counts.portrait, 1);
        let ab_items = &abigail.groups[0].items;
        assert_eq!(ab_items.iter().filter(|i| i.has_conflict).count(), 2);
        let dis_item = ab_items
            .iter()
            .find(|i| i.display_name == "Disabled Portrait")
            .expect("停用模组");
        assert!(!dis_item.enabled);
        assert!(!dis_item.has_conflict);
        assert!(!dis_item.is_effective_winner);

        // 校验 Haley：尽管 A_Addon 文件夹字母序在 M_Base 前，但因依赖 Test.Base 后加载，应在同 Priority 下胜出
        let haley = e.get_npc_detail(NpcDetailRequest {
            npc_id: "Haley".into(),
        })?;
        assert!(!haley.npc.has_conflict);
        assert_eq!(
            haley.groups[0].effective_suite_key.as_deref(),
            Some("uid:Test.Addon")
        );

        // 校验 Portraiture 识别（直放文件夹与内容包）
        let seb = e.get_npc_detail(NpcDetailRequest {
            npc_id: "Sebastian".into(),
        })?;
        assert_eq!(seb.npc.counts.portrait, 1);
        assert_eq!(
            seb.npc.avatar.as_ref().and_then(|a| a.suite_key.as_deref()),
            Some("uid:Platonymous.Portraiture")
        );

        let leah = e.get_npc_detail(NpcDetailRequest {
            npc_id: "Leah".into(),
        })?;
        assert_eq!(leah.npc.counts.portrait, 1);
        assert_eq!(
            leah.groups[0].effective_suite_key.as_deref(),
            Some("uid:Test.LeahPortPack")
        );

        // 停用其中一个冲突 Load 模组后，缓存自动失效，Abigail 的 Load 冲突随之解除
        e.toggle_mods(ToggleModsRequest {
            target_type: "suite".into(),
            targets: vec!["uid:Test.LoadB".into()],
            enable: false,
            cascade_dependents: false,
            dry_run: false,
        })?;
        let abigail_after = e.get_npc_detail(NpcDetailRequest {
            npc_id: "Abigail".into(),
        })?;
        assert!(!abigail_after.npc.has_conflict);
        assert_eq!(abigail_after.npc.counts.portrait, 1);
        assert_eq!(abigail_after.npc.disabled_counts.portrait, 2);
        Ok(())
    }

    #[test]
    fn smapi_unquoted_numeric_keys_and_placebo_load_filtering() -> AppResult<()> {
        let (_tmp, mut e) = sandbox()?;
        let dir = e.mods().join("大型拓展/RelaxedMod");
        write_file(
            dir.join("manifest.json"),
            json!({
                "Name": "Relaxed Mod",
                "UniqueID": "Test.RelaxedMod",
                "Version": "1.0.0",
                "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
            })
            .to_string(),
        )?;
        write_file(dir.join("i18n/zh.json"), r#"{ 'Name.Susan': '苏珊', }"#)?;
        // 模拟 SVE Susan.json 中的无引号数字键 `0: "..."`、注释、尾逗号，以及 RSV / RedPanda 中的背景克隆体与事件临时贴图
        write_file(
            dir.join("content.json"),
            r#"{
                Format: '2.0.0',
                Changes: [
                    {
                        Action: "EditData",
                        Target: "Data/Characters",
                        Entries: {
                            "Susan": {
                                DisplayName: "{{i18n:Name.Susan}}",
                                BirthSeason: "Fall",
                                CanSocialize: "PLAYER_HAS_SEEN_EVENT Any 1000077",
                            },
                            "Market_Passersby.1": {
                                DisplayName: "路人",
                                CanSocialize: "FALSE",
                            },
                        },
                    },
                    {
                        Action: "Load",
                        Target: "Portraits/Market_Passersby.1",
                        FromFile: "assets/passer.png",
                    },
                    {
                        LogName: "Special Characters - portrait placebos to prevent warnings",
                        Action: "Load",
                        Target: "Portraits/CableCarProp, Characters/CableCarProp",
                        FromFile: "Assets/EventFiles/{{TargetWithoutPath}}.png",
                    },
                    {
                        Action: "EditData",
                        Target: "Data/CraftingRecipes",
                        Fields: {
                            "Keg": {
                                0: "388 20 335 1 725 1"
                            },
                        },
                    },
                ],
            }"#,
        )?;

        let res = e.list_npcs()?;
        assert_eq!(res.custom_active_count, 1);
        let susan = res.items.iter().find(|i| i.id == "Susan").expect("Susan");
        assert_eq!(susan.display_name, "苏珊");
        assert!(!res
            .items
            .iter()
            .any(|i| i.id.contains("Passersby") || i.id.contains("CableCar")));
        Ok(())
    }

    fn card_kind<'a>(res: &'a NpcListResponse, id: &str) -> Option<&'a str> {
        res.items
            .iter()
            .find(|c| c.id == id)
            .and_then(|c| c.backstage_kind.as_deref())
    }

    #[test]
    fn name_variant_and_temp_actor_rules() {
        // 后缀式（驼峰 / 数字 / 分隔符边界）
        assert!(is_name_variant_of("ClaireJoja", "claire"));
        assert!(is_name_variant_of("AriMarket", "ari"));
        assert!(is_name_variant_of("Abigail2", "abigail"));
        assert!(is_name_variant_of("Leah_Wedding", "leah"));
        // 前缀式
        assert!(is_name_variant_of("WinterIndoor_LuoTianYi", "luotianyi"));
        assert!(is_name_variant_of("TempMadDog", "maddog"));
        // 不是变体：小写续写、名字太短、完全相同
        assert!(!is_name_variant_of("Samantha", "sam"));
        assert!(!is_name_variant_of("Alexander", "alex"));
        assert!(!is_name_variant_of("QiBoss", "qi"));
        assert!(!is_name_variant_of("Claire", "claire"));
        assert!(!is_name_variant_of("Mateo", "teo"));
        assert!(is_temp_actor("TempMadDog"));
        assert!(is_temp_actor("Tmp_Guard"));
        assert!(is_temp_actor("temp2"));
        assert!(!is_temp_actor("Tempest"));
        assert!(!is_temp_actor("Temp"));
    }

    /// 夹具：仿照真实报告里的误报（阳莓村 / SVE / 剑与魔法 / 洛天依 / 熊之家），
    /// 只 Load 贴图、没在 Data/Characters 里声明、名字是「已识别角色名 + 后缀 / 前缀」的换装或场景立绘，
    /// 以及 Temp* 临时剧情演员，都不应单独成卡。
    #[test]
    fn load_only_outfit_and_scene_variants_fold_into_known_npcs() -> AppResult<()> {
        let (_tmp, mut e) = sandbox()?;
        let cp_mod = |dir: &str, name: &str, uid: &str, changes: Value| -> AppResult<()> {
            let root = e.mods().join(dir);
            write_file(
                root.join("manifest.json"),
                json!({
                    "Name": name,
                    "UniqueID": uid,
                    "Version": "1.0.0",
                    "ContentPackFor": { "UniqueID": "Pathoschild.ContentPatcher" }
                })
                .to_string(),
            )?;
            write_file(root.join("assets/p.png"), sample_png(128, 192)?)?;
            write_file(root.join("assets/d.json"), "{}")?;
            write_file(
                root.join("content.json"),
                json!({ "Format": "2.0.0", "Changes": changes }).to_string(),
            )
        };
        let load = |targets: &str| json!({ "Action": "Load", "Target": targets, "FromFile": "assets/p.png" });
        let talk = |npc: &str| json!({ "Action": "Load", "Target": format!("Characters/Dialogue/{npc}"), "FromFile": "assets/d.json" });

        // 阳莓村：内部 ID 带 SBV 后缀、显示名为 Ari / Ezra / Silas；市场、换衣、铁匠铺场景立绘只 Load 贴图
        cp_mod(
            "大型拓展/FakeSunberry",
            "Fake Sunberry Village",
            "Test.FakeSBV",
            json!([
                { "Action": "EditData", "Target": "Data/Characters", "Entries": {
                    "AriSBV": { "DisplayName": "Ari" },
                    "EzraSBV": { "DisplayName": "Ezra" },
                    "SilasSBV": { "DisplayName": "Silas" }
                } },
                load("Portraits/AriSBV, Portraits/EzraSBV, Portraits/SilasSBV"),
                load("Portraits/AriMarket, Portraits/EzraClothes, Portraits/SilasBlacksmith"),
                load("Characters/EzraClothes"),
                talk("EzraClothes"),
                // 真正的新角色：只 Load 立绘 + 对话，名字不是任何已识别角色的变体
                load("Portraits/Sunny, Characters/Sunny"),
                talk("Sunny"),
            ]),
        )?;
        // SVE：克莱尔的 Joja / 剧院立绘、苹果儿的难过表情
        cp_mod(
            "大型拓展/FakeSVE",
            "Fake SVE",
            "Test.FakeSVE",
            json!([
                { "Action": "EditData", "Target": "Data/Characters", "Entries": {
                    "Claire": { "DisplayName": "Claire" },
                    "Apples": { "DisplayName": "Apples" }
                } },
                load("Portraits/Claire, Portraits/ClaireJoja, Portraits/ClaireTheater, Portraits/ApplesSad"),
            ]),
        )?;
        // 剑与魔法：矿洞场景立绘
        cp_mod(
            "大型拓展/FakeSwordSorcery",
            "Fake Sword and Sorcery",
            "Test.FakeSS",
            json!([
                { "Action": "EditData", "Target": "Data/Characters", "Entries": {
                    "Mateo": { "DisplayName": "Mateo" },
                    "Cirrus": { "DisplayName": "Cirrus" }
                } },
                load("Portraits/MateoMine, Portraits/CirrusMine"),
            ]),
        )?;
        // 洛天依：本身就是只靠 Load 新增的角色，冬季室内立绘用「前缀_角色名」命名
        cp_mod(
            "NPC扩充/FakeLuoTianYi",
            "Fake LuoTianYi",
            "Test.FakeLTY",
            json!([
                load("Portraits/LuoTianYi, Characters/LuoTianYi"),
                talk("LuoTianYi"),
                load("Portraits/WinterIndoor_LuoTianYi"),
            ]),
        )?;
        // 熊之家：剧情临时演员
        cp_mod(
            "NPC扩充/FakeBearFamily",
            "Fake Bear Family",
            "Test.FakeBear",
            json!([
                load("Portraits/TempMadDog, Portraits/TempMadDog2, Characters/TempMadDogAngry"),
                talk("TempMadDogAngry"),
                // 原版角色的换装 / 名字只是以原版名开头的新角色
                load("Portraits/LeahWedding, Portraits/Samantha"),
            ]),
        )?;

        let res = e.list_npcs()?;
        let mut custom: Vec<&str> = res
            .items
            .iter()
            .filter(|c| c.source == "mod")
            .map(|c| c.id.as_str())
            .collect();
        custom.sort_unstable();
        println!("custom NPC cards = {} → {:?}", custom.len(), custom);
        // 改动前这份夹具会识别出 23 个「模组新增角色」，其中 13 个是换装 / 场景立绘或临时演员（AriMarket、ClaireJoja、
        // WinterIndoor_LuoTianYi、TempMadDog…）；改动后只剩 10 个真角色（Samantha 不是 Sam 的变体，保留）
        assert_eq!(
            custom,
            [
                "AriSBV",
                "Apples",
                "Cirrus",
                "Claire",
                "EzraSBV",
                "LuoTianYi",
                "Mateo",
                "Samantha",
                "SilasSBV",
                "Sunny"
            ]
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
        );
        // V1.3.1：Samantha 只 Load 了立绘、没有对话等行为 → 仍有卡片，但归入剧情 / 幕后分组，不计入「模组新增」（改前 10，改后 9）
        assert_eq!(res.custom_active_count, 9);
        assert_eq!(res.backstage_count, 1);
        assert_eq!(card_kind(&res, "Samantha"), Some("story_actor"));
        assert_eq!(res.vanilla_count, VANILLA_NPCS.len() as u64);

        // 变体贴图归入原角色的立绘改动，而不是丢掉
        let card = |id: &str| res.items.iter().find(|c| c.id == id).expect(id);
        assert_eq!(card("Claire").counts.portrait, 1);
        let claire = e.get_npc_detail(NpcDetailRequest {
            npc_id: "Claire".into(),
        })?;
        let claire_portraits = claire
            .groups
            .iter()
            .find(|g| g.kind == "portrait")
            .expect("Claire 立绘分组");
        let claire_targets: Vec<&str> = claire_portraits
            .items
            .iter()
            .flat_map(|i| i.targets.iter().map(String::as_str))
            .collect();
        assert!(
            claire_targets.contains(&"Portraits/ClaireJoja"),
            "{claire_targets:?}"
        );
        assert!(claire_targets.contains(&"Portraits/ClaireTheater"));
        let lty = e.get_npc_detail(NpcDetailRequest {
            npc_id: "LuoTianYi".into(),
        })?;
        assert!(lty.groups.iter().flat_map(|g| &g.items).any(|i| i
            .targets
            .iter()
            .any(|t| t == "Portraits/WinterIndoor_LuoTianYi")));
        assert!(
            card("EzraSBV").counts.appearance >= 1,
            "EzraClothes 行走图应归入 Ezra 的外观"
        );
        assert!(
            card("Leah").counts.portrait >= 1,
            "LeahWedding 应归入原版莉亚的立绘"
        );
        Ok(())
    }

    #[test]
    #[ignore = "仅显式调用（需 SDV_REAL_DATA_DIR），只读核对真实 Mods NPC 识别结果与测速"]
    fn real_npc_gallery_read_only() -> AppResult<()> {
        let Some(data_dir) = crate::tests::real_env_dir("SDV_REAL_DATA_DIR") else {
            return Ok(());
        };
        // 仅读取 settings.json 中的 game_dir 字段，绝不读取或打印任何密钥
        let raw_cfg = fs::read_to_string(data_dir.join("settings.json"))?;
        let parsed_cfg: Value = serde_json::from_str(&raw_cfg)?;
        let game_str = parsed_cfg["game_dir"]
            .as_str()
            .expect("settings.json 应包含 game_dir");
        let game_dir = Path::new(game_str);
        let mods_dir = game_dir.join("Mods");
        assert!(game_dir.is_dir() && mods_dir.is_dir());

        let (_tmp, mut e) = sandbox()?;
        assert!(!e.root.starts_with(&mods_dir) && !e.root.starts_with(game_dir));
        e.cfg.public.game_dir = txt(game_dir);
        e.cfg.public.mods_dir = txt(&mods_dir);

        let top_stamp = |dir: &Path| -> AppResult<Vec<(String, u64)>> {
            let mut v = Vec::new();
            for entry in fs::read_dir(dir)? {
                let entry = entry?;
                let m = entry.path().symlink_metadata()?;
                let t = m
                    .modified()
                    .ok()
                    .and_then(|x| x.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_secs());
                v.push((txt(entry.file_name()), t));
            }
            v.sort();
            Ok(v)
        };
        let before = top_stamp(&mods_dir)?;

        // 先预热模组库扫描，随后单独统计 NPC 图鉴冷启动耗时与缓存命中耗时
        let t_total = Instant::now();
        let suites_count = e.lib()?.suites.len();
        let manifests_count: usize = e.lib()?.suites.iter().map(|s| s.components.len()).sum();
        let lib_ms = t_total.elapsed().as_millis();

        let t_npc_cold = Instant::now();
        let list = e.list_npcs()?;
        let npc_cold_ms = t_npc_cold.elapsed().as_millis();

        let t_npc_warm = Instant::now();
        let warm = e.list_npcs()?;
        let npc_warm_ms = t_npc_warm.elapsed().as_millis();
        assert!(warm.from_cache);

        let vanilla_xnb_avatars = list
            .items
            .iter()
            .filter(|c| c.avatar.as_ref().is_some_and(|a| a.source == "vanilla"))
            .count();
        let mod_avatars = list
            .items
            .iter()
            .filter(|c| c.avatar.as_ref().is_some_and(|a| a.source == "mod"))
            .count();

        println!(
            "=== REAL MODS NPC AUDIT ===\nsuites={suites_count} manifests={manifests_count} lib_scan_ms={lib_ms} npc_cold_ms={npc_cold_ms} (reported={}ms) npc_warm_ms={npc_warm_ms}",
            list.scan_ms
        );
        println!(
            "total_items={} total_active={} vanilla={} custom_active={} custom_disabled={} conflict_npcs={} mod_avatars={mod_avatars} vanilla_xnb_avatars={vanilla_xnb_avatars}",
            list.items.len(),
            list.total_active_npcs,
            list.vanilla_count,
            list.custom_active_count,
            list.custom_disabled_count,
            list.conflict_npc_count
        );

        // 抽查原版角色
        for id in [
            "Abigail",
            "Haley",
            "Sebastian",
            "Wizard",
            "Leo",
            "Gunther",
            "Qi",
            "Dwarf",
        ] {
            if let Ok(d) = e.get_npc_detail(NpcDetailRequest { npc_id: id.into() }) {
                println!(
                    "\n[VANILLA] {} ({}) enabled_mods={} disabled_mods={} conflict={} avatar={:?}",
                    d.npc.id,
                    d.npc.display_name,
                    d.npc.enabled_mod_count,
                    d.npc.disabled_mod_count,
                    d.npc.has_conflict,
                    d.npc.avatar.as_ref().map(|a| (
                        &a.source,
                        &a.suite_name,
                        &a.asset_id,
                        a.width,
                        a.height
                    ))
                );
                for g in &d.groups {
                    let mods_desc: Vec<String> = g
                        .items
                        .iter()
                        .map(|m| {
                            format!(
                                "{}{}[{}{}{}{}] assets={}",
                                if m.enabled { "" } else { "(停用)" },
                                m.display_name,
                                m.actions.join("+"),
                                if m.is_effective_winner { ",生效" } else { "" },
                                if m.has_conflict { ",冲突" } else { "" },
                                if m.is_conditional { ",条件" } else { "" },
                                m.preview_assets.len()
                            )
                        })
                        .collect();
                    println!("  - {} ({}): {}", g.label_zh, g.kind, mods_desc.join(" | "));
                }
            }
        }

        // 按来源模组统计模组新增 NPC 及抽查明细
        let mut by_source: BTreeMap<String, Vec<&NpcSummaryCard>> = BTreeMap::new();
        for c in list.items.iter().filter(|c| c.source == "mod") {
            let src = format!(
                "{}{}",
                if c.source_enabled {
                    ""
                } else {
                    "[停用来源] "
                },
                c.source_suite_name.as_deref().unwrap_or("未知")
            );
            by_source.entry(src).or_default().push(c);
        }
        println!("\n=== CUSTOM NPCS BY SOURCE MOD ===");
        for (src, npcs) in &by_source {
            let names: Vec<String> = npcs
                .iter()
                .map(|n| {
                    format!(
                        "{}({}/{}{})",
                        n.id,
                        n.name_en,
                        n.name_zh.as_deref().unwrap_or("-"),
                        if n.can_receive_gifts {
                            ""
                        } else {
                            ",不可送礼"
                        }
                    )
                })
                .collect();
            println!("* {} ({} 人): {}", src, npcs.len(), names.join(", "));
        }

        // 打印所有检测到 Load 冲突的角色
        println!("\n=== CONFLICT NPCS ===");
        for c in list.items.iter().filter(|c| c.has_conflict) {
            let d = e.get_npc_detail(NpcDetailRequest {
                npc_id: c.id.clone(),
            })?;
            for g in d.groups.iter().filter(|g| g.has_conflict) {
                let conflicting: Vec<String> = g
                    .items
                    .iter()
                    .filter(|i| i.has_conflict)
                    .map(|i| format!("{}({:?})", i.display_name, i.conflict_targets))
                    .collect();
                println!("! {} [{}]: {}", c.id, g.label_zh, conflicting.join(" vs "));
            }
        }

        // 专项实测全部 46 位原版 NPC 的 Content/Portraits/*.xnb 纯 Rust LZX 解码完整性与总耗时
        let t_xnb = Instant::now();
        let mut xnb_decoded = 0usize;
        for v in VANILLA_NPCS {
            if let Some(av) = decode_vanilla_portrait_ref(game_dir, v.xnb_portrait) {
                assert!(av.width >= 64 && av.height >= 64);
                assert!(av
                    .data_url
                    .as_deref()
                    .is_some_and(|u| u.starts_with("data:image/png;base64,")));
                xnb_decoded += 1;
            }
        }
        println!(
            "\n=== VANILLA XNB LZX DECODE VERIFICATION ===\ndecoded={xnb_decoded}/{} total_xnb_ms={}",
            VANILLA_NPCS.len(),
            t_xnb.elapsed().as_millis()
        );

        assert_eq!(
            xnb_decoded,
            VANILLA_NPCS.len(),
            "全部 46 位原版角色 XNB 立绘应 100% 解码成功"
        );
        assert_eq!(top_stamp(&mods_dir)?, before);
        // Debug 构建未优化，实测约 8 秒；Release 仍要求 3 秒内
        let budget_ms = if cfg!(debug_assertions) {
            15_000
        } else {
            3_000
        };
        assert!(
            list.scan_ms < budget_ms,
            "冷启动应在 {budget_ms} ms 内，实测 {} ms",
            list.scan_ms
        );
        Ok(())
    }
}
