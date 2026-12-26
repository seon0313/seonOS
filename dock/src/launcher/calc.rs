//! 입력 칸의 간단한 계산: + − × ÷ ( ) %

/// 계산식이면 답. 아니거나 답이 없으면(0으로 나누기 등) None
pub fn calc(text: &str) -> Option<f64> {
    let s: Vec<char> = text.chars().filter(|c| !matches!(c, ',' | '=') && !c.is_whitespace()).map(operator).collect();
    let known = |c: &char| c.is_ascii_digit() || ".+-*/()%".contains(*c);
    if !s.iter().all(known) || !s.iter().any(char::is_ascii_digit) {
        return None;
    }
    let mut p = Parser { s, i: 0 };
    let v = p.sum()?;
    (p.i == p.s.len() && v.is_finite()).then_some(v)
}

/// 한글을 켠 채로 친 x(ㅌ)도 곱하기로
fn operator(c: char) -> char {
    match c {
        '×' | 'x' | 'X' | 'ㅌ' => '*',
        '÷' => '/',
        '−' | '–' => '-',
        c => c,
    }
}

struct Parser {
    s: Vec<char>,
    i: usize,
}

impl Parser {
    fn eat(&mut self, c: char) -> bool {
        let hit = self.s.get(self.i) == Some(&c);
        self.i += hit as usize;
        hit
    }

    /// 치는 중이라 끝에 남은 연산자(`12 +`)는 없는 것으로 친다
    fn dangling(&self) -> bool {
        self.i + 1 >= self.s.len()
    }

    fn sum(&mut self) -> Option<f64> {
        let mut v = self.product()?;
        loop {
            match self.s.get(self.i) {
                Some('+' | '-') if self.dangling() => self.i += 1,
                Some('+') => {
                    self.i += 1;
                    v += self.product()?;
                }
                Some('-') => {
                    self.i += 1;
                    v -= self.product()?;
                }
                _ => return Some(v),
            }
        }
    }

    fn product(&mut self) -> Option<f64> {
        let mut v = self.number()?;
        loop {
            match self.s.get(self.i) {
                Some('*' | '/') if self.dangling() => self.i += 1,
                Some('*') => {
                    self.i += 1;
                    v *= self.number()?;
                }
                Some('/') => {
                    self.i += 1;
                    v /= self.number()?;
                }
                _ => return Some(v),
            }
        }
    }

    fn number(&mut self) -> Option<f64> {
        if self.eat('-') {
            return Some(-self.number()?);
        }
        let mut v = if self.eat('(') {
            let v = self.sum()?;
            // 아직 안 닫은 괄호도 계산해 보여 준다
            if !self.eat(')') && self.i < self.s.len() {
                return None;
            }
            v
        } else {
            let digits = self.s[self.i..].iter().take_while(|c| c.is_ascii_digit() || **c == '.').count();
            let text: String = self.s[self.i..self.i + digits].iter().collect();
            self.i += digits;
            text.parse().ok()?
        };
        if self.eat('%') {
            v /= 100.0;
        }
        Some(v)
    }
}

/// 값 그대로 (복사할 때). 0.1 + 0.2 같은 계산 오차는 다듬는다
pub fn plain(v: f64) -> String {
    let digits = 11 - v.abs().max(1e-300).log10().floor() as i32;
    let s = format!("{v:.*}", digits.clamp(0, 10) as usize);
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { &s };
    if s == "-0" { "0".into() } else { s.into() }
}

/// 세 자리마다 쉼표
pub fn pretty(v: f64) -> String {
    let s = plain(v);
    let (sign, s) = s.strip_prefix('-').map_or(("", s.as_str()), |r| ("-", r));
    let (whole, rest) = s.split_at(s.find('.').unwrap_or(s.len()));
    let mut out = String::from(sign);
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums() {
        for (q, a) in [
            ("1920*0.8", "1,536"),
            ("12 + 30 × 2", "72"),
            ("(12+30)*2", "84"),
            ("100/8", "12.5"),
            ("0.1+0.2", "0.3"),
            ("50%", "0.5"),
            ("200*15%", "30"),
            ("-3+1", "-2"),
            ("12+", "12"),
            ("(1+2", "3"),
            ("3ㅌ4", "12"),
            ("1,234,567+1", "1,234,568"),
            ("10/3", "3.3333333333"),
            ("2*-3", "-6"),
        ] {
            assert_eq!(calc(q).map(pretty).as_deref(), Some(a), "{q}");
        }
        for q in ["", "1/0", "a+1", "+", "1..2", "2(3)", ")"] {
            assert_eq!(calc(q).map(pretty), None, "{q}");
        }
        assert_eq!(plain(1234.5), "1234.5");
    }
}
