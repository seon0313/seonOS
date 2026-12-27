use seon_ipc::Curtain;
use smithay::{
    backend::input::{
        AbsolutePositionEvent, Axis, ButtonState, Event, InputBackend, InputEvent, KeyState, KeyboardKeyEvent,
        PointerAxisEvent, PointerButtonEvent, PointerMotionEvent,
    },
    input::{
        keyboard::FilterResult,
        pointer::{AxisFrame, ButtonEvent, MotionEvent},
    },
    desktop::Window,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Logical, Point, SERIAL_COUNTER},
};

use crate::{
    decorations::Hit,
    keybinds::{self, Action},
    login::Place,
    Seon,
};

/// 마우스 아래에 있는 것: 타이틀바(컴포지터가 받는다) 또는 앱 표면과 그 위치
type Under = (Option<(Window, Hit)>, Option<(WlSurface, Point<f64, Logical>)>);

impl Seon {
    pub fn process_input_event<I: InputBackend>(&mut self, event: InputEvent<I>) {
        match event {
            InputEvent::Keyboard { event } => self.on_key::<I>(event),
            InputEvent::PointerMotionAbsolute { event } => {
                let Some(output) = self.space.outputs().next() else { return };
                let geo = self.space.output_geometry(output).unwrap();
                let pos = event.position_transformed(geo.size) + geo.loc.to_f64();
                self.pointer_moved(pos, event.time_msec());
            }
            // 실제 마우스와 터치패드는 움직인 만큼만 알려준다
            InputEvent::PointerMotion { event } => {
                let Some(geo) = self.space.outputs().next().and_then(|o| self.space.output_geometry(o)) else { return };
                let size = geo.size.to_f64();
                let at = self.seat.get_pointer().unwrap().current_location() + event.delta();
                let pos = Point::from((at.x.clamp(0.0, size.w - 1.0), at.y.clamp(0.0, size.h - 1.0)));
                self.pointer_moved(pos, event.time_msec());
            }
            InputEvent::PointerButton { event } => {
                if self.curtain != Curtain::None {
                    self.wake(event.state() == ButtonState::Pressed);
                    return;
                }
                // 나간 줄 알았는데 아직 안에 있었다
                if self.pointer_outside {
                    let pos = self.seat.get_pointer().unwrap().current_location();
                    self.pointer_moved(pos, event.time_msec());
                }
                let serial = SERIAL_COUNTER.next_serial();
                let pointer = self.seat.get_pointer().unwrap();
                if event.state() == ButtonState::Released && std::mem::take(&mut self.swallow_release) {
                    return;
                }
                // 메뉴나 제어센터의 바깥을 누르면 닫기만 한다
                if event.state() == ButtonState::Pressed && self.covered_by_popup(pointer.current_location()) {
                    self.swallow_release = true;
                    self.dismiss_popup();
                    return;
                }
                if event.state() == ButtonState::Pressed {
                    self.finish_composing();
                }
                self.redraw(); // 포커스가 바뀌면 타이틀바 색도 바뀐다
                // 클릭하면 그 아래 표면에 포커스 (wm 모듈의 정책)
                if event.state() == ButtonState::Pressed && !pointer.is_grabbed() {
                    let pos = pointer.current_location();
                    if !self.titlebar_press(pos, event.button_code(), serial) {
                        self.focus_at(pos, serial);
                    }
                }
                pointer.button(self, &ButtonEvent { button: event.button_code(), state: event.state(), serial, time: event.time_msec() });
                pointer.frame(self);
            }
            InputEvent::PointerAxis { event } => {
                let mut frame = AxisFrame::new(event.time_msec()).source(event.source());
                for axis in [Axis::Horizontal, Axis::Vertical] {
                    let v120 = event.amount_v120(axis);
                    let amount = event.amount(axis).unwrap_or_else(|| v120.unwrap_or(0.0) * 15.0 / 120.0);
                    if amount != 0.0 {
                        frame = frame.value(axis, amount);
                        if let Some(d) = v120 {
                            frame = frame.v120(axis, d as i32);
                        }
                    }
                }
                let pointer = self.seat.get_pointer().unwrap();
                pointer.axis(self, frame);
                pointer.frame(self);
            }
            _ => {}
        }
    }

    /// 끝나는 화면은 아무것도 받지 않는다. 잠자기만 누르면 되돌아온다
    fn wake(&mut self, pressed: bool) {
        if pressed && self.curtain == Curtain::Sleep {
            self.set_curtain(Curtain::None);
        }
    }

