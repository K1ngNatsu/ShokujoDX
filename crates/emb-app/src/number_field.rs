//! The number fields and the sliders of the program
//! ([`crate::workspace::drag`] and [`crate::workspace::slider`]) and the
//! mouse wheel on them (ADR 0241; the testers of 2026-12-17).
//!
//! - The wheel on a field changes its value by one step for each notch: the
//!   drag speed of a number field, the step of a slider (or a round step
//!   near 1/100 of its range). Shift makes the step ten times smaller.
//! - A scroll of a panel goes on over a field: a field takes the wheel only
//!   when the panel did not scroll in the last [`SCROLL_GAP`] s. Ctrl and
//!   Command with the wheel are for the zoom, not for the fields.
//! - The changes of one burst of the wheel are one undo step: [`dragging`]
//!   is true for them, and the app ends the merge after the burst
//!   ([`burst_over`]).
//! - Options > Number fields turns the wheel on the fields off
//!   ([`set_enabled`]).

use std::cell::RefCell;
use std::ops::RangeInclusive;
use std::rc::Rc;
use std::time::Duration;

use eframe::egui::{self, Response, Ui, Widget};

use crate::workspace::Length;

/// A field takes the wheel when the last scroll of a panel was this long
/// ago, in s.
const SCROLL_GAP: f64 = 0.5;
/// A burst of the wheel on a field ends after this time with no turn, in s.
const BURST_END: f64 = 0.6;
/// The points of a touchpad (or of a browser) for one step of a field.
const POINTS_PER_STEP: f32 = if cfg!(target_arch = "wasm32") { 100.0 } else { 50.0 };

/// The get-and-set function of a value (as in egui's widgets).
type GetSet<'a> = Box<dyn FnMut(Option<f64>) -> f64 + 'a>;

/// Two get-and-set functions of one value: one for the egui widget and one
/// for the wheel, which changes the value after the widget.
fn shared<'a, Num: egui::emath::Numeric>(value: &'a mut Num) -> (GetSet<'a>, GetSet<'a>) {
    fn make<'a, Num: egui::emath::Numeric>(cell: Rc<RefCell<&'a mut Num>>) -> GetSet<'a> {
        Box::new(move |v| {
            let mut x = cell.borrow_mut();
            if let Some(v) = v {
                **x = Num::from_f64(v);
            }
            x.to_f64()
        })
    }
    let cell = Rc::new(RefCell::new(value));
    (make(cell.clone()), make(cell))
}

/// What the wheel changes in a field.
struct Wheel<'a> {
    get_set: GetSet<'a>,
    range: RangeInclusive<f64>,
    integral: bool,
    /// The step of one notch. `None`: a round step near 1/100 of the range.
    step: Option<f64>,
    logarithmic: bool,
}

impl Wheel<'_> {
    fn step(&self, value: f64) -> f64 {
        let s = match self.step {
            Some(s) => s,
            // 5 % of the value on a logarithmic slider.
            None if self.logarithmic => nice(value.abs().max(1e-6) * 0.05),
            None => nice((self.range.end() - self.range.start()) / 100.0),
        };
        if self.integral { s.round().max(1.0) } else { s }
    }

    /// Changes the value by `steps` steps (a tenth of a step with `fine`),
    /// in the range. A value out of the range (a scale on the canvas can
    /// make one) does not jump to the end of the range: it can only go
    /// back into the range. Returns `true` if the value changed.
    fn turn(&mut self, steps: f64, fine: bool) -> bool {
        let v = (self.get_set)(None);
        if !v.is_finite() {
            return false;
        }
        let mut step = self.step(v);
        if fine && !self.integral {
            step /= 10.0;
        }
        if !(step.is_finite() && step > 0.0) {
            return false;
        }
        let decimals = if self.integral {
            0
        } else {
            ((-step.log10()).ceil().max(0.0) as usize + 2).min(12)
        };
        let mut new = egui::emath::round_to_decimals(v + steps * step, decimals);
        let (lo, hi) = (*self.range.start(), *self.range.end());
        if lo <= hi {
            new = new.clamp(lo.min(v), hi.max(v));
        }
        if new == v {
            return false;
        }
        (self.get_set)(Some(new));
        true
    }
}

