//! SVG 아이콘. iced 의 svg 위젯은 resvg 결과(premultiplied)에 알파를 한 번 더 곱해서
//! 반투명한 선(꺼진 막대, 테두리 등)이 어둡게 나온다. 그래서 여기서 직접 그려 보통 알파로 바꿔 넘긴다.
//! 같은 SVG 는 한 번만 그린다 (캐시).

use std::cell::RefCell;
use std::collections::HashMap;

use iced::widget::image::{Handle, Image};
use resvg::{tiny_skia, usvg};

/// 크게 그려서 줄여 보여준다 (HiDPI 에서도 선명하게)
const OVERSAMPLE: f32 = 3.0;

thread_local! {
    static CACHE: RefCell<HashMap<(String, u32, u32), Handle>> = RefCell::new(HashMap::new());
}

/// SVG 소스 → 아이콘 (논리 크기 w × h)
pub fn icon(source: &str, w: f32, h: f32) -> Image<Handle> {
    let (pw, ph) = ((w * OVERSAMPLE).round() as u32, (h * OVERSAMPLE).round() as u32);
    let key = (source.to_owned(), pw, ph);
    let handle = CACHE.with(|c| c.borrow_mut().entry(key).or_insert_with(|| rasterize(source, pw, ph)).clone());
    Image::new(handle).width(w).height(h)
}

fn rasterize(source: &str, w: u32, h: u32) -> Handle {
    let mut pixmap = tiny_skia::Pixmap::new(w.max(1), h.max(1)).unwrap();
    if let Ok(tree) = usvg::Tree::from_str(source, &usvg::Options::default()) {
        let size = tree.size();
        resvg::render(&tree, tiny_skia::Transform::from_scale(w as f32 / size.width(), h as f32 / size.height()), &mut pixmap.as_mut());
    }
    // premultiplied → 보통 알파
    let rgba = pixmap.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    });
    Handle::from_rgba(w.max(1), h.max(1), rgba.collect::<Vec<u8>>())
}