    fn under_pointer(&self, pos: Point<f64, Logical>) -> Under {
        // 메뉴나 제어센터가 열려 있으면 그 아래 것들은 반응하지 않는다
        if self.curtain != Curtain::None || self.covered_by_popup(pos) {
            return (None, None);
        }
        let hover = self.titlebar_at(pos);
        let under = if hover.is_some() { None } else { self.surface_under(pos) };
        (hover, under)
    }

    fn pointer_moved(&mut self, pos: Point<f64, Logical>, time: u32) {
        self.pointer_outside = false;
        self.cursor.seen = true;
        self.redraw_pointer();
        let (hover, under) = self.under_pointer(pos);
        self.set_deco_hover(hover);
        let pointer = self.seat.get_pointer().unwrap();
        pointer.motion(self, under, &MotionEvent { location: pos, serial: SERIAL_COUNTER.next_serial(), time });
        pointer.frame(self);
    }

    /// 마우스는 가만히 있는데 그 아래가 바뀌었으면 새로 알린다 (창이 열리거나 닫히면 포인터 모양도 따라간다)
    pub fn recheck_pointer(&mut self) {
        let pointer = self.seat.get_pointer().unwrap();
        if !self.scene_dirty || !self.cursor.seen || self.pointer_outside || pointer.is_grabbed() {
            return;
        }
        let pos = pointer.current_location();
        let (hover, under) = self.under_pointer(pos);
        if hover != self.deco_hover || under.map(|(s, _)| s) != pointer.current_focus() {
            self.pointer_moved(pos, self.start_time.elapsed().as_millis() as u32);
        }
    }

    /// 마우스가 컴포지터 창 밖으로 나감
    pub fn pointer_left(&mut self) {
        let pointer = self.seat.get_pointer().unwrap();
        if pointer.is_grabbed() {
            return;
        }
        self.pointer_outside = true;
        self.set_deco_hover(None);
        let time = self.start_time.elapsed().as_millis() as u32;
        let location = pointer.current_location();
        // 짐작이 틀려 아직 안에 있을 수도 있으니 포인터 모양은 그대로 둔다
        let image = self.cursor.image.clone();
        pointer.motion(self, None, &MotionEvent { location, serial: SERIAL_COUNTER.next_serial(), time });
        pointer.frame(self);
        self.set_cursor(image);
    }

    fn set_deco_hover(&mut self, hover: Option<(Window, Hit)>) {
        if self.deco_hover != hover {
            self.deco_hover = hover;
            self.redraw();
        }
    }

    fn on_key<I: InputBackend>(&mut self, event: I::KeyboardKeyEvent) {
        let keyboard = self.seat.get_keyboard().unwrap();
        let pressed = event.state() == KeyState::Pressed;
        let covered = self.curtain != Curtain::None;
        // 확인 창이나 로그인 화면이 떠 있으면 단축키는 듣지 않는다
        let asking = self.ask().is_some() || !self.login.desktop;
        // 로그인 화면은 끝낼 수 없다
        let may_quit = !matches!(self.login.place, Place::Greeter(_));
        self.wake(pressed);

        // 단축키면 가로채고(Intercept), 아니면 포커스된 앱으로 전달(Forward)
        let action = keyboard.input(
            self,
            event.key_code(),
            event.state(),
            SERIAL_COUNTER.next_serial(),
            event.time_msec(),
            |_, mods, key| match keybinds::lookup(mods, key.modified_sym()) {
                // 다른 화면으로 옮겨 가기는 무엇이 떠 있든 듣는다
                Some(action @ Action::Terminal(_)) => FilterResult::Intercept(pressed.then_some(action)),
                // 바로 끝내기는 언제나 듣는다
                Some(action) if (covered || asking) && !(may_quit && matches!(action, Action::Quit)) => FilterResult::Intercept(None),
                None if covered => FilterResult::Intercept(None),
                Some(action) if pressed => FilterResult::Intercept(Some(action)),
                Some(_) => FilterResult::Intercept(None),
                None => FilterResult::Forward,
            },
        );

        let action = action.flatten();
        if action.is_some() {
            self.redraw();
        }
        match action {
            Some(Action::Spawn(cmd)) => self.spawn(cmd),
            Some(Action::Launcher) => self.set_launcher(!self.launcher),
            Some(Action::CloseWindow) => self.close_focused(),
            Some(Action::Minimize) => {
                if let Some(w) = self.focused_window() {
                    self.minimize(&w);
                }
            }
            Some(Action::Maximize) => {
                if let Some(w) = self.focused_window() {
                    self.toggle_maximize(&w);
                }
            }
            Some(Action::Restore) => self.restore_minimized(),
            Some(Action::LogOut) => self.ask_log_out(),
            Some(Action::Terminal(n)) => self.switch_terminal = Some(n),
            Some(Action::Quit) => self.loop_signal.stop(),
            None => {}
        }
    }
}