/// A round step near `x` > 0: 1, 2 or 5 times a power of ten.
fn nice(x: f64) -> f64 {
    if !(x.is_finite() && x > 0.0) {
        return 1.0;
    }
    let p = 10f64.powf(x.log10().floor());
    let m = x / p;
    p * if m < 1.5 {
        1.0
    } else if m < 3.5 {
        2.0
    } else if m < 7.5 {
        5.0
    } else {
        10.0
    }
}

/// What the fields know of the wheel, from pass to pass.
#[derive(Clone, Copy, Debug)]
struct WheelLog {
    /// The pass of `turned`, `taken`, `time` and `changed`.
    pass: u64,
    /// The wheel turned in the pass.
    turned: bool,
    /// A field took the turns of the pass.
    taken: bool,
    time: f64,
    /// The time of the last turns that no field took: a scroll of a panel.
    last_scroll: f64,
    /// The time of the last turns that a field took.
    last_taken: f64,
    /// The part of a step that a field did not use yet (a touchpad turns
    /// by small amounts), and its field.
    rest: f32,
    rest_of: Option<egui::Id>,
    /// The field that the wheel changed in the pass.
    changed: Option<egui::Id>,
    /// A burst of the wheel on a field is open (see [`burst_over`]).
    burst: bool,
}

impl Default for WheelLog {
    fn default() -> Self {
        WheelLog {
            pass: u64::MAX,
            turned: false,
            taken: false,
            time: 0.0,
            last_scroll: f64::NEG_INFINITY,
            last_taken: f64::NEG_INFINITY,
            rest: 0.0,
            rest_of: None,
            changed: None,
            burst: false,
        }
    }
}

fn log_id() -> egui::Id {
    egui::Id::new("shokujodx_number_field_wheel")
}

fn enabled_id() -> egui::Id {
    egui::Id::new("shokujodx_number_field_wheel_on")
}

/// Turns the wheel on the number fields on or off (Options; the app sets
/// it at the start of each frame).
pub fn set_enabled(ctx: &egui::Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(enabled_id(), on));
}

fn enabled(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(enabled_id())).unwrap_or(true)
}

/// The turns of the wheel in the events of a pass, in steps of a field, and
/// whether the wheel turned. Not with Ctrl or Command: that zooms.
fn turns(events: &[egui::Event]) -> (bool, f32) {
    let mut turned = false;
    let mut t = 0.0;
    for e in events {
        if let egui::Event::MouseWheel {
            unit, delta, modifiers, ..
        } = e
        {
            if modifiers.ctrl || modifiers.command {
                continue;
            }
            // Shift and the wheel is a scroll to the side on some systems.
            let d = if delta.y != 0.0 {
                delta.y
            } else if modifiers.shift {
                delta.x
            } else {
                0.0
            };
            if d == 0.0 {
                continue;
            }
            turned = true;
            t += match unit {
                egui::MouseWheelUnit::Line => d,
                egui::MouseWheelUnit::Page => d * 10.0,
                egui::MouseWheelUnit::Point => d / POINTS_PER_STEP,
            };
        }
    }
    (turned, t)
}

/// The whole steps of the wheel for the field of `r` in this pass, and
/// whether they are fine steps (Shift). See the module notes.
fn take(ui: &Ui, r: &Response) -> (f32, bool) {
    let ctx = ui.ctx();
    let pass = ctx.cumulative_pass_nr();
    let (now, (turned, t), fine) = ui.input(|i| (i.time, turns(&i.events), i.modifiers.shift));
    let mut log = ctx.data(|d| d.get_temp::<WheelLog>(log_id())).unwrap_or_default();
    if log.pass != pass {
        if log.turned && !log.taken {
            log.last_scroll = log.time;
        }
        log.pass = pass;
        log.turned = turned;
        log.taken = false;
        log.time = now;
        log.changed = None;
    }
    let mut steps = 0.0;
    let on_field = r.hovered() && !r.has_focus() && ui.is_enabled() && enabled(ctx);
    if on_field && now - log.last_scroll >= SCROLL_GAP {
        if turned {
            log.taken = true;
            log.last_taken = now;
            log.burst = true;
            ctx.request_repaint_after(Duration::from_secs_f64(BURST_END + 0.05));
        }
        if now - log.last_taken < SCROLL_GAP {
            // The turns of the field do not scroll the panel (egui gives
            // them to the panel over some frames).
            ctx.input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO);
        }
        if log.rest_of != Some(r.id) {
            log.rest = 0.0;
            log.rest_of = Some(r.id);
        }
        log.rest += t;
        steps = log.rest.trunc();
        log.rest -= steps;
    }
    ctx.data_mut(|d| d.insert_temp(log_id(), log));
    (steps, fine)
}

