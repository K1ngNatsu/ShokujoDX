//! The parts of Object Properties for lettering that phase P27 added
//! (ADR 0291 to 0297): the spacing by the number of letters, the width and
//! the slant, the fit in a length, ovals, badges, flourishes and the threads of
//! letters. The parts that most lettering does not use are closed at the start.

use eframe::egui;
use emb_model::letter_colors::{FLOURISH_COLOR, MAX_FONT_COLOR, UNDERLINE_COLOR};
use emb_model::letter_layout::{MAX_SLANT_DEG, MAX_SPACING_STEPS};
use emb_model::{
    Baseline, Fit, FitWay, LetterConnection, LetterOrder, Lettering, LineOrder, SpacingStep, Thread, ThreadId,
};

use crate::characters::BadgeField;
use crate::i18n::tr;
use crate::stitch_control::folded;
use crate::workspace::Length;

/// `true` if the change from `l` to `n` is one of the width, the slant, the
/// table of spaces or the fit.
pub fn changes_shape(l: &Lettering, n: &Lettering) -> bool {
    n.fit != l.fit
        || n.width_percent != l.width_percent
        || n.slant_deg != l.slant_deg
        || n.spacing_table != l.spacing_table
        || n.flourish != l.flourish
}

/// `true` if the change from `l` to `n` gives the letters other routes: they
/// sew from the other side, or join along the baseline.
pub fn changes_routes(l: &Lettering, n: &Lettering) -> bool {
    let joins = |x: &Lettering| x.connection == LetterConnection::Baseline;
    // An ornament gets its color number in the layout.
    let ornaments = |x: &Lettering| [FLOURISH_COLOR, UNDERLINE_COLOR].map(|c| x.color_thread(c).is_some());
    joins(l) != joins(n) || ornaments(l) != ornaments(n) || l.line_sequence() != n.line_sequence()
}

/// The order of the lines, for text with more lines that sews line by line.
pub fn line_order_ui(ui: &mut egui::Ui, n: &mut Lettering) {
    let by_line = matches!(n.order, LetterOrder::Text | LetterOrder::RightToLeft);
    if !by_line || n.from_shapes() || n.direction.is_stacked() || !n.text.contains('\n') {
        return;
    }
    let name = |o: LineOrder| match o {
        LineOrder::Down => tr("From the top"),
        LineOrder::Up => tr("From the bottom"),
        LineOrder::BackAndForth => tr("Back and forth"),
    };
    let help = |o: LineOrder| match o {
        LineOrder::Down => tr("The first line sews first."),
        LineOrder::Up => tr("The last line sews first."),
        LineOrder::BackAndForth => {
            tr("Each second line sews from its other end, so the needle does not go back over the full width.")
        }
    };
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Line order"));
        egui::ComboBox::from_id_salt("letter_line_order")
            .selected_text(name(n.line_order))
            .show_ui(ui, |ui| {
                for o in [LineOrder::Down, LineOrder::Up, LineOrder::BackAndForth] {
                    ui.selectable_value(&mut n.line_order, o, name(o))
                        .on_hover_text(help(o));
                }
            })
            .response
            .on_hover_text(help(n.line_order));
    });
}

/// The radii and the tilt of an oval, and the parts of a badge. Returns
/// `true` on a change.
pub fn oval_ui(ui: &mut egui::Ui, b: &mut Baseline, drag: &mut bool) -> bool {
    let mut changed = false;
    let mut length = |ui: &mut egui::Ui, label: &str, help: &str, v: &mut f64| {
        ui.horizontal(|ui| {
            crate::kit::field(ui, label).on_hover_text(help);
            // The panel shows the full width; the design keeps the radius.
            let mut full = *v * 2.0;
            let r = ui.add(
                crate::workspace::drag(&mut full)
                    .range(2.0 * emb_model::baseline::MIN_RADIUS_MM..=4000.0)
                    .clamp_existing_to_range(false)
                    .speed(0.4)
                    .length(),
            );
            if r.changed() {
                *v = full / 2.0;
                changed = true;
            }
            *drag |= crate::number_field::dragging(&r);
        });
    };
    let mut percent = None;
    match b {
        Baseline::Oval {
            rx_mm, ry_mm, tilt_deg, ..
        } => {
            length(
                ui,
                tr("Oval width"),
                tr("The width of the oval that the letters stand on."),
                rx_mm,
            );
            length(
                ui,
                tr("Oval height"),
                tr("The height of the oval that the letters stand on."),
                ry_mm,
            );
            percent = Some((
                tr("Tilt"),
                tr("Turns the oval with its text."),
                tilt_deg,
                -180.0..=180.0,
                "\u{b0}",
            ));
        }
        Baseline::Badge {
            rx_mm,
            ry_mm,
            middle_percent,
        } => {
            length(
                ui,
                tr("Oval width"),
                tr("The width of the oval inside the letters of the top and the bottom."),
                rx_mm,
            );
            length(
                ui,
                tr("Oval height"),
                tr("The height of the oval inside the letters of the top and the bottom."),
                ry_mm,
            );
            percent = Some((
                tr("Middle size"),
                tr("The height of the middle line, in percent of the height of the letters."),
                middle_percent,
                25.0..=400.0,
                " %",
            ));
        }
        _ => {}
    }
    if let Some((label, help, v, range, suffix)) = percent {
        ui.horizontal(|ui| {
            crate::kit::field(ui, label).on_hover_text(help);
            let r = ui.add(
                crate::workspace::drag(v)
                    .range(range)
                    .clamp_existing_to_range(false)
                    .speed(0.5)
                    .max_decimals(1)
                    .suffix(suffix),
            );
            *drag |= crate::number_field::dragging(&r);
            changed |= r.changed();
        });
    }
    changed
}

