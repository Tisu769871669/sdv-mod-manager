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
    // Windows 上走 \\?\ 长路径读取，兼容尾随点或空格路径
    parse(fs::read(long_path(p.as_ref()))?)
}

/// 旧文件里的注释和它们所属的 key（按 key 路径记录，数组元素记作 `[序号]`）。
/// - `leading`：紧贴某个 key（或数组元素）上方的注释；
/// - `inline`：和某个 key 或它的值在同一行的行尾注释；
/// - `tail`：对象/数组里最后一个成员之后、右括号之前的注释；
/// - `header`/`footer`：整个 JSON 之前/之后的注释。
#[derive(Debug, Default)]
pub(super) struct Comments {
    pub header: Vec<String>,
    pub leading: HashMap<Vec<String>, Vec<String>>,
    pub inline: HashMap<Vec<String>, Vec<String>>,
    pub tail: HashMap<Vec<String>, Vec<String>>,
    pub footer: Vec<String>,
}
impl Comments {
    fn is_empty(&self) -> bool {
        self.header.is_empty()
            && self.leading.is_empty()
            && self.inline.is_empty()
            && self.tail.is_empty()
            && self.footer.is_empty()
    }
}
enum Frame {
    Obj(Option<String>, bool),
    Arr(usize),
}
fn member_path(stack: &[Frame]) -> Vec<String> {
    stack
        .iter()
        .map(|f| match f {
            Frame::Obj(k, _) => k.clone().unwrap_or_default(),
            Frame::Arr(i) => format!("[{i}]"),
        })
        .collect()
}

/// 扫一遍原文，把每条注释归到它所属的 key 上。遇到看不懂的结构返回 `None`，由调用方退回旧做法。
pub(super) fn comments(text: &str) -> Option<Comments> {
    let text = text.trim_start_matches('\u{feff}');
    let b = text.as_bytes();
    let mut c = Comments::default();
    let mut stack: Vec<Frame> = vec![];
    let mut pending: Vec<String> = vec![];
    // 最近一个成员（key 或值的结尾）所在的行和路径：同一行后面的注释算它的行尾注释。
    let mut last: Option<(usize, Vec<String>)> = None;
    let (mut line, mut i) = (0usize, 0usize);
    let (mut started, mut closed) = (false, false);
    // 值开始：数组元素前面攒着的注释归到这个元素。
    fn value_start(stack: &[Frame], pending: &mut Vec<String>, c: &mut Comments) {
        if matches!(stack.last(), Some(Frame::Arr(_))) && !pending.is_empty() {
            c.leading
                .entry(member_path(stack))
                .or_default()
                .append(pending);
        }
    }
    while i < b.len() {
        match b[i] {
            b'\n' => {
                line += 1;
                i += 1;
            }
            c0 if c0.is_ascii_whitespace() => i += 1,
            b'/' if matches!(b.get(i + 1), Some(b'/') | Some(b'*')) => {
                let start = i;
                let start_line = line;
                if b[i + 1] == b'/' {
                    while i < b.len() && !matches!(b[i], b'\n' | b'\r') {
                        i += 1
                    }
                } else {
                    i += 2;
                    while i + 1 < b.len() && &b[i..i + 2] != b"*/" {
                        line += usize::from(b[i] == b'\n');
                        i += 1
                    }
                    if i + 1 >= b.len() {
                        return None;
                    }
                    i += 2;
                }
                let note = text[start..i].trim_end().to_owned();
                match &last {
                    Some((l, p)) if *l == start_line && !closed => {
                        c.inline.entry(p.clone()).or_default().push(note)
                    }
                    _ if closed => c.footer.push(note),
                    _ if !started => c.header.push(note),
                    _ => pending.push(note),
                }
            }
            q @ (b'"' | b'\'') => {
                let start = i;
                i += 1;
                while i < b.len() && b[i] != q {
                    if b[i] == b'\\' {
                        i += 1;
                    }
                    line += usize::from(b.get(i) == Some(&b'\n'));
                    i += 1;
                }
                if i >= b.len() {
                    return None;
                }
                i += 1;
                let raw = &text[start..i];
                let is_key = matches!(stack.last(), Some(Frame::Obj(_, true)));
                if is_key {
                    let key = if q == b'"' {
                        serde_json::from_str::<String>(raw).ok()?
                    } else {
                        raw[1..raw.len() - 1].replace("\\'", "'")
                    };
                    if let Some(Frame::Obj(k, expect)) = stack.last_mut() {
                        *k = Some(key);
                        *expect = false;
                    }
                    let p = member_path(&stack);
                    if !pending.is_empty() {
                        c.leading.entry(p.clone()).or_default().append(&mut pending);
                    }
                    last = Some((line, p));
                } else {
                    value_start(&stack, &mut pending, &mut c);
                    last = Some((line, member_path(&stack)));
                }
            }
            b'{' | b'[' => {
                if stack.is_empty() {
                    if started {
                        return None;
                    }
                    started = true;
                    c.header.append(&mut pending);
                } else {
                    value_start(&stack, &mut pending, &mut c);
                    last = Some((line, member_path(&stack)));
                }
                stack.push(if b[i] == b'{' {
                    Frame::Obj(None, true)
                } else {
                    Frame::Arr(0)
                });
                i += 1;
            }
            b'}' | b']' => {
                let n = stack.len().checked_sub(1)?;
                if !pending.is_empty() {
                    c.tail
                        .entry(member_path(&stack[..n]))
                        .or_default()
                        .append(&mut pending);
                }
                stack.pop();
                if stack.is_empty() {
                    closed = true;
                    last = None;
                } else {
                    last = Some((line, member_path(&stack)));
                }
                i += 1;
            }
            b',' => {
                match stack.last_mut() {
                    Some(Frame::Obj(_, expect)) => *expect = true,
                    Some(Frame::Arr(idx)) => *idx += 1,
                    None => return None,
                }
                i += 1;
            }
            b':' => i += 1,
            _ => {
                // 不带引号的 key 或 true/false/null/数字
                let start = i;
                while i < b.len()
                    && !matches!(b[i], b',' | b':' | b'}' | b']' | b'/' | b'"' | b'\'')
                    && !b[i].is_ascii_whitespace()
                {
                    i += 1;
                }
                if i == start {
                    return None;
                }
                let token = &text[start..i];
                if let Some(Frame::Obj(k, expect @ true)) = stack.last_mut() {
                    *k = Some(token.to_owned());
                    *expect = false;
                    let p = member_path(&stack);
                    if !pending.is_empty() {
                        c.leading.entry(p.clone()).or_default().append(&mut pending);
                    }
                    last = Some((line, p));
                } else if stack.is_empty() {
                    return None;
                } else {
                    value_start(&stack, &mut pending, &mut c);
                    last = Some((line, member_path(&stack)));
                }
            }
        }
    }
    if !stack.is_empty() {
        return None;
    }
    c.footer.append(&mut pending);
    Some(c)
}

