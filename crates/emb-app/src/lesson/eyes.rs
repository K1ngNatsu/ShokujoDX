//! The eyes and the steady hand of the lessons (ADR 0177 and ADR 0256): an
//! egui plugin that sees the clicks and keys of the user before the program
//! takes them.
//!
//! - It keeps the widgets of the screen reader tree of the last frame.
//! - A step that clicks or drags on the canvas gives it a [`Guide`]. A
//!   click near the mark goes to the exact point of the mark, also when it
//!   is slow or the pointer moves while the button is down. A click that is
//!   not near the mark does not go to the program: with a drawing tool it
//!   would put a wrong point in the shape. The lesson then says why.
//! - It plays the clicks and keys of a step that the lesson does for the
//!   user ("Do It for Me").

use std::collections::VecDeque;

use eframe::egui::accesskit::{Action, ActionRequest, NodeId, TreeId};
use eframe::egui::{self, Event, Key, PointerButton, Pos2, Rect};

use crate::steps::{self, Node};

/// A click this near a mark goes to the mark (points on the screen).
pub(super) const REACH: f32 = 22.0;
/// The same for a finger.
pub(super) const REACH_TOUCH: f32 = 36.0;
/// A press and a release nearer than this are a click (points).
const CLICK_PX: f32 = 6.0;
/// Seconds with no touch event after which the fingers are up.
const STALE_TOUCH_S: f64 = 2.0;

/// What a user did, as the program saw it.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Input {
    /// A click that the program took as it was.
    /// (The layer that takes it: the window or the menu in front; the
    /// button of the mouse.)
    Click(Pos2, Option<egui::LayerId>, PointerButton),
    /// Any drag that started at this place.
    Drag(Pos2, Option<egui::LayerId>),
    /// A click on the mark of the canvas (or near it).
    OnMark,
    /// A drag from mark to mark.
    Dragged,
    /// A click or a drag that did not go to the program, and its place.
    Missed(Pos2, Slip),
    Key(Key),
    /// Typed or pasted text.
    Text(String),
}

/// Why a click or a drag on the canvas is not right for the step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Slip {
    /// Not near the mark.
    Far,
    /// The left button on a curve point, or the right button on a corner
    /// (`right`: the button that the step needs).
    Button { right: bool },
    /// A drag that did not start at a mark.
    DragStart,
    /// A drag that ended too far from the second mark.
    DragEnd,
    /// A click where the step needs a drag.
    NoDrag,
}

/// What the step needs on the canvas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Aim {
    /// A click here, with the right button (a curve point) or the left one.
    Point { at: Pos2, right: bool },
    /// A drag from the one to the other (each way). `line`: the pointer
    /// stays on the line between them (a brush).
    Drag { a: Pos2, b: Pos2, line: bool },
}

/// The guide of a step on the canvas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Guide {
    pub canvas: Rect,
    pub aim: Aim,
    /// A click that is not near the mark does not go to the program (a
    /// drawing tool). Else it does (a click on an object to select it: each
    /// place on the object is good).
    pub strict: bool,
    /// Fingers: a larger reach, and a tap is right for a curve point too.
    pub touch: bool,
}

impl Guide {
    fn reach(&self) -> f32 {
        if self.touch { REACH_TOUCH } else { REACH }
    }
}

/// A press that the guide works on.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Hold {
    /// On the mark: the click goes to it when the button goes up.
    Click { to: Pos2, send: PointerButton },
    /// It does not go to the program.
    Eat { from: Pos2, why: Slip },
    /// The right button not near the mark: a drag pans, a click goes
    /// nowhere.
    Pan {
        from: Pos2,
        button: PointerButton,
        modifiers: egui::Modifiers,
    },
    /// A drag from a mark.
    Drag { from: Pos2, to: Pos2, line: bool },
}

/// The nearest point to `p` on the line from `a` to `b`.
fn on_line(a: Pos2, b: Pos2, p: Pos2) -> Pos2 {
    let d = b - a;
    let n = d.length_sq();
    if n <= f32::EPSILON {
        return a;
    }
    a + d * ((p - a).dot(d) / n).clamp(0.0, 1.0)
}

/// A frame of a step that the lesson does: the events, and what the lesson
/// sees when the program took them.
#[derive(Debug, Clone, Default)]
pub(super) struct Frame {
    pub events: Vec<Event>,
    pub seen: Option<Input>,
}