/// The text of a badge in three fields: the top, the middle and the bottom.
/// Returns `true` while the user types in one of them, and the field of the
/// top.
pub fn badge_text_ui(
    ui: &mut egui::Ui,
    text: &mut String,
    object: Option<emb_model::ObjectId>,
) -> (bool, egui::Response) {
    let (mut top, mut middle, mut bottom) = badge_parts(text);
    let mut typing = false;
    let mut changed = false;
    let mut row = |ui: &mut egui::Ui, label: &str, value: &mut String, part: BadgeField| {
        ui.horizontal(|ui| {
            crate::kit::field(ui, label);
            let edit = if part == BadgeField::Middle {
                egui::TextEdit::multiline(value).desired_rows(1)
            } else {
                egui::TextEdit::singleline(value)
            };
            let r = ui.add(edit.desired_width(ui.available_width().min(220.0)));
            crate::characters::remember(ui.ctx(), &r, object, part);
            #[cfg(target_arch = "wasm32")]
            {
                let before = value.clone();
                crate::web::native_text(ui, &r, value, part == BadgeField::Middle);
                changed |= *value != before;
            }
            typing |= r.has_focus();
            changed |= r.changed();
            r
        })
        .inner
    };
    let first = row(ui, tr("Top text"), &mut top, BadgeField::Top);
    row(ui, tr("Middle text"), &mut middle, BadgeField::Middle);
    row(ui, tr("Bottom text"), &mut bottom, BadgeField::Bottom);
    if changed {
        *text = badge_text(&top, &middle, &bottom);
    }
    (typing, first)
}

/// The top, the middle and the bottom line of the text of a badge.
pub fn badge_parts(text: &str) -> (String, String, String) {
    let lines: Vec<&str> = text.split('\n').collect();
    match lines.as_slice() {
        [] => Default::default(),
        [top] => (top.to_string(), String::new(), String::new()),
        [top, middle @ .., bottom] => (top.to_string(), middle.join("\n"), bottom.to_string()),
    }
}

/// The text of a badge with these lines. With no middle, the text has two
/// lines.
pub fn badge_text(top: &str, middle: &str, bottom: &str) -> String {
    match (middle.is_empty(), bottom.is_empty()) {
        (true, true) => top.to_string(),
        (true, false) => format!("{top}\n{bottom}"),
        _ => format!("{top}\n{middle}\n{bottom}"),
    }
}

/// The flourish: its shape, its place and its size. Returns `true` while a
/// field is dragged.
pub fn flourish_ui(ui: &mut egui::Ui, n: &mut Lettering) -> bool {
    use emb_model::{Flourish, FlourishPlace, FlourishShape};
    let shape_name = |s: Option<FlourishShape>| match s {
        None => tr("None"),
        Some(FlourishShape::Swash) => tr("Swash"),
        Some(FlourishShape::Curl) => tr("One curl"),
        Some(FlourishShape::Scroll) => tr("Two curls"),
        Some(FlourishShape::Leaves) => tr("Leaves"),
    };
    let place_name = |p: FlourishPlace| match p {
        FlourishPlace::Sides => tr("At both ends"),
        FlourishPlace::Start => tr("At the left end"),
        FlourishPlace::End => tr("At the right end"),
        FlourishPlace::Under => tr("Under the line"),
    };
    ui.horizontal(|ui| {
        crate::kit::field(ui, tr("Flourish")).on_hover_text(tr(
            "An ornament at the ends of each line of text, or under it. It goes with the text, its font and its height.",
        ));
        let now = n.flourish.map(|f| f.shape);
        let mut want = now;
        egui::ComboBox::from_id_salt("flourish_shape")
            .selected_text(shape_name(now))
            .show_ui(ui, |ui| {
                for s in std::iter::once(None).chain(FlourishShape::ALL.map(Some)) {
                    ui.selectable_value(&mut want, s, shape_name(s));
                }
            });
        if want != now {
            n.flourish = want.map(|shape| Flourish {
                shape,
                ..n.flourish.unwrap_or_default()
            });
        }
    });
    // A row of its own: two lists do not fit side by side in a narrow panel.
    if let Some(f) = &mut n.flourish {
        ui.horizontal(|ui| {
            crate::kit::field(ui, tr("Place"));
            egui::ComboBox::from_id_salt("flourish_place")
                .selected_text(place_name(f.place))
                .show_ui(ui, |ui| {
                    for p in FlourishPlace::ALL {
                        ui.selectable_value(&mut f.place, p, place_name(p));
                    }
                });
        });
    }
    let mut drag = false;
    if let Some(f) = &mut n.flourish {
        ui.horizontal(|ui| {
            crate::kit::field(ui, tr("Flourish size"));
            let r = ui.add(
                crate::workspace::slider(&mut f.size_percent, 50.0..=200.0)
                    .clamping(egui::SliderClamping::Edits)
                    .suffix(" %")
                    .fixed_decimals(0),
            );
            drag = crate::number_field::dragging(&r);
        });
    }
    drag
}