fn pad(out: &mut String, n: usize) {
    for _ in 0..n {
        out.push_str("  ");
    }
}
fn notes(out: &mut String, list: Option<Vec<String>>, indent: usize) {
    for n in list.into_iter().flatten() {
        pad(out, indent);
        out.push_str(&n);
        out.push('\n');
    }
}
fn inline(out: &mut String, list: Option<Vec<String>>) {
    let Some(mut list) = list else { return };
    // 块注释放前面，行注释只能放在最后。
    list.sort_by_key(|n| n.starts_with("//"));
    for n in list {
        out.push(' ');
        // 行尾注释不能跨行，多行块注释压成一行。
        out.push_str(&n.replace(['\r', '\n'], " "));
    }
}
fn emit(out: &mut String, v: &Value, path: &mut Vec<String>, indent: usize, c: &mut Comments) {
    let members: Vec<(String, Option<&str>, &Value)> = match v {
        Value::Object(m) => m
            .iter()
            .map(|(k, x)| (k.clone(), Some(k.as_str()), x))
            .collect(),
        Value::Array(a) => a
            .iter()
            .enumerate()
            .map(|(i, x)| (format!("[{i}]"), None, x))
            .collect(),
        _ => {
            out.push_str(&serde_json::to_string(v).unwrap_or_default());
            return;
        }
    };
    let (open, close) = if v.is_object() {
        ('{', '}')
    } else {
        ('[', ']')
    };
    let tail = c.tail.remove(path.as_slice());
    if members.is_empty() && tail.is_none() {
        out.push(open);
        out.push(close);
        return;
    }
    out.push(open);
    out.push('\n');
    let n = members.len();
    for (i, (seg, key, x)) in members.into_iter().enumerate() {
        path.push(seg);
        notes(out, c.leading.remove(path.as_slice()), indent + 1);
        pad(out, indent + 1);
        if let Some(k) = key {
            out.push_str(&serde_json::to_string(k).unwrap_or_default());
            out.push_str(": ");
        }
        emit(out, x, path, indent + 1, c);
        if i + 1 < n {
            out.push(',');
        }
        inline(out, c.inline.remove(path.as_slice()));
        out.push('\n');
        path.pop();
    }
    notes(out, tail, indent + 1);
    pad(out, indent);
    out.push(close);
}

/// 按旧文件里注释的位置重新排版：注释跟着原来的 key 走；key 已经不在了的注释放到文件头。
pub(super) fn render(v: &Value, mut c: Comments) -> String {
    let mut body = String::new();
    emit(&mut body, v, &mut vec![], 0, &mut c);
    let mut orphans: Vec<(Vec<String>, Vec<String>)> = c
        .leading
        .drain()
        .chain(c.inline.drain())
        .chain(c.tail.drain())
        .collect();
    orphans.sort();
    let mut out = String::new();
    for n in c.header.iter().chain(orphans.iter().flat_map(|x| &x.1)) {
        out.push_str(n);
        out.push('\n');
    }
    out.push_str(&body);
    for n in &c.footer {
        out.push('\n');
        out.push_str(n);
    }
    out
}

// 写回时保留旧文件里的注释：行内注释和紧贴 key 上方的注释跟着这个 key 走。
pub(super) fn write(path: &Path, v: &Value) -> AppResult<()> {
    let mut out = vec![];
    let lp = long_path(path);
    if lp.is_file() {
        let bytes = fs::read(&lp)?;
        let located = decode(bytes.clone())
            .ok()
            .and_then(|b| String::from_utf8(b).ok())
            .and_then(|t| comments(&t));
        match located {
            Some(c) if parse(bytes.clone()).is_ok() => {
                if !c.is_empty() {
                    return visual::atomic(path, render(v, c).as_bytes());
                }
            }
            _ => {
                // 结构认不出来时退回旧做法：注释统一放到文件头。
                if parse_inner(bytes, Some(&mut out)).is_err() {
                    sdv_glossary::read_index_dict(path)?;
                }
            }
        }
    }
    serde_json::to_writer_pretty(&mut out, v)?;
    visual::atomic(path, &out)
}
