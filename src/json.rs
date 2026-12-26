// 极简 JSON（够解析场景配置，不引第三方 crate）
#[derive(Clone, Debug)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn parse(s: &str) -> Option<Json> {
        let b: Vec<char> = s.chars().collect();
        let mut i = 0usize;
        let v = parse_val(&b, &mut i)?;
        Some(v)
    }

    pub fn get(&self, k: &str) -> Option<&Json> {
        match self {
            Json::Obj(m) => m.iter().find(|(kk, _)| kk == k).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Num(n) => Some(*n),
            _ => None,
        }
    }
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(b) => Some(*b),
            _ => None,
        }
    }
    pub fn as_arr(&self) -> Option<&Vec<Json>> {
        match self {
            Json::Arr(a) => Some(a),
            _ => None,
        }
    }
    pub fn str_or(&self, k: &str, d: &str) -> String {
        self.get(k).and_then(|v| v.as_str()).unwrap_or(d).to_string()
    }
    pub fn num_or(&self, k: &str, d: f64) -> f64 {
        self.get(k).and_then(|v| v.as_f64()).unwrap_or(d)
    }

    pub fn dump(&self) -> String {
        let mut s = String::new();
        self.write(&mut s);
        s
    }

    fn write(&self, s: &mut String) {
        match self {
            Json::Null => s.push_str("null"),
            Json::Bool(b) => s.push_str(if *b { "true" } else { "false" }),
            Json::Num(n) => {
                if n.fract() == 0.0 {
                    s.push_str(&format!("{}", *n as i64));
                } else {
                    s.push_str(&format!("{}", n));
                }
            }
            Json::Str(v) => {
                s.push('"');
                for c in v.chars() {
                    match c {
                        '"' => s.push_str("\\\""),
                        '\\' => s.push_str("\\\\"),
                        '\n' => s.push_str("\\n"),
                        _ => s.push(c),
                    }
                }
                s.push('"');
            }
            Json::Arr(a) => {
                s.push('[');
                for (i, v) in a.iter().enumerate() {
                    if i > 0 {
                        s.push(',');
                    }
                    v.write(s);
                }
                s.push(']');
            }
            Json::Obj(m) => {
                s.push('{');
                for (i, (k, v)) in m.iter().enumerate() {
                    if i > 0 {
                        s.push(',');
                    }
                    Json::Str(k.clone()).write(s);
                    s.push(':');
                    v.write(s);
                }
                s.push('}');
            }
        }
    }
}

fn skip(b: &[char], i: &mut usize) {
    while *i < b.len() && (b[*i] == ' ' || b[*i] == '\n' || b[*i] == '\r' || b[*i] == '\t') {
        *i += 1;
    }
}

fn parse_val(b: &[char], i: &mut usize) -> Option<Json> {
    skip(b, i);
    if *i >= b.len() {
        return None;
    }
    match b[*i] {
        '{' => {
            *i += 1;
            let mut m = Vec::new();
            loop {
                skip(b, i);
                if *i >= b.len() {
                    return None;
                }
                if b[*i] == '}' {
                    *i += 1;
                    break;
                }
                if b[*i] == ',' {
                    *i += 1;
                    continue;
                }
                let k = match parse_val(b, i)? {
                    Json::Str(s) => s,
                    _ => return None,
                };
                skip(b, i);
                if *i < b.len() && b[*i] == ':' {
                    *i += 1;
                }
                let v = parse_val(b, i)?;
                m.push((k, v));
            }
            Some(Json::Obj(m))
        }
        '[' => {
            *i += 1;
            let mut a = Vec::new();
            loop {
                skip(b, i);
                if *i >= b.len() {
                    return None;
                }
                if b[*i] == ']' {
                    *i += 1;
                    break;
                }
                if b[*i] == ',' {
                    *i += 1;
                    continue;
                }
                a.push(parse_val(b, i)?);
            }
            Some(Json::Arr(a))
        }
        '"' => {
            *i += 1;
            let mut s = String::new();
            while *i < b.len() {
                let c = b[*i];
                *i += 1;
                if c == '"' {
                    break;
                }
                if c == '\\' {
                    if *i < b.len() {
                        let e = b[*i];
                        *i += 1;
                        match e {
                            'n' => s.push('\n'),
                            't' => s.push('\t'),
                            'r' => s.push('\r'),
                            'u' => {
                                if *i + 4 <= b.len() {
                                    let hex: String = b[*i..*i + 4].iter().collect();
                                    *i += 4;
                                    if let Ok(n) = u32::from_str_radix(&hex, 16) {
                                        if let Some(ch) = char::from_u32(n) {
                                            s.push(ch);
                                        }
                                    }
                                }
                            }
                            other => s.push(other),
                        }
                    }
                } else {
                    s.push(c);
                }
            }
            Some(Json::Str(s))
        }
        't' => {
            // 更严格：必须真的是 "true"，否则当畸形输入返回 None（截断的 config 不会把小尾巴吃掉）
            if *i + 4 <= b.len() && &b[*i..*i + 4] == &['t', 'r', 'u', 'e'] {
                *i += 4;
                Some(Json::Bool(true))
            } else {
                None
            }
        }
        'f' => {
            if *i + 5 <= b.len() && &b[*i..*i + 5] == &['f', 'a', 'l', 's', 'e'] {
                *i += 5;
                Some(Json::Bool(false))
            } else {
                None
            }
        }
        'n' => {
            if *i + 4 <= b.len() && &b[*i..*i + 4] == &['n', 'u', 'l', 'l'] {
                *i += 4;
                Some(Json::Null)
            } else {
                None
            }
        }
        _ => {
            let start = *i;
            while *i < b.len() && (b[*i].is_ascii_digit() || b[*i] == '-' || b[*i] == '+' || b[*i] == '.' || b[*i] == 'e' || b[*i] == 'E') {
                *i += 1;
            }
            let s: String = b[start..*i].iter().collect();
            s.parse::<f64>().ok().map(Json::Num)
        }
    }
}
