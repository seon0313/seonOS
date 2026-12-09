use smithay::{
    backend::input::{
        AbsolutePositionEvent, Axis, ButtonState, Event, InputBackend, InputEvent, KeyState, KeyboardKeyEvent,
        PointerAxisEvent, PointerButtonEvent,
    },
    input::{
        keyboard::FilterResult,
        pointer::{AxisFrame, ButtonEvent, MotionEvent},
    },
    utils::SERIAL_COUNTER,
};

use crate::{
    keybinds::{self, Action},
    Seon,
};

impl Seon {
    pub fn process_input_event<I: InputBackend>(&mut self, event: InputEvent<I>) {
        match event {
            InputEvent::Keyboard { event } => self.on_key::<I>(event),
            InputEvent::PointerMotionAbsolute { event } => {
                let Some(output) = self.space.outputs().next() else { return };
                let geo = self.space.output_geometry(output).unwrap();
                let pos = event.position_transformed(geo.size) + geo.loc.to_f64();
                // 타이틀바 위면 앱 대신 컴포지터가 마우스를 받는다
                self.deco_hover = self.titlebar_at(pos);
                let under = if self.deco_hover.is_some() { None } else { self.surface_under(pos) };
                let pointer = self.seat.get_pointer().unwrap();
                pointer.motion(self, under, &MotionEvent { location: pos, serial: SERIAL_COUNTER.next_serial(), time: event.time_msec() });
                pointer.frame(self);
            }
            InputEvent::PointerButton { event } => {
                let serial = SERIAL_COUNTER.next_serial();
                let pointer = self.seat.get_pointer().unwrap();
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

    fn on_key<I: InputBackend>(&mut self, event: I::KeyboardKeyEvent) {
        let keyboard = self.seat.get_keyboard().unwrap();
        let pressed = event.state() == KeyState::Pressed;

        // 단축키면 가로채고(Intercept), 아니면 포커스된 앱으로 전달(Forward)
        let action = keyboard.input(
            self,
            event.key_code(),
            event.state(),
            SERIAL_COUNTER.next_serial(),
            event.time_msec(),
            |_, mods, key| match keybinds::lookup(mods, key.modified_sym()) {
                Some(action) if pressed => FilterResult::Intercept(Some(action)),
                Some(_) => FilterResult::Intercept(None),
                None => FilterResult::Forward,
            },
        );

        match action.flatten() {
            Some(Action::Spawn(cmd)) => self.spawn(cmd),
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
            Some(Action::Quit) => self.loop_signal.stop(),
            None => {}
        }
    }
}
