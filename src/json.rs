//! Small JSON reader for the rules file, and a string writer for the report.
//! Error texts follow the form "message: line L column C (char N)".

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
}

/// Parse one JSON document. NaN, Infinity and -Infinity are accepted as numbers.
pub fn parse(text: &str) -> Result<Json, String> {
    let mut p = Parser { chars: text.chars().collect(), pos: 0 };
    p.skip_ws();
    let value = p.value()?;
    p.skip_ws();
    if p.pos < p.chars.len() {
        return Err(p.error("Extra data", p.pos));
    }
    Ok(value)
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(c) = self.peek() {
            if c == ' ' || c == '\t' || c == '\n' || c == '\r' {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn error(&self, msg: &str, pos: usize) -> String {
        let mut line = 1;
        let mut last_newline: Option<usize> = None;
        for (i, c) in self.chars.iter().enumerate().take(pos) {
            if *c == '\n' {
                line += 1;
                last_newline = Some(i);
            }
        }
        let column = match last_newline {
            Some(i) => pos - i,
            None => pos + 1,
        };
        format!("{}: line {} column {} (char {})", msg, line, column, pos)
    }

    /// Consume the word when the text continues with it.
    fn word(&mut self, w: &str) -> bool {
        let wc: Vec<char> = w.chars().collect();
        if self.pos + wc.len() > self.chars.len() {
            return false;
        }
        for (k, c) in wc.iter().enumerate() {
            if self.chars[self.pos + k] != *c {
                return false;
            }
        }
        self.pos += wc.len();
        true
    }

    fn value(&mut self) -> Result<Json, String> {
        let c = match self.peek() {
            Some(c) => c,
            None => return Err(self.error("Expecting value", self.pos)),
        };
        if c == '"' {
            let s = self.string()?;
            return Ok(Json::Str(s));
        }
        if c == '{' {
            return self.object();
        }
        if c == '[' {
            return self.array();
        }
        if self.word("null") {
            return Ok(Json::Null);
        }
        if self.word("true") {
            return Ok(Json::Bool(true));
        }
        if self.word("false") {
            return Ok(Json::Bool(false));
        }
        if let Some(x) = self.number() {
            return Ok(Json::Num(x));
        }
        if self.word("NaN") {
            return Ok(Json::Num(f64::NAN));
        }
        if self.word("Infinity") {
            return Ok(Json::Num(f64::INFINITY));
        }
        if self.word("-Infinity") {
            return Ok(Json::Num(f64::NEG_INFINITY));
        }
        Err(self.error("Expecting value", self.pos))
    }

    /// Number with the JSON grammar. The position moves only on success.
    fn number(&mut self) -> Option<f64> {
        let n = self.chars.len();
        let start = self.pos;
        let mut i = self.pos;
        if i < n && self.chars[i] == '-' {
            i += 1;
        }
        if i < n && self.chars[i] == '0' {
            i += 1;
        } else if i < n && self.chars[i] >= '1' && self.chars[i] <= '9' {
            while i < n && self.chars[i].is_ascii_digit() {
                i += 1;
            }
        } else {
            return None;
        }
        if i + 1 < n && self.chars[i] == '.' && self.chars[i + 1].is_ascii_digit() {
            i += 1;
            while i < n && self.chars[i].is_ascii_digit() {
                i += 1;
            }
        }
        if i < n && (self.chars[i] == 'e' || self.chars[i] == 'E') {
            let mut j = i + 1;
            if j < n && (self.chars[j] == '+' || self.chars[j] == '-') {
                j += 1;
            }
            if j < n && self.chars[j].is_ascii_digit() {
                while j < n && self.chars[j].is_ascii_digit() {
                    j += 1;
                }
                i = j;
            }
        }
        let text: String = self.chars[start..i].iter().collect();
        match text.parse::<f64>() {
            Ok(x) => {
                self.pos = i;
                Some(x)
            }
            Err(_) => None,
        }
    }

    fn hex4(&self, at: usize) -> Result<u32, String> {
        let mut v: u32 = 0;
        for i in at..at + 4 {
            let d = match self.chars.get(i).and_then(|c| c.to_digit(16)) {
                Some(d) => d,
                None => return Err(self.error("Invalid \\uXXXX escape", at - 1)),
            };
            v = v * 16 + d;
        }
        Ok(v)
    }

    fn string(&mut self) -> Result<String, String> {
        let begin = self.pos;
        self.pos += 1;
        let mut out = String::new();
        loop {
            let c = match self.peek() {
                Some(c) => c,
                None => return Err(self.error("Unterminated string starting at", begin)),
            };
            if c == '"' {
                self.pos += 1;
                return Ok(out);
            }
            if c == '\\' {
                let esc = match self.chars.get(self.pos + 1) {
                    Some(e) => *e,
                    None => return Err(self.error("Unterminated string starting at", begin)),
                };
                if esc == 'u' {
                    let hi = self.hex4(self.pos + 2)?;
                    self.pos += 6;
                    let mut code = hi;
                    let pair_follows = self.chars.get(self.pos) == Some(&'\\') && self.chars.get(self.pos + 1) == Some(&'u');
                    if (0xd800..=0xdbff).contains(&hi) && pair_follows {
                        if let Ok(lo) = self.hex4(self.pos + 2) {
                            if (0xdc00..=0xdfff).contains(&lo) {
                                code = 0x10000 + ((hi - 0xd800) << 10) + (lo - 0xdc00);
                                self.pos += 6;
                            }
                        }
                    }
                    out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                    continue;
                }
                let decoded = match esc {
                    '"' => '"',
                    '\\' => '\\',
                    '/' => '/',
                    'b' => '\u{8}',
                    'f' => '\u{c}',
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    _ => return Err(self.error("Invalid \\escape", self.pos)),
                };
                out.push(decoded);
                self.pos += 2;
                continue;
            }
            if (c as u32) < 0x20 {
                return Err(self.error("Invalid control character at", self.pos));
            }
            out.push(c);
            self.pos += 1;
        }
    }

    fn object(&mut self) -> Result<Json, String> {
        self.pos += 1;
        let mut pairs: Vec<(String, Json)> = Vec::new();
        self.skip_ws();
        if self.peek() == Some('}') {
            self.pos += 1;
            return Ok(Json::Obj(pairs));
        }
        loop {
            if self.peek() != Some('"') {
                return Err(self.error("Expecting property name enclosed in double quotes", self.pos));
            }
            let key = self.string()?;
            self.skip_ws();
            if self.peek() != Some(':') {
                return Err(self.error("Expecting ':' delimiter", self.pos));
            }
            self.pos += 1;
            self.skip_ws();
            let v = self.value()?;
            pairs.push((key, v));
            self.skip_ws();
            match self.peek() {
                Some('}') => {
                    self.pos += 1;
                    return Ok(Json::Obj(pairs));
                }
                Some(',') => {
                    let comma = self.pos;
                    self.pos += 1;
                    self.skip_ws();
                    if self.peek() == Some('}') {
                        return Err(self.error("Illegal trailing comma before end of object", comma));
                    }
                }
                _ => return Err(self.error("Expecting ',' delimiter", self.pos)),
            }
        }
    }

    fn array(&mut self) -> Result<Json, String> {
        self.pos += 1;
        let mut items: Vec<Json> = Vec::new();
        self.skip_ws();
        if self.peek() == Some(']') {
            self.pos += 1;
            return Ok(Json::Arr(items));
        }
        loop {
            let v = self.value()?;
            items.push(v);
            self.skip_ws();
            match self.peek() {
                Some(']') => {
                    self.pos += 1;
                    return Ok(Json::Arr(items));
                }
                Some(',') => {
                    let comma = self.pos;
                    self.pos += 1;
                    self.skip_ws();
                    if self.peek() == Some(']') {
                        return Err(self.error("Illegal trailing comma before end of array", comma));
                    }
                }
                _ => return Err(self.error("Expecting ',' delimiter", self.pos)),
            }
        }
    }
}

/// JSON string with ASCII output only: other characters become \uXXXX.
pub fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            ' '..='~' => out.push(c),
            _ => {
                let mut buf = [0u16; 2];
                for unit in c.encode_utf16(&mut buf).iter() {
                    out.push_str(&format!("\\u{:04x}", unit));
                }
            }
        }
    }
    out.push('"');
    out
}
