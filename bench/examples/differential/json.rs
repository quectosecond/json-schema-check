//! A JSON tree that keeps every number as it is spelled, for making,
//! changing and shrinking inputs. Neither side's reader is used, so that
//! what is generated does not depend on either.

#[derive(Clone, Debug, PartialEq)]
pub enum J {
    Null,
    Bool(bool),
    Num(String),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}

impl J {
    pub fn s(t: &str) -> J {
        J::Str(t.to_string())
    }
    pub fn n(t: impl ToString) -> J {
        J::Num(t.to_string())
    }
    pub fn get(&self, k: &str) -> Option<&J> {
        match self {
            J::Obj(m) => m.iter().find(|(n, _)| n == k).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn str(&self) -> Option<&str> {
        match self {
            J::Str(s) => Some(s),
            _ => None,
        }
    }
    /// Sets a member, replacing one of the same name.
    pub fn set(&mut self, k: &str, v: J) {
        if let J::Obj(m) = self {
            match m.iter_mut().find(|(n, _)| n == k) {
                Some(e) => e.1 = v,
                None => m.push((k.to_string(), v)),
            }
        }
    }
    pub fn text(&self) -> String {
        let mut s = String::new();
        self.write(&mut s);
        s
    }
    fn write(&self, o: &mut String) {
        match self {
            J::Null => o.push_str("null"),
            J::Bool(b) => o.push_str(if *b { "true" } else { "false" }),
            J::Num(n) => o.push_str(n),
            J::Str(s) => quote(s, o),
            J::Arr(v) => {
                o.push('[');
                for (i, x) in v.iter().enumerate() {
                    if i > 0 {
                        o.push(',');
                    }
                    x.write(o);
                }
                o.push(']');
            }
            J::Obj(m) => {
                o.push('{');
                for (i, (k, x)) in m.iter().enumerate() {
                    if i > 0 {
                        o.push(',');
                    }
                    quote(k, o);
                    o.push(':');
                    x.write(o);
                }
                o.push('}');
            }
        }
    }
    /// Every string in it, names included.
    pub fn strings(&self) -> String {
        match self {
            J::Str(s) => s.clone(),
            J::Arr(v) => v.iter().map(J::strings).collect(),
            J::Obj(m) => m.iter().map(|(k, x)| k.clone() + &x.strings()).collect(),
            _ => String::new(),
        }
    }
    /// The number of nodes.
    pub fn count(&self) -> usize {
        1 + match self {
            J::Arr(v) => v.iter().map(J::count).sum(),
            J::Obj(m) => m.iter().map(|(_, v)| v.count()).sum(),
            _ => 0,
        }
    }
    /// The `k`th node in document order.
    pub fn at_mut(&mut self, k: &mut usize) -> Option<&mut J> {
        if *k == 0 {
            return Some(self);
        }
        *k -= 1;
        match self {
            J::Arr(v) => v.iter_mut().find_map(|x| x.at_mut(k)),
            J::Obj(m) => m.iter_mut().find_map(|(_, x)| x.at_mut(k)),
            _ => None,
        }
    }
    pub fn at(&self, k: &mut usize) -> Option<&J> {
        if *k == 0 {
            return Some(self);
        }
        *k -= 1;
        match self {
            J::Arr(v) => v.iter().find_map(|x| x.at(k)),
            J::Obj(m) => m.iter().find_map(|(_, x)| x.at(k)),
            _ => None,
        }
    }
    /// Whether some object names a member twice.
    pub fn duplicate(&self) -> bool {
        match self {
            J::Arr(v) => v.iter().any(J::duplicate),
            J::Obj(m) => {
                let mut k: Vec<&str> = m.iter().map(|(n, _)| n.as_str()).collect();
                k.sort_unstable();
                k.windows(2).any(|w| w[0] == w[1]) || m.iter().any(|(_, v)| v.duplicate())
            }
            _ => false,
        }
    }
}

fn quote(s: &str, o: &mut String) {
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
}

/// Reads text both sides are known to accept, or text of the generators; it
/// is lenient, so a use of it first asks a real reader whether it is JSON.
pub fn read(t: &str) -> Option<J> {
    let t = t.strip_prefix('\u{feff}').unwrap_or(t);
    let mut p = P {
        b: t.as_bytes(),
        t,
        i: 0,
    };
    let v = p.value()?;
    p.ws();
    (p.i == p.b.len()).then_some(v)
}

struct P<'a> {
    b: &'a [u8],
    t: &'a str,
    i: usize,
}

impl P<'_> {
    fn ws(&mut self) {
        while self.i < self.b.len() && b" \t\r\n".contains(&self.b[self.i]) {
            self.i += 1;
        }
    }
    fn eat(&mut self, c: u8) -> bool {
        self.ws();
        let ok = self.b.get(self.i) == Some(&c);
        self.i += ok as usize;
        ok
    }
    fn value(&mut self) -> Option<J> {
        self.ws();
        match *self.b.get(self.i)? {
            b'{' => {
                self.i += 1;
                let mut m = Vec::new();
                if self.eat(b'}') {
                    return Some(J::Obj(m));
                }
                loop {
                    self.ws();
                    let k = self.string()?;
                    if !self.eat(b':') {
                        return None;
                    }
                    m.push((k, self.value()?));
                    if self.eat(b'}') {
                        return Some(J::Obj(m));
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            b'[' => {
                self.i += 1;
                let mut v = Vec::new();
                if self.eat(b']') {
                    return Some(J::Arr(v));
                }
                loop {
                    v.push(self.value()?);
                    if self.eat(b']') {
                        return Some(J::Arr(v));
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            b'"' => self.string().map(J::Str),
            b't' => self.word("true", J::Bool(true)),
            b'f' => self.word("false", J::Bool(false)),
            b'n' => self.word("null", J::Null),
            _ => {
                let s = self.i;
                while self.i < self.b.len() && b"+-0123456789.eE".contains(&self.b[self.i]) {
                    self.i += 1;
                }
                (self.i > s).then(|| J::Num(self.t[s..self.i].to_string()))
            }
        }
    }
    fn word(&mut self, w: &str, v: J) -> Option<J> {
        self.t[self.i..].starts_with(w).then(|| {
            self.i += w.len();
            v
        })
    }
    fn hex(&mut self) -> Option<u32> {
        let h = self.t.get(self.i..self.i + 4)?;
        self.i += 4;
        u32::from_str_radix(h, 16).ok()
    }
    fn string(&mut self) -> Option<String> {
        if self.b.get(self.i) != Some(&b'"') {
            return None;
        }
        self.i += 1;
        let mut o = String::new();
        loop {
            let s = self.i;
            while !matches!(self.b.get(self.i)?, b'"' | b'\\') {
                self.i += 1;
            }
            o.push_str(&self.t[s..self.i]);
            self.i += 1;
            if self.b[self.i - 1] == b'"' {
                return Some(o);
            }
            let e = *self.b.get(self.i)?;
            self.i += 1;
            o.push(match e {
                b'n' => '\n',
                b't' => '\t',
                b'r' => '\r',
                b'b' => '\u{8}',
                b'f' => '\u{c}',
                b'u' => {
                    let hi = self.hex()?;
                    if (0xD800..0xDC00).contains(&hi) {
                        self.i += 2;
                        let lo = self.hex()?;
                        char::from_u32(0x10000 + ((hi - 0xD800) << 10) + lo.checked_sub(0xDC00)?)?
                    } else {
                        char::from_u32(hi)?
                    }
                }
                c => c as char,
            });
        }
    }
}

/// The generators' stream (xorshift64*, as the differential of generated
/// code has it).
pub struct Rng(pub u64);

impl Rng {
    pub fn new(seed: u64, part: u64) -> Rng {
        // splitmix64 of both, so that neighbouring parts share nothing.
        let mut z = seed ^ part.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        Rng((z ^ (z >> 31)) | 1)
    }
    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    pub fn below(&mut self, n: usize) -> usize {
        ((self.next() >> 11) % n.max(1) as u64) as usize
    }
    pub fn pct(&mut self, p: usize) -> bool {
        self.below(100) < p
    }
    pub fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[self.below(xs.len())]
    }
}
