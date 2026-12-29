//! "Do It for Me" (ADR 0256): the lesson does the marked step with the
//! clicks and keys of a user, at the marks that it shows. So the step runs
//! the same way as when the user does it, and the user sees where the
//! clicks go.

use eframe::egui::{Event, Modifiers};

use super::eyes::{Eyes, Frame};
use super::*;

/// The lesson tries a step this number of times: the way to a command can
/// need its tab, its panel and its arrow.
const TRIES: u32 = 12;
/// The time between two tries (s): the windows get their sizes.
const PAUSE: f64 = 0.12;
/// A widget that is scrolled away comes into view in this time (s).
const SCROLL_S: f64 = 5.0;
/// A step that waits for background work stops after this time (s).
const LONGEST: f64 = 120.0;

/// A step that the lesson does for the user.
#[derive(Debug, Clone)]
pub(super) struct Auto {
    at: mend::At,
    tries: u32,
    next: f64,
    from: f64,
}

/// The frames of a click.
fn click(at: Pos2, button: PointerButton) -> Vec<Vec<Event>> {
    let ev = |pressed| Event::PointerButton {
        pos: at,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    };
    vec![
        vec![Event::PointerMoved(at)],
        vec![ev(true)],
        vec![ev(false)],
        Vec::new(),
    ]
}

fn key(key: Key, modifiers: Modifiers) -> Vec<Vec<Event>> {
    let ev = |pressed| Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    };
    vec![
        vec![Event::ModifiersChanged(modifiers), ev(true)],
        vec![ev(false), Event::ModifiersChanged(Modifiers::NONE)],
        Vec::new(),
    ]
}

/// The frames of a drag.
fn drag(a: Pos2, b: Pos2) -> Vec<Vec<Event>> {
    let ev = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let mut out = vec![vec![Event::PointerMoved(a)], vec![ev(a, true)]];
    out.extend((1..=12).map(|i| vec![Event::PointerMoved(a + (b - a) * (i as f32 / 12.0))]));
    out.push(vec![ev(b, false)]);
    out.push(Vec::new());
    out
}

impl Lesson {
    /// The lesson can do the marked step (not one that opens a window of the
    /// system: a click in it is not in the hand of the program).
    pub(super) fn can_do(&self) -> bool {
        // (Nor in a lesson of a user: the user does each step.)
        self.own_topic.is_none()
            && self
                .current()
                .is_some_and(|s| s.acts() && !s.test_only && !s.check_only)
    }

    pub(super) fn start_auto(&mut self, now: f64) {
        self.note = None;
        self.auto = Some(Auto {
            at: self.here(),
            tries: 0,
            // The lesson window comes to its place for the step first.
            next: now + PAUSE,
            from: now,
        });
    }

    fn give_up(&mut self, now: f64) {
        let text = tr("The lesson cannot do this step now. Click Back to go to the step before.");
        self.note = Some((text.to_string(), now));
    }

