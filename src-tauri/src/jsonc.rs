use super::*;

// 在文件缓冲区内覆盖注释和尾逗号，保持原始行列位置。
pub fn parse(b: Vec<u8>) -> AppResult<Value> {
    parse_inner(b, None)
}
fn decode(mut b: Vec<u8>) -> AppResult<Vec<u8>> {
    if let Some((encoding, 2)) = encoding_rs::Encoding::for_bom(&b) {
        b = encoding
            .decode_without_bom_handling_and_without_replacement(&b[2..])
            .ok_or_else(|| AppError::invalid("UTF-16 编码损坏"))?
            .into_owned()
            .into_bytes();
    }
    // 少量旧中文包仍以 Windows 简体中文代码页保存，仅在 UTF-8 无效时回退。
    if std::str::from_utf8(&b).is_err() {
        b = encoding_rs::GBK
            .decode_without_bom_handling_and_without_replacement(&b)
            .ok_or_else(|| AppError::invalid("文件不符合 UTF-8 或 GBK 编码"))?
            .into_owned()
            .into_bytes();
    }
    Ok(b)
}

fn normalize(b: &[u8]) -> AppResult<Vec<u8>> {
    let text = std::str::from_utf8(b).map_err(|_| invalid())?;
    let fixed =
        re!(r#"(?s)"(?:\\.|[^"\\])*"|//[^\n]*|/\*.*?\*/|'(?:\\.|[^'\\])*'|([A-Za-z_$][\w$]*)\s*:"#)
            .replace_all(text, |m: &regex::Captures| {
                if let Some(key) = m.get(1) {
                    format!("\"{}\":", key.as_str())
                } else if m[0].starts_with('\'') {
                    let s = &m[0][1..m[0].len() - 1];
                    let mut chars = s.chars();
                    let mut out = String::from("\"");
                    while let Some(c) = chars.next() {
                        match c {
                            '\\' => {
                                if let Some(next) = chars.next() {
                                    if next != '\'' {
                                        out.push('\\')
                                    }
                                    out.push(next)
                                }
                            }
                            '"' => out.push_str("\\\""),
                            _ => out.push(c),
                        }
                    }
                    out.push('"');
                    out
                } else {
                    m[0].to_owned()
                }
            });
    Ok(fixed.into_owned().into_bytes())
}
fn parse_inner(bytes: Vec<u8>, comments: Option<&mut Vec<u8>>) -> AppResult<Value> {
    let b = decode(bytes)?;
    if comments.is_none() {
        if let Ok(v) = clean(b.clone(), None) {
            return Ok(v);
        }
    }
    clean(normalize(&b)?, comments)
}
fn clean(mut b: Vec<u8>, mut comments: Option<&mut Vec<u8>>) -> AppResult<Value> {
    let mut i = if b.starts_with(&[239, 187, 191]) {
        b[..3].fill(b' ');
        3
    } else {
        0
    };
    let mut comma = None;
    while i < b.len() {
        match b[i] {
            b'"' => {
                comma = None;
                i += 1;
                while i < b.len() {
                    match b[i] {
                        b'\\' => i += 2,
                        b'"' => {
                            i += 1;
                            break;
                        }
                        _ => i += 1,
                    }
                }
                continue;
            }
            b'/' if b.get(i + 1) == Some(&b'/') => {
                let start = i;
                while i < b.len() && !matches!(b[i], b'\n' | b'\r') {
                    i += 1
                }
                if let Some(out) = comments.as_deref_mut() {
                    out.extend_from_slice(&b[start..i]);
                    out.push(b'\n');
                }
                b[start..i].fill(b' ');
                continue;
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                let start = i;
                i += 2;
                while i + 1 < b.len() && &b[i..i + 2] != b"*/" {
                    i += 1
                }
                if i + 1 >= b.len() {
                    return Err(AppError::invalid("未结束的块注释"));
                }
                i += 2;
                if let Some(out) = comments.as_deref_mut() {
                    out.extend_from_slice(&b[start..i]);
                    out.push(b'\n');
                }
                for c in &mut b[start..i] {
                    if *c != b'\n' {
                        *c = b' '
                    }
                }
                continue;
            }
            b',' => comma = Some(i),
            b']' | b'}' => {
                if let Some(j) = comma.take() {
                    b[j] = b' '
                }
            }
            c if c.is_ascii_whitespace() => {}
            _ => comma = None,
        }
        i += 1;
    }
    Ok(serde_json::from_slice(&b)?)
}
pub fn read(p: impl AsRef<Path>) -> AppResult<Value> {
    parse(fs::read(p)?)
}

// 重新排版时将旧注释保留在文件头，避免把它们误当成新字段的说明。
pub(super) fn write(path: &Path, v: &Value) -> AppResult<()> {
    let mut out = vec![];
    if path.is_file() {
        let bytes = fs::read(path)?;
        if parse_inner(bytes, Some(&mut out)).is_err() {
            sdv_glossary::read_index_dict(path)?;
        }
    }
    serde_json::to_writer_pretty(&mut out, v)?;
    visual::atomic(path, &out)
}
