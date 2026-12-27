//! 찾기: 글자를 두벌식으로 누른 키 순서로 바꿔서 앞부분이 맞는지 본다.
//!
//! `사진` 은 `tkwls`, 치는 도중의 `샂` 은 `tkw` → 조합 중인 받침이 다음 글자로 넘어가도 끊기지 않는다.
//! 한영 전환을 잊고 친 것(`tkwls`, `ㅅㄷ그`)도 같은 방법으로 맞는다. 자음만 치면 첫소리로 찾는다.

use seon_hangul::{first_keys, is_initials, keys_of, stream};

/// 찾을 수 있는 것
pub trait Named {
    fn name(&self) -> &str;
    /// 영어 이름, 열쇠말 (소문자). 첫 번째는 영어 이름 전체
    fn words(&self) -> &[String];
    /// 많이 쓴 것이 위로
    fn uses(&self) -> u32;
}

impl Named for seon_apps::Item {
    fn name(&self) -> &str {
        &self.name
    }
    fn words(&self) -> &[String] {
        &self.words
    }
    fn uses(&self) -> u32 {
        self.uses
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    pub item: usize,
    /// 이름에서 맞은 글자들 (몇 번째 글자부터 몇 번째 앞까지)
    pub from: usize,
    pub to: usize,
}

/// 어디에 맞았나 (작을수록 위)
const START: u8 = 0;
const WORD: u8 = 1;
const MIDDLE: u8 = 2;
const OTHER: u8 = 3;

type Match = (u8, usize, usize);

fn find(name: &str, words: &[String], q: &str) -> Option<Match> {
    let qk = stream(q);
    if qk.is_empty() {
        return None;
    }
    // 키 하나로는 낱말 앞만 (너무 많이 걸리지 않게)
    let one = qk.len() < 2;
    let chars: Vec<char> = name.chars().collect();
    let starts: Vec<usize> = (0..chars.len()).filter(|&i| !chars[i].is_whitespace()).collect();
    let head = |i: usize| i == 0 || !chars[i - 1].is_alphanumeric();
    let place = |i: usize| if i == 0 { START } else if head(i) { WORD } else { MIDDLE };

    if is_initials(q) {
        let first: Vec<String> = starts.iter().map(|&i| first_keys(chars[i])).collect();
        for k in 0..first.len() {
            if !head(starts[k]) && one {
                continue;
            }
            if let Some(n) = covers(&first[k..], &qk) {
                return Some((place(starts[k]), starts[k], starts[k + n - 1] + 1));
            }
        }
        // 낱말의 첫소리만 이어서 (ㅌㅍ → 텍스트 편집기)
        let words: String = starts.iter().zip(&first).filter(|(&i, _)| head(i)).map(|(_, f)| f.as_str()).collect();
        return (!one && words.starts_with(&qk)).then_some((WORD, 0, 0));
    }

    let keys: Vec<String> = chars.iter().map(|&c| keys_of(c)).collect();
    let typed = starts.iter().filter(|&&i| head(i) || !one).find_map(|&i| Some((place(i), i, i + covers(&keys[i..], &qk)?)));
    // 영어 이름과 열쇠말: 영문으로 쳤거나, 한글을 켠 채로 영어를 쳤거나 (ㅅㄷ그 → ter)
    let mistyped = || words.iter().any(|w| !one && (w.starts_with(&qk) || stream(w).starts_with(&qk))).then_some(OTHER);
    let english = if q.is_ascii() {
        let q = q.trim().to_lowercase();
        words.iter().position(|w| w.starts_with(&q)).map(|w| if w == 0 { START } else { WORD }).or_else(mistyped)
    } else {
        mistyped()
    };
    match (typed, english) {
        (Some(t), Some(e)) if e < t.0 => Some((e, 0, 0)),
        (Some(t), _) => Some(t),
        (None, e) => e.map(|e| (e, 0, 0)),
    }
}

/// 글자들의 키를 이어 붙인 것이 q 로 시작하면, q 가 걸친 글자 수
fn covers(keys: &[String], q: &str) -> Option<usize> {
    let mut left = q;
    for (n, k) in keys.iter().enumerate() {
        if left.len() <= k.len() {
            return k.starts_with(left).then_some(n + 1);
        }
        left = left.strip_prefix(k.as_str())?;
    }
    None
}

/// 맞는 것들을 좋은 순서로. items 는 이미 가나다순이라 점수와 쓴 횟수가 같으면 그 순서 그대로
pub fn search<T: Named>(items: &[T], q: &str) -> Vec<Hit> {
    let mut hits: Vec<(Match, usize)> = items.iter().enumerate().filter_map(|(i, a)| Some((find(a.name(), a.words(), q)?, i))).collect();
    hits.sort_by_key(|((score, ..), i)| (*score, std::cmp::Reverse(items[*i].uses())));
    hits.into_iter().map(|((_, from, to), item)| Hit { item, from, to }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct App(&'static str, Vec<String>, u32);
    impl Named for App {
        fn name(&self) -> &str {
            self.0
        }
        fn words(&self) -> &[String] {
            &self.1
        }
        fn uses(&self) -> u32 {
            self.2
        }
    }

    fn apps() -> Vec<App> {
        [
            ("브라우저", "browser web firefox", 9),
            ("사진", "photos pictures", 3),
            ("설정", "settings 배경", 7),
            ("소프트웨어", "software store", 0),
            ("시계", "clock clocks", 0),
            ("시스템 모니터", "system monitor", 0),
            ("터미널", "terminal", 9),
            ("텍스트 편집기", "text editor", 2),
            ("파일", "files", 5),
            ("Firefox", "firefox", 1),
        ]
        .map(|(n, w, u)| App(n, w.split(' ').map(Into::into).collect(), u))
        .into()
    }

    fn names(q: &str) -> Vec<&'static str> {
        let a = apps();
        search(&a, q).iter().map(|h| a[h.item].0).collect()
    }

    #[test]
    fn finds_while_composing() {
        for q in ["사", "샂", "사지", "사진", "tkwls", "tkw", "ㅅㅈ"] {
            assert_eq!(names(q).first(), Some(if q == "ㅅㅈ" { &"설정" } else { &"사진" }), "{q}");
        }
        assert_eq!(names("ㅅ"), ["설정", "사진", "소프트웨어", "시계", "시스템 모니터"]);
        assert_eq!(names("ㅅㅈ"), ["설정", "사진"]);
        assert_eq!(names("ㅌㅍ"), ["텍스트 편집기"]);
        assert_eq!(names("모니"), ["시스템 모니터"]);
        assert_eq!(names("ㄳ"), Vec::<&str>::new());
    }

    #[test]
    fn finds_english_and_mistakes() {
        assert_eq!(names("ter"), ["터미널"]);
        assert_eq!(names("ㅅㄷ그"), ["터미널"]);
        assert_eq!(names("fire"), ["Firefox", "브라우저"]);
        assert_eq!(names("략ㄷ"), ["Firefox", "브라우저"]); // fire 를 한글로
        assert_eq!(names("vkdlf"), ["파일"]);
        assert_eq!(names("배경"), ["설정"]);
        assert_eq!(names("qorud"), ["설정"]);
        assert!(names("리모컨").is_empty());
    }

    #[test]
    fn marks_matched_letters() {
        let a = apps();
        let at = |q: &str| search(&a, q).first().map(|h| (h.from, h.to));
        assert_eq!(at("샂"), Some((0, 2)));
        assert_eq!(at("모"), Some((4, 5)));
        assert_eq!(at("ㅍㅈ"), Some((4, 6)));
        assert_eq!(at("Fir"), Some((0, 3)));
        assert_eq!(at("ter"), Some((0, 0)));
    }
}