/// The eyes of the lessons.
#[derive(Default)]
pub struct Eyes {
    /// A lesson shows.
    pub(super) on: bool,
    pub(super) nodes: Vec<Node>,
    /// The widget that has the keyboard.
    pub(super) focus: Option<u64>,
    pub(super) input: Vec<Input>,
    /// A screen reader tree came while no lesson showed (a screen reader
    /// uses it): the tree stays on after the lesson. The eyes look from the
    /// first frame of the program, so they see a screen reader that was on
    /// before the first lesson.
    pub(super) tree_before: bool,
    /// The trees to leave out: the tree of the frame in which a lesson
    /// stops is the tree of the lesson (the audit of 2026-11-26: it made
    /// `tree_before` true, and the tree stayed on after each later lesson).
    pub(super) skip: u8,
    pub(super) guide: Option<Guide>,
    hold: Option<Hold>,
    /// The buttons at the edge of the canvas (the side panels): a click on
    /// one is not a click on the canvas.
    buttons: Vec<Rect>,
    /// Events for the next frame (the button up of a click on a mark).
    later: Vec<Event>,
    /// What the user did with the events of `later`: the lesson sees it in
    /// the frame where the program takes them.
    later_input: Vec<Input>,
    /// The frames of a step that the lesson does for the user.
    pub(super) play: VecDeque<Frame>,
    /// A press that the program took: its place and its time.
    press: Option<(Pos2, PointerButton, f64)>,
    now: f64,
    fingers: usize,
    /// The time of the last touch event: a finger whose end did not come is
    /// forgotten.
    touched: f64,
}

impl Eyes {
    /// Forgets the lesson.
    pub(super) fn close(&mut self) {
        let tree_before = self.tree_before;
        *self = Eyes {
            tree_before,
            skip: 1,
            ..Default::default()
        };
    }

    /// Scrolls the widget into the part of its list that shows, in the next
    /// frame.
    pub(super) fn scroll_to(&mut self, node: u64) {
        self.later.push(Event::AccessKitActionRequest(ActionRequest {
            action: Action::ScrollIntoView,
            target_tree: TreeId::ROOT,
            target_node: NodeId(node),
            data: None,
        }));
    }

