//! 키 하나를 눌렀을 때 무엇을 할지 정한다. 키 번호는 자판 배열과 상관없는 자리 번호(evdev)라서
//! 영문 배열을 바꿔도 두벌식 자리는 그대로다.

use std::collections::HashSet;

use seon_hangul::{jamo, Composer};

const BACKSPACE: u32 = 14;
const SPACE: u32 = 57;
const RIGHT_ALT: u32 = 100;
const HANGUL: u32 = 122;
/// Shift, Ctrl, CapsLock … 만 누른 것은 조합을 끊지 않는다
const MODIFIERS: [u32; 9] = [42, 54, 29, 97, 56, 125, 126, 58, 69];

const SHIFT: u32 = 1;
const ALT: u32 = 8;
/// 이것과 함께 누르면 단축키: Ctrl, Alt, Super
const SHORTCUT: u32 = 4 | ALT | 64;

const ROWS: [(u32, &str); 3] = [(16, "qwertyuiop"), (30, "asdfghjkl"), (44, "zxcvbnm")];

#[derive(Default)]
pub struct Typing {
    pub hangul: bool,
    /// 비밀번호 칸: 늘 영문
    pub secret: bool,
    composer: Composer,
    modifiers: u32,
    /// 누르고 있는 오른쪽 Alt (한/영으로 썼으므로 앱에는 Alt 가 아닌 것으로)
    right_alt: bool,
    /// 앱에 넘기지 않은 키: 떼는 것도 넘기지 않는다
    taken: HashSet<u32>,
}

#[derive(Debug, PartialEq)]
pub enum Reply {
    /// 조합이 바뀜 (이제 정해진 글자). 누르고 있으면 되풀이한다
    Text(Option<char>),
    /// 조합하던 것을 정하고, 키는 앱으로
    Pass(Option<char>),
    /// 조합하던 것을 정하고, 키는 삼킨다
    Taken(Option<char>),
}

fn letter(key: u32, shift: bool) -> Option<char> {
    let c = ROWS.iter().find_map(|(first, row)| row.chars().nth(key.checked_sub(*first)? as usize))?;
    Some(if shift { c.to_ascii_uppercase() } else { c })
}

impl Typing {
    pub fn preedit(&self) -> Option<char> {
        self.composer.preedit()
    }

    /// 다른 입력 칸으로 옮겨 감
    pub fn reset(&mut self) {
        self.composer.flush();
    }

    /// 앱에 알릴 값을 돌려준다
    pub fn modifiers(&mut self, depressed: u32) -> u32 {
        self.modifiers = if self.right_alt { depressed & !ALT } else { depressed };
        self.modifiers
    }

    /// 뗀 키를 앱에 알리지 말아야 하면 true
    pub fn released(&mut self, key: u32) -> bool {
        self.right_alt &= key != RIGHT_ALT;
        self.taken.remove(&key)
    }

    pub fn pressed(&mut self, key: u32) -> Reply {
        let reply = self.decide(key);
        if matches!(reply, Reply::Pass(_)) {
            self.taken.remove(&key);
        } else {
            self.taken.insert(key);
        }
        reply
    }

    fn decide(&mut self, key: u32) -> Reply {
        let (shift, shortcut) = (self.modifiers & SHIFT != 0, self.modifiers & SHORTCUT != 0);
        if !shortcut && (key == HANGUL || key == RIGHT_ALT || (key == SPACE && shift)) {
            self.right_alt |= key == RIGHT_ALT;
            self.hangul = !self.hangul;
            return Reply::Taken(self.composer.flush());
        }
        if MODIFIERS.contains(&key) {
            return Reply::Pass(None);
        }
        if self.hangul && !self.secret && !shortcut {
            if key == BACKSPACE && self.composer.backspace() {
                return Reply::Text(None);
            }
            if let Some(j) = letter(key, shift).and_then(jamo) {
                return Reply::Text(self.composer.push(j));
            }
        }
        Reply::Pass(self.composer.flush())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(c: char) -> u32 {
        (1..60).find(|&k| letter(k, false) == Some(c)).unwrap()
    }

    #[test]
    fn composes_only_in_hangul() {
        let mut t = Typing::default();
        assert_eq!(t.pressed(key('r')), Reply::Pass(None));
        assert!(!t.released(key('r')));
        assert_eq!(t.pressed(HANGUL), Reply::Taken(None));
        assert!(t.released(HANGUL));
        assert_eq!(t.pressed(key('r')), Reply::Text(None));
        assert_eq!(t.preedit(), Some('ㄱ'));
        assert!(t.released(key('r')));
        t.pressed(key('k'));
        // 지우기: 조합 중인 것부터, 다 지우면 앱으로
        assert_eq!(t.pressed(BACKSPACE), Reply::Text(None));
        assert_eq!(t.pressed(BACKSPACE), Reply::Text(None));
        assert_eq!(t.pressed(BACKSPACE), Reply::Pass(None));
        assert!(!t.released(BACKSPACE));
    }

    #[test]
    fn other_keys_finish_the_syllable() {
        let mut t = Typing { hangul: true, ..Default::default() };
        t.pressed(key('r'));
        t.pressed(key('k'));
        assert_eq!(t.pressed(28), Reply::Pass(Some('가'))); // Enter
        // Shift 만 누른 것은 조합을 끊지 않는다
        t.pressed(key('r'));
        assert_eq!(t.pressed(42), Reply::Pass(None));
        t.modifiers(SHIFT);
        assert_eq!(t.pressed(key('p')), Reply::Text(None));
        assert_eq!(t.preedit(), Some('계'));
        // Shift+Space: 정하고 영문으로
        assert_eq!(t.pressed(SPACE), Reply::Taken(Some('계')));
        assert!(!t.hangul);
        // 단축키는 그대로
        t.hangul = true;
        t.modifiers(4);
        assert_eq!(t.pressed(key('c')), Reply::Pass(None));
    }

    #[test]
    fn right_alt_is_not_alt() {
        let mut t = Typing::default();
        assert_eq!(t.pressed(RIGHT_ALT), Reply::Taken(None));
        assert_eq!(t.modifiers(ALT), 0);
        assert_eq!(t.pressed(key('r')), Reply::Text(None));
        assert!(t.released(RIGHT_ALT));
        assert_eq!(t.modifiers(0), 0);
        assert_eq!(t.modifiers(ALT), ALT);
    }

    #[test]
    fn passwords_stay_in_english() {
        let mut t = Typing { hangul: true, secret: true, ..Default::default() };
        assert_eq!(t.pressed(key('r')), Reply::Pass(None));
    }
}
