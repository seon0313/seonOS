use crate::{parts, split, LEADS, TAILS, VOWELS};

/// 두벌식 자판: (영문 키, 낱자). 대문자는 Shift
const LAYOUT: [(char, char); 33] = [
    ('q', 'ㅂ'),
    ('w', 'ㅈ'),
    ('e', 'ㄷ'),
    ('r', 'ㄱ'),
    ('t', 'ㅅ'),
    ('y', 'ㅛ'),
    ('u', 'ㅕ'),
    ('i', 'ㅑ'),
    ('o', 'ㅐ'),
    ('p', 'ㅔ'),
    ('a', 'ㅁ'),
    ('s', 'ㄴ'),
    ('d', 'ㅇ'),
    ('f', 'ㄹ'),
    ('g', 'ㅎ'),
    ('h', 'ㅗ'),
    ('j', 'ㅓ'),
    ('k', 'ㅏ'),
    ('l', 'ㅣ'),
    ('z', 'ㅋ'),
    ('x', 'ㅌ'),
    ('c', 'ㅊ'),
    ('v', 'ㅍ'),
    ('b', 'ㅠ'),
    ('n', 'ㅜ'),
    ('m', 'ㅡ'),
    ('Q', 'ㅃ'),
    ('W', 'ㅉ'),
    ('E', 'ㄸ'),
    ('R', 'ㄲ'),
    ('T', 'ㅆ'),
    ('O', 'ㅒ'),
    ('P', 'ㅖ'),
];

/// 영문 키 → 낱자. Shift 로 바뀌지 않는 키는 대문자도 같은 낱자
pub fn jamo(key: char) -> Option<char> {
    let find = |k| LAYOUT.iter().find(|l| l.0 == k).map(|l| l.1);
    find(key).or_else(|| find(key.to_ascii_lowercase()))
}

fn push_keys(jamo: char, out: &mut String) {
    match split(jamo) {
        Some((a, b)) => {
            push_keys(a, out);
            push_keys(b, out);
        }
        None => out.extend(LAYOUT.iter().find(|l| l.1 == jamo).map(|l| l.0)),
    }
}

fn is_jamo(c: char) -> bool {
    ('ㄱ'..='ㅣ').contains(&c)
}

/// 이 글자를 치려고 누른 키 (Shift 는 대문자)
pub(crate) fn typed_keys(c: char) -> String {
    let mut out = String::new();
    match parts(c) {
        Some((l, v, t)) => {
            push_keys(LEADS[l], &mut out);
            push_keys(VOWELS[v], &mut out);
            if t > 0 {
                push_keys(TAILS[t], &mut out);
            }
        }
        None if is_jamo(c) => push_keys(c, &mut out),
        None => out.push(c),
    }
    out
}

/// 찾기용: 소문자로, 빈칸은 없는 것으로 친다
pub fn keys_of(c: char) -> String {
    if c.is_whitespace() { String::new() } else { typed_keys(c).to_lowercase() }
}

/// 글 전체를 누른 키 순서로 (사진 → tkwls)
pub fn stream(s: &str) -> String {
    s.chars().map(keys_of).collect()
}

/// 첫소리의 키 (한글이 아니면 그 글자)
pub fn first_keys(c: char) -> String {
    parts(c).map_or_else(|| keys_of(c), |(l, ..)| keys_of(LEADS[l]))
}

/// 자음만 친 것인가 (첫소리로 찾기)
pub fn is_initials(s: &str) -> bool {
    !s.trim().is_empty() && s.chars().all(|c| c == ' ' || ('ㄱ'..='ㅎ').contains(&c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streams() {
        assert_eq!(stream("사진"), "tkwls");
        assert_eq!(stream("샂"), "tkw");
        assert_eq!(stream("ㄳ 값"), "rtrkqt");
        assert_eq!(stream("Foot 창"), "footckd");
        assert_eq!(first_keys('꽃'), "r");
        assert!(is_initials("ㅅㅈ ㄳ") && !is_initials("ㅅ진") && !is_initials(" ") && !is_initials("ㅏ"));
    }
}
