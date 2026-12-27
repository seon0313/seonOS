//! 바탕화면 그림 (seon-wallpapers). 화면 비율에 맞게 가운데를 잘라, 화면 픽셀 크기로 줄여서 텍스처로 올린다.
//!
//! - JPEG 풀기와 줄이기는 따로 도는 스레드에서 → 그동안 화면은 지금 배경 그대로 움직인다
//! - 지금 배경의 밝은·어두운 짝을 둘 다 올려 둬서 색 모드는 바로 바뀐다
//! - 바뀔 때는 새 그림이 위에서 0.42초 동안 나타난다. 도중에 또 바꾸면 쌓인 순서에서 이어진다 (`Stack`)

use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use seon_anim::{preset, Animation, Preset};
use seon_config::{Mode, Wallpaper as Picture};
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            element::{texture::TextureRenderElement, Id, Kind},
            gles::{GlesRenderer, GlesTexture},
            ImportMem, Renderer,
        },
    },
    utils::{Logical, Physical, Point, Rectangle, Size, Transform},
};

/// 배경이 바뀔 때 겹쳐 넘어가는 움직임 (셸의 색 모드도 같은 길이로 함께 바뀐다)
const CROSSFADE: Preset = preset::SCENE;

type Key = (Picture, Mode);
type Area = Size<i32, Physical>;

pub struct Wallpaper {
    loader: Loader,
    /// 마지막으로 부탁한 것
    asked: Option<(Key, Area)>,
    textures: Vec<Loaded>,
    stack: Stack,
}

struct Loaded {
    key: Key,
    area: Area,
    texture: GlesTexture,
    id: Id,
}

impl Wallpaper {
    /// 그림이 준비되면 `ready` 를 부른다 (다시 그리라고). 다른 스레드에서 불린다
    pub fn new(ready: impl Fn() + Send + 'static) -> Self {
        Self { loader: Loader::new(ready), asked: None, textures: vec![], stack: Stack::default() }
    }

    /// 매 프레임: 지금 설정에 맞춰 그림을 준비하고 겹침을 진행. 아직 움직이는 중이면 true
    pub fn update(&mut self, renderer: &mut GlesRenderer, picture: Picture, mode: Mode, area: Area, animate: bool, now: Instant) -> bool {
        let want = (picture, mode);
        for (key, area, pixels) in self.loader.take() {
            let size = (area.w, area.h).into();
            let Ok(texture) = renderer.import_memory(&pixels, Fourcc::Abgr8888, size, false) else { continue };
            self.textures.retain(|t| t.key != key);
            self.textures.push(Loaded { key, area, texture, id: Id::new() });
        }
        if self.asked != Some((want, area)) {
            self.asked = Some((want, area));
            // 지금 보일 것 먼저, 그다음 짝
            let pair = (picture, if mode == Mode::Dark { Mode::Light } else { Mode::Dark });
            let missing = |k: &Key| !self.textures.iter().any(|t| t.key == *k && t.area == area);
            self.loader.ask([want, pair].into_iter().filter(missing).map(|k| (k, area)).collect());
        }
        if self.textures.iter().any(|t| t.key == want) {
            self.stack.show(want, animate, now);
        }
        let moving = self.stack.settle(now);
        // 안 보이고, 짝도 아닌 그림은 내린다
        let stack = &self.stack;
        self.textures.retain(|t| t.key.0 == picture || stack.contains(t.key));
        moving
    }

    /// 그림이 준비됐고, 겹쳐 바뀌는 중도 아니다
    pub fn settled(&self, now: Instant) -> bool {
        self.asked.is_some_and(|(key, _)| self.stack.0.last().is_some_and(|(k, a)| *k == key && a.is_done(now)))
    }

    /// 앞 → 뒤 순서의 그림 조각
    pub fn elements(&self, renderer: &GlesRenderer, size: Size<i32, Logical>, now: Instant) -> Vec<TextureRenderElement<GlesTexture>> {
        let layers = self.stack.0.iter().rev().filter_map(|(key, alpha)| {
            let t = self.textures.iter().find(|t| t.key == *key)?;
            Some(TextureRenderElement::from_static_texture(
                t.id.clone(),
                renderer.context_id(),
                Point::from((0.0, 0.0)),
                t.texture.clone(),
                1,
                Transform::Normal,
                Some(alpha.value(now) as f32),
                // 그림 전체 (안 주면 화면의 논리 크기만큼만 잘라 써서 배율이 1 이 아닐 때 확대된다)
                Some(Rectangle::from_size((t.area.w as f64, t.area.h as f64).into())),
                Some(size),
                None,
                Kind::Unspecified,
            ))
        });
        layers.collect()
    }
}

/// 겹쳐 있는 그림들 (뒤 → 앞). 맨 뒤는 늘 불투명
#[derive(Default)]
struct Stack(Vec<(Key, Animation)>);

impl Stack {
    fn contains(&self, key: Key) -> bool {
        self.0.iter().any(|(k, _)| *k == key)
    }