/// What gets a color of its own in **Colors**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorEach {
    Letter,
    Word,
    Line,
}

/// Gives the letters of `n` the threads `threads` in turn (P27 Milestone 5,
/// ADR 0297). `own` is the thread of the object.
pub fn color_in_turn(n: &mut Lettering, own: ThreadId, threads: &[ThreadId], each: ColorEach) {
    if threads.is_empty() {
        return;
    }
    let chars: Vec<char> = n.text.chars().collect();
    let mut letters: Vec<(usize, usize)> = n
        .letters
        .iter()
        .filter(|x| !x.text.is_empty())
        .map(|x| (x.index, x.line))
        .collect();
    letters.sort_unstable();
    let mut k = 0;
    let mut last: Option<(usize, usize)> = None;
    for (index, line) in letters {
        let next = last.is_some_and(|(i, l)| match each {
            ColorEach::Letter => true,
            ColorEach::Word => l != line || chars.get(i..index).is_some_and(|c| c.iter().any(|c| c.is_whitespace())),
            ColorEach::Line => l != line,
        });
        k += usize::from(next);
        last = Some((index, line));
        let t = threads[k % threads.len()];
        n.edit_mut(index).thread = (t != own).then_some(t);
    }
    n.prune_edits();
}

/// The letters of the word or the line (`line`) of the letter with the
/// index `index`.
fn letters_with(n: &Lettering, index: usize, line: bool) -> Vec<usize> {
    let chars: Vec<char> = n.text.chars().collect();
    let Some(of) = n.letters.iter().find(|x| x.index == index).map(|x| x.line) else {
        return Vec::new();
    };
    let space = |a: usize, b: usize| {
        chars
            .get(a.min(b)..a.max(b))
            .is_some_and(|c| c.iter().any(|c| c.is_whitespace()))
    };
    n.letters
        .iter()
        .filter(|x| !x.text.is_empty() && x.line == of && (line || !space(x.index, index)))
        .map(|x| x.index)
        .collect()
}

/// A list of the threads of the design. `none` is the name of no thread of
/// its own. Returns the new choice.
fn thread_list(
    ui: &mut egui::Ui,
    salt: &str,
    threads: &[Thread],
    now: Option<ThreadId>,
    none: &str,
) -> Option<Option<ThreadId>> {
    let mut pick = None;
    let of = now.and_then(|t| threads.iter().find(|x| x.id == t));
    if let Some(t) = of {
        crate::color_pick::swatch(ui, t.color, 16.0, false, &t.name);
    }
    egui::ComboBox::from_id_salt(salt)
        .selected_text(of.map_or(none, |t| &t.name))
        .show_ui(ui, |ui| {
            if ui.selectable_label(now.is_none(), none).clicked() {
                pick = Some(None);
            }
            for t in threads {
                ui.horizontal(|ui| {
                    let box_ = crate::color_pick::swatch(ui, t.color, 16.0, false, &t.name);
                    let name = ui.selectable_label(now == Some(t.id), &t.name);
                    if (box_ | name).clicked() {
                        pick = Some(Some(t.id));
                        ui.close();
                    }
                });
            }
        });
    pick.filter(|p| *p != now)
}

