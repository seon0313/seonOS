//! seonOS 바탕화면 그림. 한 벌 = 같은 모양의 밝은·어두운 짝 + 설정에서 고를 때 보이는 미리보기.
//!
//! 새 배경 추가 = `images/` 에 `이름-light.jpg`, `이름-dark.jpg`(3840×2400), 그것을 800×500 으로 줄인
//! `이름-light-small.jpg`, `이름-dark-small.jpg`, 그리고 `이름-thumb.jpg` 를 넣고
//! 아래 `wallpapers!` 에 한 줄. 설정 파일에는 id("flute" 등)로 저장된다.

macro_rules! wallpapers {
    ($($(#[$m:meta])* $variant:ident = $id:literal, $name:literal;)*) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
        pub enum Wallpaper { $($(#[$m])* $variant,)* }

        impl Wallpaper {
            pub const ALL: &'static [Wallpaper] = &[$(Wallpaper::$variant,)*];

            /// 설정 파일에 쓰는 이름
            pub fn id(self) -> &'static str {
                match self { $(Self::$variant => $id,)* }
            }
            /// 설정 화면에 보이는 이름
            pub fn name(self) -> &'static str {
                match self { $(Self::$variant => $name,)* }
            }
            /// JPEG 파일 내용 (3840×2400)
            pub fn image(self, dark: bool) -> &'static [u8] {
                match (self, dark) {
                    $((Self::$variant, false) => include_bytes!(concat!("../images/", $id, "-light.jpg")),
                      (Self::$variant, true) => include_bytes!(concat!("../images/", $id, "-dark.jpg")),)*
                }
            }
            /// 작은 그림 JPEG (800×500)
            pub fn small(self, dark: bool) -> &'static [u8] {
                match (self, dark) {
                    $((Self::$variant, false) => include_bytes!(concat!("../images/", $id, "-light-small.jpg")),
                      (Self::$variant, true) => include_bytes!(concat!("../images/", $id, "-dark-small.jpg")),)*
                }
            }
            /// 미리보기 JPEG: 왼쪽 반은 밝은 그림, 오른쪽 반은 어두운 그림
            pub fn thumb(self) -> &'static [u8] {
                match self { $(Self::$variant => include_bytes!(concat!("../images/", $id, "-thumb.jpg")),)* }
            }
        }
    };
}

wallpapers! {
    #[default]
    Flute = "flute", "골유리";
    Leaves = "leaves", "잎";
    Sea = "sea", "수평선";
}

impl Wallpaper {
    /// 모르는 이름이면 기본 배경
    pub fn from_id(id: &str) -> Self {
        Self::ALL.iter().copied().find(|w| w.id() == id).unwrap_or_default()
    }
}

#[test]
fn ids() {
    for &w in Wallpaper::ALL {
        assert_eq!(Wallpaper::from_id(w.id()), w);
        assert!(w.image(true).starts_with(&[0xff, 0xd8]) && w.image(false).starts_with(&[0xff, 0xd8]));
    }
    assert_eq!(Wallpaper::from_id("없음"), Wallpaper::Flute);
}
