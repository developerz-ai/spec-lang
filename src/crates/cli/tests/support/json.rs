//! Reading the lines `--json` prints: enough of JSON for whole, well-formed values.

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    /// The one value `text` holds; the error names the byte it stopped at.
    pub fn parse(text: &str) -> Result<Json, String> {
        let mut r = Reader { text, at: 0 };
        let v = r.value()?;
        r.space();
        if r.at == text.len() { Ok(v) } else { Err(r.unexpected()) }
    }

    /// The member `key` of an object; `Null` when there is none.
    pub fn get(&self, key: &str) -> &Json {
        let Json::Obj(items) = self else { return &Json::Null };
        items.iter().find(|(k, _)| k == key).map_or(&Json::Null, |(_, v)| v)
    }

    pub fn str(&self) -> Option<&str> {
        if let Json::Str(s) = self { Some(s) } else { None }
    }

    pub fn num(&self) -> Option<f64> {
        if let Json::Num(n) = self { Some(*n) } else { None }
    }
}

struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl Reader<'_> {
    fn rest(&self) -> &str {
        &self.text[self.at..]
    }

    fn unexpected(&self) -> String {
        format!("byte {}: unexpected {:?}", self.at, self.rest().chars().next())
    }

    fn space(&mut self) {
        self.at = self.text.len() - self.rest().trim_start_matches([' ', '\t', '\r', '\n']).len();
    }

    fn eat(&mut self, word: &str) -> bool {
        let found = self.rest().starts_with(word);
        self.at += if found { word.len() } else { 0 };
        found
    }

    fn value(&mut self) -> Result<Json, String> {
        self.space();
        for (word, v) in [("null", Json::Null), ("true", Json::Bool(true)), ("false", Json::Bool(false))] {
            if self.eat(word) {
                return Ok(v);
            }
        }
        if self.rest().starts_with('"') {
            return self.string().map(Json::Str);
        }
        if self.eat("[") {
            return self.items("]", Self::value).map(Json::Arr);
        }
        if self.eat("{") {
            return self.items("}", Self::member).map(Json::Obj);
        }
        let digits = self.rest().find(|c: char| !matches!(c, '0'..='9' | '-' | '+' | '.' | 'e' | 'E'));
        let end = self.at + digits.unwrap_or(self.rest().len());
        let n = self.text[self.at..end].parse().map_err(|_| self.unexpected())?;
        self.at = end;
        Ok(Json::Num(n))
    }

    fn member(&mut self) -> Result<(String, Json), String> {
        self.space();
        let key = self.string()?;
        self.space();
        if self.eat(":") { Ok((key, self.value()?)) } else { Err(self.unexpected()) }
    }

    fn items<T>(&mut self, close: &str, one: fn(&mut Self) -> Result<T, String>) -> Result<Vec<T>, String> {
        let mut out = Vec::new();
        self.space();
        if self.eat(close) {
            return Ok(out);
        }
        loop {
            out.push(one(self)?);
            self.space();
            if self.eat(close) {
                return Ok(out);
            }
            if !self.eat(",") {
                return Err(self.unexpected());
            }
        }
    }

    fn string(&mut self) -> Result<String, String> {
        if !self.eat("\"") {
            return Err(self.unexpected());
        }
        let mut out = String::new();
        loop {
            let c = self.rest().chars().next().ok_or("a string does not end")?;
            self.at += c.len_utf8();
            match c {
                '"' => return Ok(out),
                '\\' => out.push(self.escape()?),
                c => out.push(c),
            }
        }
    }

    fn escape(&mut self) -> Result<char, String> {
        let c = self.rest().chars().next().ok_or("a string does not end")?;
        self.at += c.len_utf8();
        Ok(match c {
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'u' => {
                let hex = self.rest().get(..4).ok_or("a short \\u escape")?;
                let c = u32::from_str_radix(hex, 16).ok().and_then(char::from_u32).ok_or("a bad \\u escape")?;
                self.at += 4;
                c
            }
            c => c,
        })
    }
}