/// The thread of the letter with the index `index`, and buttons that give it
/// to its word or its line.
pub fn letter_thread_ui(ui: &mut egui::Ui, n: &mut Lettering, threads: &[Thread], own: ThreadId, index: usize) {
    let now = n.edit(index).and_then(|e| e.thread);
    let mut set: Option<(Option<ThreadId>, Vec<usize>)> = None;
    ui.horizontal_wrapped(|ui| {
        crate::kit::field(ui, tr("Thread")).on_hover_text(tr(
            "The thread of this letter. The program sews the letters of a thread together, with the fewest color changes that keep the overlaps right.",
        ));
        if let Some(t) = thread_list(ui, "one_letter_thread", threads, now, tr("As the object")) {
            set = Some((t.filter(|t| *t != own), vec![index]));
        }
        if !n.from_shapes() {
            for (name, tip, line) in [
                (tr("Word"), tr("Give the thread of this letter to its word."), false),
                (tr("Line of text"), tr("Give the thread of this letter to its line."), true),
            ] {
                if ui.small_button(name).on_hover_text(tip).clicked() {
                    set = Some((now, letters_with(n, index, line)));
                }
            }
        }
    });
    if let Some((t, letters)) = set {
        for i in letters {
            n.edit_mut(i).thread = t;
        }
        n.prune_edits();
    }
}

/// The part **Colors**: threads in turn for the letters, the colors of the
/// font, and the colors of the flourish and the underline.
pub fn colors_ui(ui: &mut egui::Ui, n: &mut Lettering, threads: &[Thread], own: ThreadId) {
    folded(ui, tr("Colors"), "lc_colors").show(ui, |ui| {
        // The threads that the letters get in turn: all, until the user
        // takes some out.
        let id = egui::Id::new("lc_threads_out");
        let mut out: Vec<ThreadId> = ui.data(|d| d.get_temp(id)).unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            crate::kit::field(ui, tr("Threads in turn")).on_hover_text(tr(
                "The threads that the buttons below give to the letters, one after the other. Click a thread to take it out or to put it in.",
            ));
            for t in threads {
                let on = !out.contains(&t.id);
                if crate::color_pick::swatch(ui, t.color, 18.0, on, &t.name).clicked() {
                    if on {
                        out.push(t.id);
                    } else {
                        out.retain(|x| *x != t.id);
                    }
                }
            }
        });
        let turn: Vec<ThreadId> = threads.iter().map(|t| t.id).filter(|t| !out.contains(t)).collect();
        ui.data_mut(|d| d.insert_temp(id, out));
        ui.horizontal_wrapped(|ui| {
            let some = turn.len() > 1;
            let why = tr("Put two or more threads in. Add a thread to the design first, if it has only one.");
            let mut each = vec![(tr("Each letter"), ColorEach::Letter)];
            if !n.from_shapes() {
                each.extend([(tr("Each word"), ColorEach::Word), (tr("Each line"), ColorEach::Line)]);
            }
            for (name, each) in each {
                let r = ui.add_enabled(some, egui::Button::new(name)).on_disabled_hover_text(why);
                if r.clicked() {
                    color_in_turn(n, own, &turn, each);
                }
            }
            let colored = n.edits.iter().any(|e| e.thread.is_some());
            let one = ui
                .add_enabled(colored, egui::Button::new(tr("One thread")))
                .on_hover_text(tr("All letters get the thread of the object again."));
            if one.clicked() {
                n.edits.iter_mut().for_each(|e| e.thread = None);
                n.prune_edits();
            }
        });
        let mut rows: Vec<(u32, String)> = n
            .colors()
            .into_iter()
            .filter(|&c| c <= MAX_FONT_COLOR)
            .map(|c| (c, crate::i18n::fill("Color {} of the font", &[&(c + 1)])))
            .collect();
        if n.flourish.is_some() && !n.direction.is_stacked() {
            rows.push((FLOURISH_COLOR, tr("Flourish").to_string()));
        }
        if n.underline.is_some() && !n.direction.is_stacked() {
            rows.push((UNDERLINE_COLOR, tr("Underline").to_string()));
        }
        for (color, name) in rows {
            ui.horizontal(|ui| {
                crate::kit::field(ui, &name);
                let now = n.color_thread(color);
                if let Some(t) = thread_list(ui, &format!("lc_color_{color}"), threads, now, tr("As the letters")) {
                    n.set_color_thread(color, t);
                }
            });
        }
    });
}

/// The name of a way to fit.
fn way_name(w: FitWay) -> &'static str {
    match w {
        FitWay::Spacing => tr("Spacing"),
        FitWay::Width => tr("Width"),
        FitWay::Size => tr("Size"),
    }
}

