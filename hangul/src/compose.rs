use crate::{pair, split, syllable, LEADS, TAILS, VOWELS};

/// 조합 중인 글자 하나
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Block {
    lead: Option<char>,
    vowel: Option<char>,
    tail: Option<char>,
}

impl Block {
    fn text(self) -> Option<char> {
        match (self.lead, self.vowel) {
            (Some(l), Some(v)) => Some(syllable(l, v, self.tail)),
            (l, v) => l.or(v),
        }
    }
}

/// 두벌식 조합기. 낱자를 하나씩 넣으면, 다 정해진 글자를 돌려주고 나머지는 조합 중으로 들고 있는다
#[derive(Clone, Debug, Default)]
pub struct Composer {
    /// 낱자를 누를 때마다의 모습 (마지막이 지금). 지우기는 한 칸 되돌리기
    steps: Vec<Block>,
}

impl Composer {
    fn now(&self) -> Block {
        self.steps.last().copied().unwrap_or_default()
    }

    /// 조합 중인 글자
    pub fn preedit(&self) -> Option<char> {
        self.now().text()
    }

    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// 조합을 끝내고 그 글자를 돌려준다
    pub fn flush(&mut self) -> Option<char> {
        let c = self.preedit();
        self.steps.clear();
        c
    }

    /// 마지막에 누른 낱자를 지운다. 조합 중인 게 없었으면 false
    pub fn backspace(&mut self) -> bool {
        self.steps.pop().is_some()
    }

    /// 낱자(ㄱ, ㅏ …)를 누름. 이제 정해진 글자가 있으면 돌려준다
    pub fn push(&mut self, jamo: char) -> Option<char> {
        let b = self.now();
        let next = if VOWELS.contains(&jamo) {
            match b {
                // 각 + ㅏ → 가 + 가 : 받침이 다음 글자의 첫소리로
                Block { lead: Some(lead), vowel: Some(vowel), tail: Some(tail) } => {
                    let (stay, moved) = split(tail).map_or((None, tail), |(a, b)| (Some(a), b));
                    let first = Block { lead: Some(moved), ..Default::default() };
                    self.steps = vec![first, Block { vowel: Some(jamo), ..first }];
                    return Some(syllable(lead, vowel, stay));
                }
                Block { vowel: Some(v), .. } => pair(v, jamo).map(|v| Block { vowel: Some(v), ..b }),
                _ => Some(Block { vowel: Some(jamo), ..b }),
            }
        } else {
            match b {
                Block { lead: None, vowel: None, .. } => Some(Block { lead: Some(jamo), ..b }),
                Block { lead: Some(_), vowel: Some(_), tail: None } if TAILS.contains(&jamo) => Some(Block { tail: Some(jamo), ..b }),
                Block { tail: Some(t), .. } => pair(t, jamo).map(|t| Block { tail: Some(t), ..b }),
                _ => None,
            }
        };
        match next {
            Some(b) => {
                self.steps.push(b);
                None
            }
            // 더 붙일 수 없으면 새 글자
            None => {
                let done = self.flush();
                let lead = LEADS.contains(&jamo);
                self.steps.push(Block { lead: lead.then_some(jamo), vowel: (!lead).then_some(jamo), tail: None });
                done
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{jamo, stream};

    /// 영문 자판으로 친 것 (`<` 는 지우기)
    fn typed(keys: &str) -> String {
        let (mut c, mut out) = (Composer::default(), String::new());
        for k in keys.chars() {
            match (k, jamo(k)) {
                ('<', _) => {
                    if !c.backspace() {
                        out.pop();
                    }
                }
                (_, Some(j)) => out.extend(c.push(j)),
                (k, None) => {
                    out.extend(c.flush());
                    out.push(k);
                }
            }
        }
        out.extend(c.flush());
        out
    }

    #[test]
    fn words() {
        for (keys, text) in [
            ("dkssudgktpdy", "안녕하세요"),
            ("tkwls", "사진"),
            ("rkrk", "가가"),
            ("ekfrdl", "닭이"),
            ("ekfrl", "달기"),
            ("dksgdk", "않아"),
            ("dksgek", "않다"),
            ("RhcEkarl", "꽃땀기"),
            ("rhkwkd", "과장"),
            ("dnpfzja", "웰컴"),
            ("dmlwk", "의자"),
            ("rkEo", "가때"),
            ("dlTdj", "있어"),
            ("ㅋ", "ㅋ"),
            ("zzz", "ㅋㅋㅋ"),
            ("rt", "ㄱㅅ"),
            ("kkl", "ㅏㅏㅣ"),
            ("hk", "ㅘ"),
            ("rkQk", "가빠"),
            ("gksrmf dlqfur", "한글 입력"),
            ("QTkW", "ㅃ싸ㅉ"),
        ] {
            assert_eq!(typed(keys), text, "{keys}");
        }
    }

    #[test]
    fn backspace_takes_one_key_at_a_time() {
        for (keys, text) in [
            ("ekfr<", "달"),
            ("ekfr<<", "다"),
            ("ekfr<<<", "ㄷ"),
            ("ekfr<<<<", ""),
            ("rhk<", "고"),
            // 받침이 넘어간 뒤: 새 글자를 다 지우면 앞 글자는 통째로
            ("rkrk<", "가ㄱ"),
            ("rkrk<<", "가"),
            ("rkrk<<<", ""),
        ] {
            assert_eq!(typed(keys), text, "{keys}");
        }
    }

    /// 모든 글자: 누른 키로 바꿨다가 다시 치면 그 글자
    #[test]
    fn every_syllable_round_trips() {
        for c in '가'..='힣' {
            // 큰글자(ㄲ 등)도 살려서
            assert_eq!(typed(&crate::keys::typed_keys(c)), c.to_string());
            assert!(stream(&c.to_string()).is_ascii());
        }
    }
}
