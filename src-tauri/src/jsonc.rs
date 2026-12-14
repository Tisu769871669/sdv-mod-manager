use super::*;

// 在文件缓冲区内覆盖注释和尾逗号，保持原始行列位置。
pub fn parse(mut b: Vec<u8>) -> AppResult<Value> {
    // 少量旧中文包仍以 Windows 简体中文代码页保存，仅在 UTF-8 无效时回退。
    if std::str::from_utf8(&b).is_err() {
        b = encoding_rs::GBK
            .decode_without_bom_handling_and_without_replacement(&b)
            .ok_or_else(|| AppError::invalid("文件不符合 UTF-8 或 GBK 编码"))?
            .into_owned()
            .into_bytes();
    }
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
                while i < b.len() && !matches!(b[i], b'\n' | b'\r') {
                    b[i] = b' ';
                    i += 1
                }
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