/// The part **Fit to Length** (in a badge: only the way to fit). Returns
/// `true` while a field is dragged.
pub fn fit_ui(ui: &mut egui::Ui, n: &mut Lettering) -> bool {
    let badge = n.baseline.is_badge();
    folded(ui, tr("Fit to Length"), "letter_fit")
        .show(ui, |ui| {
            let mut drag = false;
            let mut on = n.fit.is_some() || badge;
            if badge {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(tr("Each line of a badge gets smaller when it is longer than its place."))
                            .weak(),
                    )
                    .wrap(),
                );
            } else if ui
                .checkbox(&mut on, tr("Each line has a fixed length"))
                .on_hover_text(tr(
                    "The length of the line stays when you change the text: the letters get nearer, narrower or smaller, or the opposite.",
                ))
                .changed()
            {
                // The start: the length that the longest line has now.
                n.fit = on.then(|| Fit {
                    length_mm: text_length(n).unwrap_or(Fit::default().length_mm),
                    ..Fit::default()
                });
            }
            if !on {
                return false;
            }
            let mut fit = n.fit.unwrap_or_default();
            if !badge {
                ui.horizontal(|ui| {
                    crate::kit::field(ui, tr("Length"))
                        .on_hover_text(tr("The length of the stitches of each line, along the baseline."));
                    let r = ui.add(
                        crate::workspace::drag(&mut fit.length_mm)
                            .range(5.0..=4000.0)
                            .clamp_existing_to_range(false)
                            .speed(0.5)
                            .length(),
                    );
                    drag |= crate::number_field::dragging(&r);
                });
            }
            ui.horizontal(|ui| {
                crate::kit::field(ui, tr("Change first")).on_hover_text(tr(
                    "What changes first to get the length. Each way has a limit, so the letters can sew. The other ways do the rest.",
                ));
                crate::kit::choice(
                    ui,
                    &mut fit.way,
                    &[
                        (
                            FitWay::Spacing,
                            way_name(FitWay::Spacing),
                            tr("The space between the letters."),
                        ),
                        (
                            FitWay::Width,
                            way_name(FitWay::Width),
                            tr("The width of the letters, from 70 % to 160 %."),
                        ),
                        (
                            FitWay::Size,
                            way_name(FitWay::Size),
                            tr("The size of the letters, in the size range of the font."),
                        ),
                    ],
                );
            });
            if !badge {
                ui.checkbox(&mut fit.only_longer, tr("Only text that is too long"))
                    .on_hover_text(tr("Shorter text stays as it is."));
            }
            if n.fit.is_some() || fit != Fit::default() {
                n.fit = Some(fit);
            }
            for x in n.lines.iter().take(8) {
                let units = crate::workspace::units();
                ui.weak(crate::i18n::fill(
                    "Line {}: letters {} high, {} % wide, spacing {}",
                    &[
                        &(x.line + 1),
                        &units.fmt_dec(x.height_mm, 1),
                        &x.width_percent.round(),
                        &units.fmt_dec(x.spacing_mm, 2),
                    ],
                ));
            }
            drag
        })
        .body_returned
        .unwrap_or(false)
}

/// The length of the stitches of the longest line of `l`, in steps of
/// 0.1 mm.
fn text_length(l: &Lettering) -> Option<f64> {
    let back = l.placement.inverse()?;
    let lines = l.letters.iter().map(|x| x.line).max()? + 1;
    let mut longest: Option<f64> = None;
    for line in 0..lines {
        let mut letters = l.letters.iter().filter(|x| x.line == line && !x.text.is_empty());
        let first = letters.clone().next()?;
        let last = letters.next_back()?;
        // On a curve: the sum of the letters.
        let length = if l.baseline.is_straight() {
            let points = l
                .letters
                .iter()
                .filter(|x| x.line == line && !x.text.is_empty())
                .flat_map(|x| &x.parts)
                .flat_map(|p| p.paths())
                .flat_map(|p| p.points())
                .map(|p| back.apply(p));
            emb_geom::BBox::from_points(points)?.width()
        } else {
            let n = letters_between(l, line);
            (first.center.x + last.center.x) + n
        };
        longest = Some(longest.map_or(length, |x| x.max(length)));
    }
    longest.map(|x| (x * 10.0).round() / 10.0).filter(|x| *x >= 5.0)
}