/// Applies the wheel to a field after its widget.
fn apply(ui: &Ui, r: &mut Response, wheel: &mut Wheel) {
    let (steps, fine) = take(ui, r);
    if steps != 0.0 && wheel.turn(f64::from(steps), fine) {
        r.mark_changed();
        let id = r.id;
        ui.ctx()
            .data_mut(|d| d.get_temp_mut_or_default::<WheelLog>(log_id()).changed = Some(id));
        ui.ctx().request_repaint();
    }
}

/// The field of `r` is in a drag or in a burst of the wheel: its changes
/// join into one undo step. Use it in place of `Response::dragged` where a
/// field ends the merge of its undo step after a change.
pub fn dragging(r: &Response) -> bool {
    r.dragged() || {
        let pass = r.ctx.cumulative_pass_nr();
        let log = r.ctx.data(|d| d.get_temp::<WheelLog>(log_id())).unwrap_or_default();
        log.pass == pass && log.changed == Some(r.id)
    }
}

/// `true` while a burst of the wheel on a field goes on: a panel that ends
/// its undo step in a frame with no change keeps it open.
pub fn in_burst(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<WheelLog>(log_id())).is_some_and(|l| l.burst)
}

/// `true` one time when a burst of the wheel on a field is over: the app
/// ends the merge of its undo step then.
pub fn burst_over(ctx: &egui::Context) -> bool {
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| {
        let log = d.get_temp_mut_or_default::<WheelLog>(log_id());
        if log.burst && now - log.last_taken >= BURST_END {
            log.burst = false;
            true
        } else {
            false
        }
    })
}

/// A number field: an egui drag value that the mouse wheel changes too
/// ([`crate::workspace::drag`]).
#[must_use = "add the field with `ui.add`"]
pub struct DragField<'a> {
    inner: egui::DragValue<'a>,
    wheel: Wheel<'a>,
}

impl<'a> DragField<'a> {
    pub(crate) fn new<Num: egui::emath::Numeric>(value: &'a mut Num) -> Self {
        let (widget, wheel) = shared(value);
        let mut field = DragField {
            inner: egui::DragValue::from_get_set(widget),
            wheel: Wheel {
                get_set: wheel,
                range: f64::NEG_INFINITY..=f64::INFINITY,
                integral: Num::INTEGRAL,
                step: Some(1.0),
                logarithmic: false,
            },
        };
        // As `egui::DragValue::new`.
        if Num::INTEGRAL {
            field.inner = field.inner.max_decimals(0);
            field = field.range(Num::MIN..=Num::MAX).speed(0.25);
        }
        field
    }

    fn map(mut self, f: impl FnOnce(egui::DragValue<'a>) -> egui::DragValue<'a>) -> Self {
        self.inner = f(self.inner);
        self
    }

    pub fn range<Num: egui::emath::Numeric>(mut self, range: RangeInclusive<Num>) -> Self {
        self.wheel.range = range.start().to_f64()..=range.end().to_f64();
        self.map(|d| d.range(range))
    }

    /// The change for each point of a drag, and for each notch of the wheel.
    pub fn speed(mut self, speed: impl Into<f64>) -> Self {
        let speed = speed.into();
        self.wheel.step = Some(speed.abs());
        self.map(|d| d.speed(speed))
    }

    pub fn clamp_existing_to_range(self, clamp: bool) -> Self {
        self.map(|d| d.clamp_existing_to_range(clamp))
    }

    pub fn prefix(self, prefix: impl egui::IntoAtoms<'a>) -> Self {
        self.map(|d| d.prefix(prefix))
    }

    pub fn suffix(self, suffix: impl egui::IntoAtoms<'a>) -> Self {
        self.map(|d| d.suffix(suffix))
    }

    pub fn fixed_decimals(self, decimals: usize) -> Self {
        self.map(|d| d.fixed_decimals(decimals))
    }

    pub fn max_decimals(self, decimals: usize) -> Self {
        self.map(|d| d.max_decimals(decimals))
    }

    pub fn custom_formatter(self, f: impl 'a + Fn(f64, RangeInclusive<usize>) -> String) -> Self {
        self.map(|d| d.custom_formatter(f))
    }

    pub fn custom_parser(self, p: impl 'a + Fn(&str) -> Option<f64>) -> Self {
        self.map(|d| d.custom_parser(p))
    }
}

impl Widget for DragField<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let DragField { inner, mut wheel } = self;
        let mut r = ui.add(inner);
        apply(ui, &mut r, &mut wheel);
        r
    }
}