    /// Goes on with the step that the lesson does.
    pub(super) fn drive(&mut self, ctx: &egui::Context, st: &mut AppState, now: f64) {
        let Some(mut a) = self.auto.take() else { return };
        // The step is done, or the user went to another one.
        if self.finished || a.at != self.here() || !self.can_do() {
            return;
        }
        ctx.request_repaint();
        let plays = ctx.with_plugin(|e: &mut Eyes| !e.play.is_empty()).unwrap_or(false);
        let busy = mend::busy(st) && now - a.from < LONGEST;
        if plays || now < a.next || busy {
            // The work ends, and its window gets another height: the mark
            // finds its widget again before the click.
            if busy {
                a.next = now + PAUSE;
            }
            self.auto = Some(a);
            return;
        }
        // A window covers the mark: the view or the window moves.
        let on = |p: Pos2, canvas: bool| {
            ctx.layer_id_at(p)
                .is_some_and(|l| l.id == egui::Id::new(WINDOW) || (canvas && l.order == egui::Order::Middle))
        };
        let covered = match &self.mark {
            Some(Mark::Widget(r, _)) => on(r.center(), false),
            Some(Mark::Points(p, done)) => p.get(*done).is_some_and(|p| on(p.0, true)),
            Some(Mark::Drag(a, b)) => on(*a, true) || on(*b, true),
            None => false,
        };
        if covered {
            self.viewed = None;
            a.tries += 1;
            a.next = now + PAUSE;
            if a.tries < TRIES {
                self.auto = Some(a);
            } else {
                self.give_up(now);
            }
            return;
        }
        // The marked widget is scrolled away: a click at its place would be on
        // something else.
        if self.mark_away {
            if now - a.next < SCROLL_S {
                self.auto = Some(a);
            } else {
                self.give_up(now);
            }
            return;
        }
        // The step is done, and its window or its objects come soon (a second
        // click would close the window again).
        if !self.misses.is_empty() {
            if self.trouble.is_none() {
                self.auto = Some(a);
            }
            return;
        }
        if a.tries >= TRIES {
            self.give_up(now);
            return;
        }
        a.tries += 1;
        a.next = now + PAUSE;
        self.auto = Some(a);
        let Some(s) = self.current().cloned() else { return };
        if let Some(name) = &s.open {
            // (In a page the font of the sample can be on its way.)
            if crate::samples::opens_soon(name) {
                if let Some(a) = &mut self.auto {
                    a.tries -= 1;
                }
            } else if st.open_sample(name) {
                self.opened(name);
            }
            return;
        }
        let mut play = Vec::new();
        let select_all = || key(Key::A, Modifiers::COMMAND);
        let typed = |t: &str| vec![vec![Event::Text(t.to_string())], Vec::new()];
        match self.mark.clone() {
            Some(Mark::Widget(r, direct)) => {
                play.extend(click(r.center(), PointerButton::Primary));
                if direct {
                    if let Some([_, value]) = &s.set {
                        play.extend(select_all());
                        play.extend(typed(value));
                        play.extend(key(Key::Enter, Modifiers::NONE));
                    } else if s.text.is_some() || s.field.is_some() {
                        play.extend(select_all());
                    }
                } else if let Some(item) = s.choose.as_ref().filter(|_| self.search) {
                    // The search field of a long list.
                    play.extend(select_all());
                    play.extend(typed(tr(&item[1])));
                }
            }
            Some(Mark::Points(points, done)) => {
                if let Some((at, right)) = points.get(done) {
                    let b = if *right {
                        PointerButton::Secondary
                    } else {
                        PointerButton::Primary
                    };
                    play.extend(click(*at, b));
                    // The next point is not one more try.
                    if let Some(a) = &mut self.auto {
                        a.tries = if done > 0 { 1 } else { a.tries };
                    }
                }
            }
            Some(Mark::Drag(from, to)) => play.extend(drag(from, to)),
            None => {}
        }
        if let Some(t) = &s.text {
            play.extend(typed(t));
        }
        // (A marked button of a touch screen does the same.)
        if let Some(k) = s
            .key
            .as_deref()
            .filter(|_| self.mark.is_none())
            .and_then(Key::from_name)
        {
            play.extend(key(k, Modifiers::NONE));
        }
        // The click or the drag on the canvas is at its mark.
        let seen = match &self.mark {
            Some(Mark::Points(..)) => Some(Input::OnMark),
            Some(Mark::Drag(..)) => Some(Input::Dragged),
            _ => None,
        };
        // The frame where the button goes up (a frame with nothing is after
        // it).
        let up = play.len().saturating_sub(2);
        let frames = play.into_iter().enumerate().map(|(i, events)| Frame {
            events,
            seen: seen.clone().filter(|_| i == up),
        });
        ctx.with_plugin(|e: &mut Eyes| e.play.extend(frames));
    }
}
