//! 두벌식 한글: 누른 키 ↔ 글자. 입력기(seon-ime)와 런처의 찾기가 함께 쓴다.
//!
//!   compose.rs - 키를 받아 글자를 조합하는 `Composer`
//!   keys.rs    - 글자를 누른 키 순서로 되돌리기 (사진 → tkwls), 첫소리

mod compose;
mod keys;

pub use compose::Composer;
pub use keys::{first_keys, is_initials, jamo, keys_of, stream};

/// 첫소리·가운뎃소리·끝소리 (유니코드 한글 음절의 순서)
pub(crate) const LEADS: [char; 19] = ['ㄱ', 'ㄲ', 'ㄴ', 'ㄷ', 'ㄸ', 'ㄹ', 'ㅁ', 'ㅂ', 'ㅃ', 'ㅅ', 'ㅆ', 'ㅇ', 'ㅈ', 'ㅉ', 'ㅊ', 'ㅋ', 'ㅌ', 'ㅍ', 'ㅎ'];
pub(crate) const VOWELS: [char; 21] =
    ['ㅏ', 'ㅐ', 'ㅑ', 'ㅒ', 'ㅓ', 'ㅔ', 'ㅕ', 'ㅖ', 'ㅗ', 'ㅘ', 'ㅙ', 'ㅚ', 'ㅛ', 'ㅜ', 'ㅝ', 'ㅞ', 'ㅟ', 'ㅠ', 'ㅡ', 'ㅢ', 'ㅣ'];
/// 0번은 끝소리 없음
pub(crate) const TAILS: [char; 28] = [
    '\0', 'ㄱ', 'ㄲ', 'ㄳ', 'ㄴ', 'ㄵ', 'ㄶ', 'ㄷ', 'ㄹ', 'ㄺ', 'ㄻ', 'ㄼ', 'ㄽ', 'ㄾ', 'ㄿ', 'ㅀ', 'ㅁ', 'ㅂ', 'ㅄ', 'ㅅ', 'ㅆ', 'ㅇ', 'ㅈ', 'ㅊ', 'ㅋ', 'ㅌ', 'ㅍ', 'ㅎ',
];
/// 두 번 눌러 만드는 겹모음과 겹받침 (끝소리의 ㄲ, ㅆ 은 한 번에 누른다)
pub(crate) const PAIRS: [(char, char, char); 18] = [
    ('ㅘ', 'ㅗ', 'ㅏ'),
    ('ㅙ', 'ㅗ', 'ㅐ'),
    ('ㅚ', 'ㅗ', 'ㅣ'),
    ('ㅝ', 'ㅜ', 'ㅓ'),
    ('ㅞ', 'ㅜ', 'ㅔ'),
    ('ㅟ', 'ㅜ', 'ㅣ'),
    ('ㅢ', 'ㅡ', 'ㅣ'),
    ('ㄳ', 'ㄱ', 'ㅅ'),
    ('ㄵ', 'ㄴ', 'ㅈ'),
    ('ㄶ', 'ㄴ', 'ㅎ'),
    ('ㄺ', 'ㄹ', 'ㄱ'),
    ('ㄻ', 'ㄹ', 'ㅁ'),
    ('ㄼ', 'ㄹ', 'ㅂ'),
    ('ㄽ', 'ㄹ', 'ㅅ'),
    ('ㄾ', 'ㄹ', 'ㅌ'),
    ('ㄿ', 'ㄹ', 'ㅍ'),
    ('ㅀ', 'ㄹ', 'ㅎ'),
    ('ㅄ', 'ㅂ', 'ㅅ'),
];

pub(crate) fn pair(a: char, b: char) -> Option<char> {
    PAIRS.iter().find(|p| (p.1, p.2) == (a, b)).map(|p| p.0)
}

pub(crate) fn split(c: char) -> Option<(char, char)> {
    PAIRS.iter().find(|p| p.0 == c).map(|p| (p.1, p.2))
}

/// 완성된 글자 → (첫소리, 가운뎃소리, 끝소리) 번호
pub(crate) fn parts(c: char) -> Option<(usize, usize, usize)> {
    let n = (c as usize).checked_sub(0xac00).filter(|n| *n < 11172)?;
    Some((n / 588, n % 588 / 28, n % 28))
}

pub(crate) fn syllable(lead: char, vowel: char, tail: Option<char>) -> char {
    let at = |set: &[char], c: char| set.iter().position(|&x| x == c).expect("jamo") as u32;
    let tail = tail.map_or(0, |t| at(&TAILS, t));
    char::from_u32(0xac00 + at(&LEADS, lead) * 588 + at(&VOWELS, vowel) * 28 + tail).unwrap()
}