/// The distance along a curved baseline between the middles of the first
/// and the last letter of a line, as straight steps from letter to letter.
fn letters_between(l: &Lettering, line: usize) -> f64 {
    let at: Vec<emb_geom::Point> = l
        .letters
        .iter()
        .filter(|x| x.line == line && !x.text.is_empty())
        .map(|x| x.frame.apply(emb_geom::Point::new(x.center.x, 0.0)))
        .collect();
    at.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// The part **Spacing and Shape**. Returns `true` while a field is dragged.
pub fn shape_ui(ui: &mut egui::Ui, n: &mut Lettering) -> bool {
    folded(ui, tr("Spacing and Shape"), "letter_shape")
        .show(ui, |ui| {
            let mut drag = false;
            let mut slider = |ui: &mut egui::Ui,
                              label: &str,
                              help: &str,
                              v: &mut f64,
                              range: std::ops::RangeInclusive<f64>,
                              suffix: &str| {
                ui.horizontal(|ui| {
                    crate::kit::field(ui, label).on_hover_text(help);
                    let r = ui.add(
                        crate::workspace::slider(v, range)
                            .clamping(egui::SliderClamping::Edits)
                            .fixed_decimals(0)
                            .suffix(suffix),
                    );
                    drag |= crate::number_field::dragging(&r);
                });
            };
            // The letters of lettering from shapes stay at their places: no
            // width and no spacing.
            if !n.from_shapes() {
                slider(
                    ui,
                    tr("Letter width"),
                    tr(
                        "The width of the letters, in percent of the width of the font. Narrow letters have narrow columns.",
                    ),
                    &mut n.width_percent,
                    50.0..=200.0,
                    " %",
                );
            }
            slider(
                ui,
                tr("Slant"),
                tr("Letters that lean to the right (more than 0) or to the left (less than 0)."),
                &mut n.slant_deg,
                -MAX_SLANT_DEG..=MAX_SLANT_DEG,
                "\u{b0}",
            );
            if !n.from_shapes() {
                drag |= table_ui(ui, &mut n.spacing_table);
            }
            drag
        })
        .body_returned
        .unwrap_or(false)
}

/// The table of spaces by the number of letters.
fn table_ui(ui: &mut egui::Ui, table: &mut Vec<SpacingStep>) -> bool {
    let mut drag = false;
    let mut own = !table.is_empty();
    if ui
        .checkbox(&mut own, tr("Space by number of letters"))
        .on_hover_text(tr(
            "Short names get more space between their letters than long names. The space of the line adds to the letter spacing.",
        ))
        .changed()
    {
        *table = if own {
            vec![
                SpacingStep {
                    letters: 3,
                    spacing_mm: 6.0,
                },
                SpacingStep {
                    letters: 6,
                    spacing_mm: 3.0,
                },
            ]
        } else {
            Vec::new()
        };
    }
    if table.is_empty() {
        return false;
    }
    let count = table.len();
    let mut remove = None;
    ui.indent("letter_table", |ui| {
        for (i, step) in table.iter_mut().enumerate().take(MAX_SPACING_STEPS) {
            ui.horizontal(|ui| {
                ui.label(tr("Up to"));
                let r = ui
                    .add(
                        crate::workspace::drag(&mut step.letters)
                            .range(1..=99)
                            .clamp_existing_to_range(false)
                            .speed(0.05),
                    )
                    .on_hover_text(tr("The number of letters of the line, without spaces."));
                drag |= crate::number_field::dragging(&r);
                ui.label(tr("letters"));
                let r = ui.add(
                    crate::workspace::drag(&mut step.spacing_mm)
                        .range(-5.0..=50.0)
                        .clamp_existing_to_range(false)
                        .speed(0.05)
                        .length(),
                );
                drag |= crate::number_field::dragging(&r);
                let trash = ui.small_button(egui_phosphor::regular::TRASH);
                if crate::a11y::named(trash, tr("Remove"))
                    .on_hover_text(tr("Remove"))
                    .clicked()
                {
                    remove = Some(i);
                }
            });
        }
        if ui
            .add_enabled(count < MAX_SPACING_STEPS, egui::Button::new(tr("Add line")).small())
            .clicked()
        {
            let last = table[count - 1];
            table.push(SpacingStep {
                letters: last.letters.saturating_add(3).min(99),
                ..last
            });
        }
    });
    if let Some(i) = remove {
        table.remove(i);
    }
    drag
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_of_a_badge_goes_in_three_fields_and_back() {
        for text in ["", "TOP", "TOP\nBOTTOM", "TOP\nMID\nBOTTOM", "A\n1\n2\nB", "A\nB\n"] {
            let (a, b, c) = badge_parts(text);
            assert_eq!(badge_text(&a, &b, &c), text);
        }
        // No middle: the bottom line stays at the bottom.
        assert_eq!(badge_text("A", "", "B"), "A\nB");
        assert_eq!(badge_parts("A\nB").2, "B");
    }

    use emb_geom::{BBox, Point};
    use emb_model::{FontRef, ObjectId, ObjectKind};

    use crate::lettering::LetteringDialog;
    use crate::test_util::Harness;

    fn lettering(h: &Harness, id: ObjectId) -> Lettering {
        match &h.st.doc.design().object(id).unwrap().kind {
            ObjectKind::Lettering(l) => (**l).clone(),
            _ => panic!(),
        }
    }

    fn line_box(l: &Lettering, line: usize) -> BBox {
        l.letters
            .iter()
            .filter(|x| x.line == line)
            .flat_map(|x| &x.parts)
            .filter_map(|p| p.control_bbox())
            .reduce(BBox::union)
            .unwrap()
    }

    /// The done-when of P27 Milestone 3: the command makes a badge in the
    /// middle of the hoop, one object and one undo step; new texts keep the
    /// three lines in their places.
    #[test]
    fn a_badge_from_the_command_keeps_its_places() {
        let mut h = Harness::empty();
        h.st.badge_lettering();
        let mut d = h.st.lettering_dialog.take().unwrap();
        assert!(d.badge);
        d.font = FontRef::embroidery("Block Sans", "");
        for text in ["F", "FIRE", "FIRE\n7", "FIRE\n7\nTOWN"] {
            d.text = text.into();
            h.st.preview_lettering(&mut d);
        }
        h.st.finish_lettering(d, true);
        assert_eq!(h.st.doc.undo_len(), 1);
        let id = h.id(0);
        let first = lettering(&h, id);
        let c = h.st.doc.design().hoop.center;
        assert!(line_box(&first, 1).center().distance(c) < 1.0);
        assert!(line_box(&first, 0).max.y < c.y && line_box(&first, 2).min.y > c.y);
        // The hoop has room for all of it.
        let hoop = h.st.hoop_outline(0.0).unwrap().control_bbox().unwrap();
        assert!(hoop.contains_box(&h.st.doc.design().object(id).unwrap().control_bbox().unwrap()));
        // The text again, in the window for the object.
        h.st.selection.set(id);
        h.st.badge_lettering();
        let mut d = h.st.lettering_dialog.take().unwrap();
        assert!(d.badge && d.edit == Some(id));
        d.text = "VOLUNTEER FIRE\nENGINE 12\nSPRINGFIELD".into();
        h.st.finish_lettering(d, true);
        let second = lettering(&h, id);
        assert!(line_box(&second, 1).center().distance(c) < 1.0);
        for k in [0, 2] {
            let (a, b) = (line_box(&first, k), line_box(&second, k));
            assert!((a.center().x - b.center().x).abs() < 4.0, "{a:?} {b:?}");
            // The outer edge of the ring stays.
            let edge = |b: BBox| if k == 0 { b.min.y } else { b.max.y };
            assert!((edge(a) - edge(b)).abs() < 1.5, "{a:?} {b:?}");
        }
    }

    /// Normal lettering becomes a badge at its place, as one undo step.
    #[test]
    fn selected_lettering_becomes_a_badge() {
        let mut h = Harness::empty();
        h.st.add_lettering(LetteringDialog::new(
            Point::new(-20.0, 5.0),
            "ONE\nTWO\nTHREE",
            FontRef::embroidery("Block Sans", ""),
            8.0,
        ));
        let id = h.id(0);
        let middle = lettering(&h, id).middle().unwrap();
        h.st.selection.set(id);
        h.st.badge_lettering();
        h.st.lettering_dialog = None;
        let l = lettering(&h, id);
        assert!(l.baseline.is_badge());
        assert!(l.placement.apply(Point::ZERO).distance(middle) < 1e-6);
        h.st.undo();
        assert!(lettering(&h, id).baseline.is_straight());
    }

    /// **Each line has a fixed length** starts at the length of the text,
    /// so the letters do not change until the length changes.
    #[test]
    fn a_fit_starts_at_the_length_of_the_text() {
        let mut h = Harness::empty();
        h.st.add_lettering(LetteringDialog::new(
            Point::ZERO,
            "Maximiliane",
            FontRef::embroidery("Block Sans", ""),
            14.0,
        ));
        let mut l = lettering(&h, h.id(0));
        let length = text_length(&l).unwrap();
        assert!((length - line_box(&l, 0).width()).abs() < 0.06);
        let before = line_box(&l, 0);
        l.fit = Some(Fit {
            length_mm: length,
            ..Fit::default()
        });
        assert!(crate::lettering::relayout(&mut h.st, &mut l));
        assert!((line_box(&l, 0).width() - before.width()).abs() < 0.07);
        l.baseline = Baseline::Circle {
            radius_mm: 60.0,
            clockwise: true,
        };
        assert!(crate::lettering::relayout(&mut h.st, &mut l));
        let round = text_length(&l).unwrap();
        assert!((round - length).abs() < 0.1 * length, "{round} {length}");
    }

    /// P27 Milestone 5: threads in turn for letters, words and lines.
    #[test]
    fn letters_words_and_lines_get_threads_in_turn() {
        let f = emb_letter::bundled::embroidery(emb_letter::bundled::DEFAULT_EMBROIDERY).unwrap();
        let mut l = Lettering::new(
            "ab c\nde",
            emb_letter::LetterSource::font_ref(&f),
            15.0,
            emb_geom::Point::ZERO,
        );
        emb_letter::relayout(&mut l, &f);
        let [own, red, blue] = [ThreadId(0), ThreadId(1), ThreadId(2)];
        let of = |l: &Lettering| -> Vec<u32> {
            l.letters
                .iter()
                .map(|x| l.edit(x.index).and_then(|e| e.thread).unwrap_or(own).0)
                .collect()
        };
        color_in_turn(&mut l, own, &[own, red, blue], ColorEach::Letter);
        assert_eq!(of(&l), [0, 1, 2, 0, 1]);
        color_in_turn(&mut l, own, &[red, own], ColorEach::Word);
        assert_eq!(of(&l), [1, 1, 0, 1, 1]);
        color_in_turn(&mut l, own, &[own, blue], ColorEach::Line);
        assert_eq!(of(&l), [0, 0, 0, 2, 2]);
        assert_eq!(l.edits.len(), 2, "no edit for the thread of the object");
        assert_eq!(letters_with(&l, 0, false), [0, 1]);
        assert_eq!(letters_with(&l, 0, true), [0, 1, 3]);
        // The threads go with the letters when the text changes.
        l.retarget_edits("ab c\nxde");
        l.text = "ab c\nxde".into();
        emb_letter::relayout(&mut l, &f);
        assert_eq!(of(&l), [0, 0, 0, 0, 2, 2]);
    }

    /// The review of P27: a field that does nothing is not there. Stacked text
    /// has no lines to justify or to sew from the right, and more texts keep
    /// their own baseline and their own cut.
    #[test]
    fn fields_that_do_nothing_are_not_there() {
        let mut h = Harness::empty();
        for y in [0.0, 40.0] {
            h.st.add_lettering(LetteringDialog::new(
                Point::new(0.0, y),
                "AB\nC",
                FontRef::embroidery("Block Sans", ""),
                14.0,
            ));
        }
        let (a, b) = (h.id(0), h.id(1));
        let texts = |h: &mut Harness| -> Vec<String> {
            // The panel alone, in two frames.
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            let mut list = Vec::new();
            for _ in 0..2 {
                let id = h.st.selection.ids()[0];
                let l = lettering(h, id);
                let mut out = ctx.run_ui(Default::default(), |ui| {
                    crate::lettering::properties(ui, &mut h.st, id, &l)
                });
                out.textures_delta.clear();
                list = crate::test_util::reader_nodes(&out).into_iter().map(|n| n.0).collect();
            }
            list
        };
        let has = |list: &[String], t: &str| list.iter().any(|x| x.contains(t));
        h.st.selection.set(a);
        let one = texts(&mut h);
        for t in ["Baseline", "Sew round objects in front", "Justified"] {
            assert!(has(&one, t), "{t}: {one:?}");
        }
        h.st.selection.set_all(vec![a, b]);
        let two = texts(&mut h);
        assert!(has(&two, "Kerning"), "{two:?}");
        for t in ["Baseline", "Sew round objects in front"] {
            assert!(!has(&two, t), "{t}: {two:?}");
        }
        h.st.doc.edit("stacked", |d| {
            if let Some(ObjectKind::Lettering(l)) = d.object_mut(a).map(|o| &mut o.kind) {
                l.direction = emb_model::TextDirection::ALL[1];
            }
        });
        h.st.selection.set(a);
        assert!(!has(&texts(&mut h), "Justified"));
    }

    /// The review of P27: Break Apart gives the parts that sew, in their order
    /// and with their threads, and Convert to Vector one vector for each thread.
    #[test]
    fn the_threads_of_the_letters_go_with_break_apart_and_vectors() {
        let mut h = Harness::empty();
        h.st.add_lettering(LetteringDialog::new(
            Point::ZERO,
            "Hamburg",
            FontRef::embroidery("Block Sans", ""),
            15.0,
        ));
        let id = h.id(0);
        let red = h.st.doc.edit("red", |d| {
            let red = d.add_thread("Red", emb_model::Rgb(200, 20, 40));
            if let Some(ObjectKind::Lettering(l)) = d.object_mut(id).map(|o| &mut o.kind) {
                l.edit_mut(1).thread = Some(red);
                l.satin = emb_model::SatinParams::with_pattern(emb_model::ColumnPattern::Zigzag);
                l.apply_params();
            }
            red
        });
        let own = h.st.doc.design().object(id).unwrap().thread;
        h.st.selection.set(id);
        h.st.break_apart();
        let d = h.st.doc.design();
        assert!(!d.objects().iter().any(|o| matches!(o.kind, ObjectKind::Running { .. })));
        let mut threads: Vec<_> = d.objects().iter().map(|o| o.thread).collect();
        threads.dedup();
        assert_eq!(threads, [own, red]);
        h.st.undo();
        h.st.selection.set(id);
        h.st.convert_to_vectors();
        let fills: Vec<_> = (h.st.doc.design().objects().iter())
            .map(|o| match &o.kind {
                ObjectKind::Vector { style, .. } => style.fill,
                _ => None,
            })
            .collect();
        assert_eq!(fills.len(), 2);
        assert_eq!(fills[1], Some(emb_model::Rgb(200, 20, 40)));
        assert_ne!(fills[0], fills[1]);
    }
}