    /// key 가 맨 앞에 보이게. 이미 쌓여 있으면 그 위에 있는 것들을 걷어낸다 (되돌리기)
    fn show(&mut self, key: Key, animate: bool, now: Instant) {
        if !animate || self.0.is_empty() {
            let shown = Animation { duration: Duration::ZERO, ..Animation::starting_at(1.0, 1.0, CROSSFADE, now) };
            self.0 = vec![(key, shown)];
            return;
        }
        let toward = |a: &mut Animation, to: f64| {
            if a.to != to {
                a.retarget(to, now);
            }
        };
        match self.0.iter().position(|(k, _)| *k == key) {
            Some(i) => {
                toward(&mut self.0[i].1, 1.0);
                self.0[i + 1..].iter_mut().for_each(|(_, a)| toward(a, 0.0));
            }
            None => self.0.push((key, Animation::starting_at(0.0, 1.0, CROSSFADE, now))),
        }
    }

    /// 다 사라진 것과 다 덮인 것을 뺀다. 아직 움직이는 게 있으면 true
    fn settle(&mut self, now: Instant) -> bool {
        self.0.retain(|(_, a)| !(a.to == 0.0 && a.is_done(now)));
        if let Some(top) = self.0.iter().rposition(|(_, a)| a.to == 1.0 && a.is_done(now)) {
            self.0.drain(..top);
        }
        self.0.iter().any(|(_, a)| !a.is_done(now))
    }
}

type Job = Vec<(Key, Area)>;
type Done = Arc<Mutex<Vec<(Key, Area, Vec<u8>)>>>;

/// 그림을 풀고 줄이는 스레드
struct Loader {
    jobs: mpsc::Sender<Job>,
    done: Done,
}

impl Loader {
    fn new(ready: impl Fn() + Send + 'static) -> Self {
        let (jobs, inbox) = mpsc::channel::<Job>();
        let done = Done::default();
        let out = done.clone();
        std::thread::spawn(move || {
            let mut next = inbox.recv().ok();
            while let Some(job) = next.take() {
                for (key, area) in job {
                    // 그 사이 새 부탁이 왔으면 (창 크기를 끄는 중 등) 낡은 것은 건너뛴다
                    if let Some(newer) = inbox.try_iter().last() {
                        next = Some(newer);
                        break;
                    }
                    if let Some(pixels) = load(key, area) {
                        out.lock().unwrap().push((key, area, pixels));
                        ready();
                    }
                }
                next = next.or_else(|| inbox.recv().ok());
            }
        });
        Self { jobs, done }
    }

    fn ask(&self, job: Job) {
        if !job.is_empty() {
            let _ = self.jobs.send(job);
        }
    }

    fn take(&self) -> Vec<(Key, Area, Vec<u8>)> {
        std::mem::take(&mut self.done.lock().unwrap())
    }
}

/// JPEG → 화면 크기 RGBA
fn load((picture, mode): Key, area: Area) -> Option<Vec<u8>> {
    let image = image::load_from_memory_with_format(picture.image(mode == Mode::Dark), image::ImageFormat::Jpeg);
    let image = image.map_err(|e| tracing::warn!("바탕화면을 못 읽음: {e}")).ok()?.into_rgb8();
    let (w, h) = (image.width() as usize, image.height() as usize);
    Some(cover(image.as_raw(), (w, h), (area.w.max(1) as usize, area.h.max(1) as usize)))
}

/// 비율을 지키며 화면을 꽉 채우게 (CSS object-fit: cover, 가운데) 크기를 바꾼다.
/// 줄이는 동안은 실수로 계산하고 마지막에 디더를 넣어 8비트로 → 부드러운 색에 띠가 생기지 않는다
fn cover(src: &[u8], (sw, sh): (usize, usize), (dw, dh): (usize, usize)) -> Vec<u8> {
    let ratio = (sw as f64 / dw as f64).min(sh as f64 / dh as f64);
    let xs = weights(sw, dw, ratio);
    let ys = weights(sh, dh, ratio);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);

    // 가로
    let mut wide = vec![0f32; dw * sh * 3];
    let rows = sh.div_ceil(threads);
    std::thread::scope(|s| {
        for (part, chunk) in wide.chunks_mut(rows * dw * 3).enumerate() {
            let xs = &xs;
            s.spawn(move || {
                for (y, out) in chunk.chunks_mut(dw * 3).enumerate() {
                    let line = &src[(part * rows + y) * sw * 3..][..sw * 3];
                    for ((first, w), px) in xs.iter().zip(out.chunks_mut(3)) {
                        for (k, w) in w.iter().enumerate() {
                            let p = &line[(first + k) * 3..][..3];
                            px[0] += p[0] as f32 * w;
                            px[1] += p[1] as f32 * w;
                            px[2] += p[2] as f32 * w;
                        }
                    }
                }
            });
        }
    });
    // 세로
    let mut out = vec![255u8; dw * dh * 4];
    let rows = dh.div_ceil(threads);
    std::thread::scope(|s| {
        for (part, chunk) in out.chunks_mut(rows * dw * 4).enumerate() {
            let (ys, wide) = (&ys, &wide);
            s.spawn(move || {
                let mut sum = vec![0f32; dw * 3];
                for (row, out) in chunk.chunks_mut(dw * 4).enumerate() {
                    let y = part * rows + row;
                    sum.fill(0.0);
                    let (first, w) = &ys[y];
                    for (k, w) in w.iter().enumerate() {
                        for (s, v) in sum.iter_mut().zip(&wide[(first + k) * dw * 3..][..dw * 3]) {
                            *s += v * w;
                        }
                    }
                    for (x, (px, c)) in out.chunks_mut(4).zip(sum.chunks(3)).enumerate() {
                        for i in 0..3 {
                            px[i] = (c[i] + noise(x, y, i) * 0.998 + 0.001).clamp(0.0, 255.0) as u8;
                        }
                    }
                }
            });
        }
    });
    out
}