impl Length for DragField<'_> {
    fn length(self) -> Self {
        self.map(Length::length)
    }

    fn length_decimals(self, decimals: usize) -> Self {
        self.map(|d| d.length_decimals(decimals))
    }

    fn area(self) -> Self {
        self.map(Length::area)
    }

    fn unit(self, suffix: &str) -> Self {
        self.map(|d| d.unit(suffix))
    }

    fn unit_decimals(self, suffix: &str, decimals: usize) -> Self {
        self.map(|d| d.unit_decimals(suffix, decimals))
    }

    fn spool(self) -> Self {
        self.map(Length::spool)
    }
}

/// A slider that the mouse wheel changes too ([`crate::workspace::slider`]).
#[must_use = "add the slider with `ui.add`"]
pub struct SliderField<'a> {
    inner: egui::Slider<'a>,
    wheel: Wheel<'a>,
}

impl<'a> SliderField<'a> {
    pub(crate) fn new<Num: egui::emath::Numeric>(value: &'a mut Num, range: RangeInclusive<Num>) -> Self {
        let (widget, wheel) = shared(value);
        let range = range.start().to_f64()..=range.end().to_f64();
        let inner = egui::Slider::from_get_set(range.clone(), widget);
        // As `egui::Slider::new`.
        let inner = if Num::INTEGRAL { inner.integer() } else { inner };
        SliderField {
            inner,
            wheel: Wheel {
                get_set: wheel,
                range,
                integral: Num::INTEGRAL,
                step: None,
                logarithmic: false,
            },
        }
    }

    fn map(mut self, f: impl FnOnce(egui::Slider<'a>) -> egui::Slider<'a>) -> Self {
        self.inner = f(self.inner);
        self
    }

    pub fn clamping(self, clamping: egui::SliderClamping) -> Self {
        self.map(|s| s.clamping(clamping))
    }

    pub fn logarithmic(mut self, logarithmic: bool) -> Self {
        self.wheel.logarithmic = logarithmic;
        self.map(|s| s.logarithmic(logarithmic))
    }

    /// The step of the slider, also for each notch of the wheel.
    pub fn step_by(mut self, step: f64) -> Self {
        if step > 0.0 {
            self.wheel.step = Some(step);
        }
        self.map(|s| s.step_by(step))
    }

    /// Whole numbers only, also for the wheel.
    pub fn integer(mut self) -> Self {
        self.wheel.integral = true;
        self.map(egui::Slider::integer)
    }

    pub fn show_value(self, show: bool) -> Self {
        self.map(|s| s.show_value(show))
    }

    pub fn text(self, text: impl Into<egui::WidgetText>) -> Self {
        self.map(|s| s.text(text))
    }

    pub fn prefix(self, prefix: impl ToString) -> Self {
        self.map(|s| s.prefix(prefix))
    }

    pub fn suffix(self, suffix: impl ToString) -> Self {
        self.map(|s| s.suffix(suffix))
    }

    pub fn fixed_decimals(self, decimals: usize) -> Self {
        self.map(|s| s.fixed_decimals(decimals))
    }

    pub fn max_decimals(self, decimals: usize) -> Self {
        self.map(|s| s.max_decimals(decimals))
    }

    pub fn custom_parser(self, p: impl 'a + Fn(&str) -> Option<f64>) -> Self {
        self.map(|s| s.custom_parser(p))
    }
}

impl Widget for SliderField<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let SliderField { inner, mut wheel } = self;
        let mut r = ui.add(inner);
        apply(ui, &mut r, &mut wheel);
        r
    }
}