    /// Takes one event of the user: the events that the program gets go in
    /// `out`. `canvas`: a place is on the canvas and not under a window.
    fn take(&mut self, e: Event, canvas: &dyn Fn(Pos2) -> bool, out: &mut Vec<Event>) {
        match e {
            Event::Touch { phase, .. } => {
                if self.now - self.touched > STALE_TOUCH_S {
                    self.fingers = 0;
                }
                self.touched = self.now;
                match phase {
                    egui::TouchPhase::Start => self.fingers += 1,
                    egui::TouchPhase::End | egui::TouchPhase::Cancel => self.fingers = self.fingers.saturating_sub(1),
                    egui::TouchPhase::Move => {}
                }
                // Two fingers pan and zoom: the first one was no click.
                if self.fingers > 1 && !matches!(self.hold, Some(Hold::Drag { .. })) {
                    self.hold = None;
                }
                out.push(e);
            }
            Event::PointerButton {
                pos,
                button,
                pressed: true,
                modifiers,
            } if self.hold.is_none() => {
                let guide = self.guide.filter(|g| g.canvas.contains(pos) && canvas(pos));
                match guide.and_then(|g| Self::grab(&g, pos, button, modifiers)) {
                    Some(Hold::Drag { from, to, line }) => {
                        self.hold = Some(Hold::Drag { from, to, line });
                        out.push(Event::PointerMoved(from));
                        out.push(Event::PointerButton {
                            pos: from,
                            button,
                            pressed: true,
                            modifiers,
                        });
                    }
                    Some(h) => self.hold = Some(h),
                    None => out.push(e),
                }
            }
            Event::PointerMoved(p) => match self.hold {
                Some(Hold::Pan {
                    from,
                    button,
                    modifiers,
                }) if from.distance(p) > CLICK_PX => {
                    self.hold = None;
                    out.push(Event::PointerButton {
                        pos: from,
                        button,
                        pressed: true,
                        modifiers,
                    });
                    out.push(e);
                }
                Some(Hold::Drag { from, to, line }) => {
                    let near = to.distance(p) <= self.guide.map_or(REACH, |g| g.reach());
                    out.push(Event::PointerMoved(match (near, line) {
                        (true, _) => to,
                        (false, true) => on_line(from, to, p),
                        (false, false) => p,
                    }));
                }
                _ => out.push(e),
            },
            Event::PointerButton {
                pos,
                button,
                pressed: false,
                modifiers,
            } if self.hold.is_some() => {
                let event = |pos, button, pressed| Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers,
                };
                match self.hold.take() {
                    Some(Hold::Click { to, send }) => {
                        // The button goes down now and up in the next frame:
                        // a click for the program, however long it took.
                        out.push(Event::PointerMoved(to));
                        out.push(event(to, send, true));
                        self.later.push(Event::PointerMoved(to));
                        self.later.push(event(to, send, false));
                        self.later_input.push(Input::OnMark);
                    }
                    Some(Hold::Eat { from, why }) => {
                        // A press on the first mark of a drag, with no drag.
                        self.input.push(Input::Missed(from, why));
                    }
                    Some(Hold::Pan { from, .. }) => self.input.push(Input::Missed(from, Slip::Far)),
                    Some(Hold::Drag { from, to, .. }) => {
                        let reach = self.guide.map_or(REACH, |g| g.reach()) * 1.4;
                        let end = if to.distance(pos) <= reach {
                            self.later_input.push(Input::Dragged);
                            to
                        } else {
                            // Back to its start: the program makes nothing.
                            let why = if from.distance(pos) <= reach {
                                Slip::NoDrag
                            } else {
                                Slip::DragEnd
                            };
                            self.input.push(Input::Missed(pos, why));
                            from
                        };
                        out.push(Event::PointerMoved(end));
                        self.later.push(Event::PointerMoved(end));
                        self.later.push(event(end, button, false));
                    }
                    None => {}
                }
            }
            // The finger went up in the frame of its click: the program gets
            // the end of the click first.
            Event::PointerGone if !self.later.is_empty() => self.later.push(e),
            _ => out.push(e),
        }
    }

    /// What a press at `pos` is for the guide; `None`: the program takes it.
    fn grab(g: &Guide, pos: Pos2, button: PointerButton, modifiers: egui::Modifiers) -> Option<Hold> {
        let (left, right_button) = (button == PointerButton::Primary, button == PointerButton::Secondary);
        if !left && !right_button {
            return None;
        }
        let far = |why| {
            if !g.strict {
                None
            } else if left {
                Some(Hold::Eat { from: pos, why })
            } else {
                Some(Hold::Pan {
                    from: pos,
                    button,
                    modifiers,
                })
            }
        };
        match g.aim {
            Aim::Point { at, right } if at.distance(pos) <= g.reach() => {
                let send = if right {
                    PointerButton::Secondary
                } else {
                    PointerButton::Primary
                };
                if send == button || g.touch {
                    Some(Hold::Click { to: at, send })
                } else if g.strict {
                    Some(Hold::Eat {
                        from: pos,
                        why: Slip::Button { right },
                    })
                } else {
                    None
                }
            }
            Aim::Point { .. } => far(Slip::Far),
            Aim::Drag { a, b, line } if left => {
                let (from, to) = if b.distance(pos) < a.distance(pos) {
                    (b, a)
                } else {
                    (a, b)
                };
                if from.distance(pos) <= g.reach() {
                    Some(Hold::Drag { from, to, line })
                } else {
                    far(Slip::DragStart)
                }
            }
            Aim::Drag { .. } => None,
        }
    }

    /// Keeps what the program gets: the clicks, the keys and the text.
    fn note(&mut self, events: &[Event], max_click: f64, layer: &dyn Fn(Pos2) -> Option<egui::LayerId>) {
        for e in events {
            match e {
                Event::PointerButton {
                    pos,
                    button,
                    pressed: true,
                    ..
                } => self.press = Some((*pos, *button, self.now)),
                Event::PointerButton {
                    pos,
                    button,
                    pressed: false,
                    ..
                } => {
                    if let Some((from, b, at)) = self.press.take()
                        && b == *button
                    {
                        if from.distance(*pos) >= CLICK_PX {
                            self.input.push(Input::Drag(from, layer(from)));
                        } else if self.now - at <= max_click {
                            self.input.push(Input::Click(*pos, layer(*pos), b));
                        }
                    }
                }
                Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    ..
                } => self.input.push(Input::Key(*key)),
                Event::Text(t) | Event::Paste(t) => self.input.push(Input::Text(t.clone())),
                _ => {}
            }
        }
    }
}