/// 0..1 디더 (interleaved gradient noise, 색마다 다른 자리)
fn noise(x: usize, y: usize, channel: usize) -> f32 {
    let (x, y) = (x as f32 + channel as f32 * 47.0, y as f32 + channel as f32 * 17.0);
    (52.982_918 * (0.067_110_56 * x + 0.005_837_15 * y).fract()).fract()
}

/// 새 칸마다 (원래 칸 시작, 가중치들). Catmull-Rom, 줄일 때는 그만큼 넓게
fn weights(src: usize, dst: usize, ratio: f64) -> Vec<(usize, Vec<f32>)> {
    let spread = ratio.max(1.0);
    let start = (src as f64 - dst as f64 * ratio) / 2.0;
    let kernel = |x: f64| match x.abs() {
        x if x < 1.0 => 1.5 * x.powi(3) - 2.5 * x.powi(2) + 1.0,
        x if x < 2.0 => -0.5 * x.powi(3) + 2.5 * x.powi(2) - 4.0 * x + 2.0,
        _ => 0.0,
    };
    let one = |i: usize| {
        let center = start + (i as f64 + 0.5) * ratio - 0.5;
        let first = ((center - 2.0 * spread).ceil().max(0.0) as usize).min(src - 1);
        let last = ((center + 2.0 * spread).floor().max(0.0) as usize).clamp(first, src - 1);
        let w: Vec<f64> = (first..=last).map(|k| kernel((k as f64 - center) / spread)).collect();
        let total: f64 = w.iter().sum();
        (first, w.iter().map(|v| (v / total) as f32).collect())
    };
    (0..dst).map(one).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Key = (Picture::Flute, Mode::Dark);
    const B: Key = (Picture::Flute, Mode::Light);
    const C: Key = (Picture::Sea, Mode::Light);

    fn alphas(s: &Stack, now: Instant) -> Vec<(Key, f64)> {
        s.0.iter().map(|(k, a)| (*k, a.value(now))).collect()
    }

    #[test]
    fn reversing_midway_does_not_jump() {
        let t0 = Instant::now();
        let ms = |n| t0 + Duration::from_millis(n);
        let mut s = Stack::default();
        s.show(A, true, t0);
        assert!(!s.settle(t0));
        s.show(B, true, t0);
        let before = alphas(&s, ms(200))[1].1;
        assert!(before > 0.3 && before < 0.9);
        // 도중에 되돌리면 B 가 지금 값에서 옅어진다
        s.show(A, true, ms(200));
        assert_eq!(alphas(&s, ms(200)), vec![(A, 1.0), (B, before)]);
        // 셋째 그림은 그 위에서 0 부터
        s.show(C, true, ms(210));
        assert_eq!(alphas(&s, ms(210))[2], (C, 0.0));
        assert!(s.settle(ms(300)));
        assert!(!s.settle(ms(700)));
        assert_eq!(alphas(&s, ms(700)), vec![(C, 1.0)]);
    }

    #[test]
    fn no_animation_is_instant() {
        let now = Instant::now();
        let mut s = Stack::default();
        s.show(A, true, now);
        s.show(B, false, now);
        assert_eq!(alphas(&s, now), vec![(B, 1.0)]);
        assert!(!s.settle(now));
    }

    #[test]
    fn cover_keeps_flat_color_and_crops_center() {
        // 왼쪽 반 검정, 오른쪽 반 흰색인 그림을 세로로 긴 화면에: 가운데 경계가 가운데에 남는다
        let (w, h) = (64, 40);
        let src: Vec<u8> = (0..w * h).flat_map(|i| [if i % w < w / 2 { 0 } else { 255 }; 3]).collect();
        let out = cover(&src, (w, h), (20, 40));
        assert_eq!(out.len(), 20 * 40 * 4);
        let row: Vec<u8> = out[20 * 4 * 5..20 * 4 * 6].chunks(4).map(|p| p[0]).collect();
        assert!(row[..8].iter().all(|&v| v < 12) && row[12..].iter().all(|&v| v > 243));
        let gray = cover(&[100; 30 * 20 * 3], (30, 20), (7, 5));
        assert!(gray.chunks(4).all(|p| p == [100, 100, 100, 255]));
    }
}