impl Length for SliderField<'_> {
    fn length(self) -> Self {
        self.map(Length::length)
    }

    fn length_decimals(self, decimals: usize) -> Self {
        self.map(|s| s.length_decimals(decimals))
    }

    fn area(self) -> Self {
        self.map(Length::area)
    }

    fn unit(self, suffix: &str) -> Self {
        self.map(|s| s.unit(suffix))
    }

    fn unit_decimals(self, suffix: &str, decimals: usize) -> Self {
        self.map(|s| s.unit_decimals(suffix, decimals))
    }

    fn spool(self) -> Self {
        self.map(Length::spool)
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Modifiers, MouseWheelUnit, Pos2, RawInput, TouchPhase, Vec2};

    use super::*;

    fn wheel(lines: f32) -> Event {
        Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta: Vec2::new(0.0, lines),
            phase: TouchPhase::Move,
            modifiers: Modifiers::NONE,
        }
    }

    /// Runs one pass at `time` with the pointer at `at`, with a field of
    /// `value` and a tall scroll area under it. Returns whether the field
    /// changed, and the scroll offset.
    fn pass(ctx: &egui::Context, time: f64, at: Pos2, events: Vec<Event>, value: &mut f64) -> (bool, f32) {
        let mut all = vec![Event::PointerMoved(at)];
        all.extend(events);
        let raw = RawInput {
            time: Some(time),
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, Vec2::new(400.0, 300.0))),
            events: all,
            ..Default::default()
        };
        let mut changed = false;
        let mut offset = 0.0;
        let mut out = ctx.run_ui(raw, |ui| {
            let out = egui::ScrollArea::vertical().id_salt("scroll").show(ui, |ui| {
                let r = ui.add(DragField::new(value).speed(0.5).range(0.0..=10.0));
                changed = r.changed();
                ui.add_space(2000.0);
            });
            offset = out.state.offset.y;
        });
        out.textures_delta.clear();
        (changed, offset)
    }

    #[test]
    fn the_wheel_on_a_field_changes_it_by_its_speed() {
        let ctx = egui::Context::default();
        let mut v = 3.0;
        // The first pass lays out the field; the pointer is on it.
        let at = Pos2::new(20.0, 10.0);
        pass(&ctx, 0.0, at, vec![], &mut v);
        let (changed, offset) = pass(&ctx, 1.0, at, vec![wheel(1.0)], &mut v);
        assert!(changed, "the field says that it changed");
        assert!((v - 3.5).abs() < 1e-9, "one notch up is one step of the speed: {v}");
        assert_eq!(offset, 0.0, "the panel does not scroll");
        pass(&ctx, 1.1, at, vec![wheel(-2.0)], &mut v);
        assert!((v - 2.5).abs() < 1e-9, "two notches down: {v}");
        // The range holds.
        pass(&ctx, 1.2, at, vec![wheel(-20.0)], &mut v);
        assert_eq!(v, 0.0);
        // The smooth scroll of the turns of the field does not scroll the panel later.
        for k in 0..10 {
            let (_, offset) = pass(&ctx, 1.25 + 0.016 * f64::from(k), at, vec![], &mut v);
            assert_eq!(offset, 0.0);
        }
    }

    #[test]
    fn a_scroll_of_the_panel_goes_on_over_a_field() {
        let ctx = egui::Context::default();
        let mut v = 3.0;
        let off_field = Pos2::new(300.0, 100.0);
        let on_field = Pos2::new(20.0, 10.0);
        pass(&ctx, 0.0, off_field, vec![], &mut v);
        // The wheel is for the panel (the pointer is not on the field; up,
        // so that the field stays where it is) ...
        pass(&ctx, 1.0, off_field, vec![wheel(1.0)], &mut v);
        // ... and stays so when the field comes under the pointer.
        let (changed, _) = pass(&ctx, 1.1, on_field, vec![wheel(1.0)], &mut v);
        assert!(!changed);
        assert_eq!(v, 3.0, "the field does not take the wheel in a scroll");
        // After a pause, the wheel on the field changes it.
        pass(&ctx, 2.0, on_field, vec![], &mut v);
        let (changed, _) = pass(&ctx, 2.1, on_field, vec![wheel(1.0)], &mut v);
        assert!(changed);
        assert_eq!(v, 3.5);
    }

    #[test]
    fn a_burst_of_the_wheel_is_one_drag() {
        let ctx = egui::Context::default();
        let mut v = 3.0;
        let at = Pos2::new(20.0, 10.0);
        let raw = |t: f64, events: Vec<Event>| RawInput {
            time: Some(t),
            events: [vec![Event::PointerMoved(at)], events].concat(),
            ..Default::default()
        };
        let run = |t: f64, events: Vec<Event>, f: &mut dyn FnMut(&mut Ui)| {
            ctx.run_ui(raw(t, events), |ui| f(ui)).textures_delta.clear();
        };
        let mut field = |t: f64, events: Vec<Event>| {
            let mut seen = None;
            run(t, events, &mut |ui| {
                let r = ui.add(DragField::new(&mut v).speed(0.5).range(0.0..=10.0));
                seen = Some(dragging(&r));
            });
            seen
        };
        // The first pass lays out the field.
        field(0.0, vec![]);
        let seen = field(1.0, vec![wheel(1.0)]);
        assert_eq!(seen, Some(true), "a change of the wheel is a part of a drag");
        assert!(!burst_over(&ctx), "the burst goes on");
        assert_eq!(field(1.3, vec![]), Some(false), "no change in this pass");
        assert!(!burst_over(&ctx));
        field(2.0, vec![]);
        assert!(burst_over(&ctx), "the burst is over after a pause");
        assert!(!burst_over(&ctx), "one time only");
    }

    /// The audit of 2026-12-17: a value out of the range (lettering scaled
    /// on the canvas to 200 mm, on a slider of 2 to 150 mm) does not jump to
    /// the end of the range. It goes back into the range, not out of it.
    #[test]
    fn the_wheel_keeps_a_value_out_of_the_range() {
        let mut v = 200.0;
        let mut w = SliderField::new(&mut v, 2.0..=150.0).wheel;
        assert!(!w.turn(1.0, false), "no step farther out of the range");
        assert!(w.turn(-1.0, false));
        drop(w);
        assert!(v < 200.0 && v > 150.0, "{v}");
    }

    #[test]
    fn the_wheel_steps_of_sliders_and_whole_numbers() {
        let mut n: u32 = 5;
        let mut w = SliderField::new(&mut n, 0..=40).wheel;
        assert!(w.turn(2.0, true), "whole numbers have no fine steps");
        drop(w);
        assert_eq!(n, 7);
        let mut x: f64 = 2.0;
        let mut w = SliderField::new(&mut x, 1.0..=7.0).wheel;
        assert_eq!(w.step(2.0), 0.05, "a round step near 1/100 of the range");
        w.turn(1.0, false);
        drop(w);
        assert!((x - 2.05).abs() < 1e-12, "{x}");
        let mut x: f64 = 2.0;
        let mut w = SliderField::new(&mut x, 0.0..=100.0).step_by(5.0).wheel;
        w.turn(-1.0, false);
        drop(w);
        assert_eq!(x, 0.0, "the range holds");
        let mut k: i32 = 3;
        let mut w = DragField::new(&mut k).wheel;
        assert_eq!(w.step(3.0), 1.0, "a whole number field steps by 1 (its speed is 0.25)");
        w.turn(-1.0, false);
        drop(w);
        assert_eq!(k, 2);
        assert_eq!(nice(0.06), 0.05);
        assert_eq!(nice(0.3), 0.2);
        assert_eq!(nice(8.0), 10.0);
    }

    #[test]
    fn ctrl_and_the_wheel_is_not_for_the_fields() {
        let ctrl = Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta: Vec2::new(0.0, 1.0),
            phase: TouchPhase::Move,
            modifiers: Modifiers::CTRL,
        };
        assert_eq!(turns(&[ctrl]), (false, 0.0));
        let touchpad = Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: Vec2::new(0.0, POINTS_PER_STEP / 2.0),
            phase: TouchPhase::Move,
            modifiers: Modifiers::NONE,
        };
        assert_eq!(turns(&[touchpad]), (true, 0.5));
    }
}