impl egui::plugin::Plugin for Eyes {
    fn debug_name(&self) -> &'static str {
        "lesson eyes"
    }

    fn input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        if !self.on {
            return;
        }
        self.now = input.time.unwrap_or(self.now + f64::from(input.predicted_dt));
        let mut out = std::mem::take(&mut self.later);
        self.input.append(&mut self.later_input);
        if let Some(Frame { events: batch, seen }) = self.play.pop_front() {
            self.input.extend(seen);
            // The lesson does the step: the hand of the user waits.
            self.hold = None;
            out.extend(input.events.drain(..).filter(|e| {
                !matches!(
                    e,
                    Event::PointerMoved(_)
                        | Event::PointerButton { .. }
                        | Event::PointerGone
                        | Event::Key { .. }
                        | Event::Text(_)
                        | Event::Paste(_)
                )
            }));
            out.extend(batch);
            ctx.request_repaint();
        } else {
            let buttons = std::mem::take(&mut self.buttons);
            let canvas = |p: Pos2| {
                !buttons.iter().any(|r| r.contains(p))
                    && ctx
                        .layer_id_at(p)
                        .is_none_or(|l| l.order == egui::Order::Background || l.id == crate::toast::id())
            };
            for e in std::mem::take(&mut input.events) {
                self.take(e, &canvas, &mut out);
            }
            self.buttons = buttons;
        }
        let max_click = ctx.options(|o| o.input_options.max_click_duration);
        self.note(&out, max_click, &|p| ctx.layer_id_at(p));
        if !self.later.is_empty() {
            ctx.request_repaint();
        }
        input.events = out;
    }

    fn output_hook(&mut self, _ctx: &egui::Context, output: &mut egui::FullOutput) {
        if let Some(update) = &output.platform_output.accesskit_update {
            if self.on {
                self.nodes = steps::nodes_of(update);
                let button = |n: &&Node| n.role == egui::accesskit::Role::Button && n.enabled;
                self.buttons = self.nodes.iter().filter(button).map(|n| n.rect).collect();
                self.focus = Some(update.focus.0);
            } else if self.skip > 0 {
                self.skip -= 1;
            } else {
                self.tree_before = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RIGHT: PointerButton = PointerButton::Secondary;
    const LEFT: PointerButton = PointerButton::Primary;

    fn p(x: f32, y: f32) -> Pos2 {
        Pos2::new(x, y)
    }

    fn eyes(aim: Aim, strict: bool, touch: bool) -> Eyes {
        Eyes {
            on: true,
            guide: Some(Guide {
                canvas: Rect::from_min_max(p(0.0, 0.0), p(1000.0, 800.0)),
                aim,
                strict,
                touch,
            }),
            ..Default::default()
        }
    }

    fn button(pos: Pos2, button: PointerButton, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// What the program gets for `events` (with the frame after them).
    fn gets(e: &mut Eyes, events: Vec<Event>) -> Vec<Event> {
        let mut out = Vec::new();
        for ev in events {
            e.take(ev, &|_| true, &mut out);
        }
        out.append(&mut e.later);
        e.input.append(&mut e.later_input);
        out
    }

    fn presses(events: &[Event]) -> Vec<(Pos2, PointerButton, bool)> {
        events
            .iter()
            .filter_map(|e| match e {
                Event::PointerButton {
                    pos, button, pressed, ..
                } => Some((*pos, *button, *pressed)),
                _ => None,
            })
            .collect()
    }

    /// A shaky click near a mark is a click on the mark.
    #[test]
    fn a_click_near_a_mark_goes_to_the_mark() {
        let at = p(300.0, 300.0);
        let mut e = eyes(Aim::Point { at, right: false }, true, false);
        let out = gets(
            &mut e,
            vec![
                button(p(312.0, 291.0), LEFT, true),
                Event::PointerMoved(p(320.0, 280.0)),
                button(p(320.0, 280.0), LEFT, false),
            ],
        );
        assert_eq!(presses(&out), [(at, LEFT, true), (at, LEFT, false)]);
        assert_eq!(e.input, [Input::OnMark]);
    }

    /// A click far from the mark goes nowhere with a drawing tool, and to
    /// the program when the step selects an object.
    #[test]
    fn a_click_far_from_a_mark() {
        let at = p(300.0, 300.0);
        let far = p(400.0, 300.0);
        let click = || vec![button(far, LEFT, true), button(far, LEFT, false)];
        let mut e = eyes(Aim::Point { at, right: false }, true, false);
        assert!(presses(&gets(&mut e, click())).is_empty());
        assert_eq!(e.input, [Input::Missed(far, Slip::Far)]);
        let mut e = eyes(Aim::Point { at, right: false }, false, false);
        assert_eq!(presses(&gets(&mut e, click())).len(), 2);
    }

    /// The left button on a curve point does not make a corner; the finger
    /// has one button, so a tap is right.
    #[test]
    fn a_curve_point_needs_the_right_button_or_a_finger() {
        let at = p(300.0, 300.0);
        let click = || vec![button(at, LEFT, true), button(at, LEFT, false)];
        let mut e = eyes(Aim::Point { at, right: true }, true, false);
        assert!(presses(&gets(&mut e, click())).is_empty());
        assert_eq!(e.input, [Input::Missed(at, Slip::Button { right: true })]);
        let mut e = eyes(Aim::Point { at, right: true }, true, true);
        assert_eq!(presses(&gets(&mut e, click())), [(at, RIGHT, true), (at, RIGHT, false)]);
    }

    /// The right button far from the mark: a drag pans, a click puts no
    /// point.
    #[test]
    fn the_right_button_still_pans() {
        let at = p(300.0, 300.0);
        let from = p(500.0, 500.0);
        let mut e = eyes(Aim::Point { at, right: false }, true, false);
        let out = gets(
            &mut e,
            vec![
                button(from, RIGHT, true),
                Event::PointerMoved(p(540.0, 500.0)),
                button(p(540.0, 500.0), RIGHT, false),
            ],
        );
        assert_eq!(presses(&out), [(from, RIGHT, true), (p(540.0, 500.0), RIGHT, false)]);
        let out = gets(&mut e, vec![button(from, RIGHT, true), button(from, RIGHT, false)]);
        assert!(presses(&out).is_empty());
    }

    /// A drag starts and ends at the marks, from each side; one that ends
    /// too soon makes nothing.
    #[test]
    fn a_drag_goes_from_mark_to_mark() {
        let (a, b) = (p(100.0, 100.0), p(400.0, 400.0));
        let aim = Aim::Drag { a, b, line: false };
        let drag = |from: Pos2, to: Pos2| {
            vec![
                button(from, LEFT, true),
                Event::PointerMoved(p(250.0, 260.0)),
                button(to, LEFT, false),
            ]
        };
        let mut e = eyes(aim, true, false);
        let out = gets(&mut e, drag(p(108.0, 92.0), p(420.0, 410.0)));
        assert_eq!(presses(&out), [(a, LEFT, true), (b, LEFT, false)]);
        let out = gets(&mut e, drag(p(405.0, 392.0), p(95.0, 90.0)));
        assert_eq!(presses(&out), [(b, LEFT, true), (a, LEFT, false)]);
        assert_eq!(e.input, [Input::Dragged, Input::Dragged]);
        e.input.clear();
        let out = gets(&mut e, drag(a, p(300.0, 300.0)));
        assert_eq!(presses(&out), [(a, LEFT, true), (a, LEFT, false)], "back to its start");
        assert_eq!(e.input, [Input::Missed(p(300.0, 300.0), Slip::DragEnd)]);
    }

    /// A brush stays on the line between the marks.
    #[test]
    fn a_brush_stays_on_the_line() {
        let (a, b) = (p(100.0, 100.0), p(400.0, 100.0));
        let mut e = eyes(Aim::Drag { a, b, line: true }, true, false);
        let out = gets(
            &mut e,
            vec![button(a, LEFT, true), Event::PointerMoved(p(250.0, 140.0))],
        );
        assert_eq!(out.last(), Some(&Event::PointerMoved(p(250.0, 100.0))));
    }

    /// The first finger of a pinch is no click.
    #[test]
    fn two_fingers_do_not_click() {
        let at = p(300.0, 300.0);
        let mut e = eyes(Aim::Point { at, right: false }, true, true);
        let touch = |id, phase| Event::Touch {
            device_id: egui::TouchDeviceId(0),
            id: egui::TouchId(id),
            phase,
            pos: at,
            force: None,
        };
        let out = gets(
            &mut e,
            vec![
                touch(1, egui::TouchPhase::Start),
                button(at, LEFT, true),
                touch(2, egui::TouchPhase::Start),
                button(at, LEFT, false),
            ],
        );
        assert!(!presses(&out).iter().any(|(_, _, down)| *down), "{out:?}");
        assert!(e.input.is_empty());
    }
}
