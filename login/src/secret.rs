//! 비밀번호를 담는 그릇. 로그(Debug)에는 가려지고, 버릴 때 메모리를 지운다.

use std::fmt;

#[derive(Clone, Default, PartialEq)]
pub struct Secret(String);

impl Secret {
    pub fn new(text: String) -> Self {
        Self(text)
    }

    /// 확인하거나 넘겨줄 때만
    pub fn reveal(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("(비밀번호)")
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        // Safety: 0 은 올바른 UTF-8
        wipe(unsafe { self.0.as_bytes_mut() });
    }
}

/// 컴파일러가 "안 쓰는 값"이라며 빼 버리지 않게 하나씩 지운다
pub fn wipe(bytes: &mut [u8]) {
    for b in bytes {
        unsafe { std::ptr::write_volatile(b, 0) };
    }
}

#[test]
fn never_printed() {
    let s = Secret::new("hunter2".into());
    assert!(!format!("{s:?}").contains("hunter2"));
}
