//! The Blends window (P5 Milestone 7; P31 Milestone 7, ADR 0327): the
//! ready-made blends, the blends of the user, a blend of two colors, and the
//! layers of the selected blend. It shows how many stitches, trims and
//! colors a blend has, next to the shape in one color.

use std::path::PathBuf;
use std::sync::{Arc, mpsc};

use eframe::egui::{self, Color32};
use emb_model::blend::{Densities, MAX_DENSITY, MAX_LAYERS, blends, share_out};
use emb_model::{Blend, BlendThreads, Design, MergeKey, ObjectId, ThreadId};

use crate::app::AppState;
use crate::i18n::{fill, tr};
use crate::item_pictures;
use crate::user_items;

/// The stitches, the trims and the color blocks of a plan.
pub type Counts = (usize, usize, usize);

/// The counts of the shape in one color and of the blend, made on a thread.
#[derive(Default)]
pub struct Numbers {
    key: Option<u64>,
    counts: Option<(Counts, Counts)>,
    job: Option<(u64, mpsc::Receiver<(Counts, Counts)>)>,
}

/// The state of the window.
#[derive(Debug, Clone, Default)]
pub struct BlendsWindow {
    pub open: bool,
    /// The thread of the second color of a blend of two colors.
    pub(crate) second: Option<ThreadId>,
    /// The blend of the list that is chosen.
    pick: Option<Blend>,
    /// The file of `pick`, for a blend of the user.
    file: Option<PathBuf>,
    /// Use the nearest threads of the design.
    of_design: bool,
    name: String,
    /// The file that the first click on Delete named.
    asked: Option<std::path::PathBuf>,
}

impl BlendsWindow {
    /// Another design is in front: its threads have other numbers.
    pub(crate) fn design_changed(&mut self) {
        self.second = None;
    }

    fn threads(&self) -> BlendThreads {
        if self.of_design {
            BlendThreads::OfTheDesign
        } else {
            BlendThreads::OfTheBlend
        }
    }
}

/// The two densities of a blend of two colors.
const TWO: [Densities; 2] = [[100.0, 75.0, 50.0, 25.0, 0.0], [0.0, 25.0, 50.0, 75.0, 100.0]];

impl AppState {
    /// The blend that the selection is in: its number and its layers in sew
    /// order. With objects of more than one blend, the blend of the first
    /// selected layer.
    pub fn selected_blend(&self) -> Option<(u32, Vec<ObjectId>)> {
        let d = self.doc.design();
        // (The blends are found one time: a design can have thousands of
        // objects.)
        let known = d.blend_ids();
        let mut of = self.selection.ids().iter().filter_map(|id| d.object(*id)?.blend);
        let b = of.find(|b| known.contains(b))?;
        Some((b, d.blend_layers(b)))
    }

    /// The object that a blend is made of: the first layer of the selected
    /// blend, or the one selected object.
    fn blend_target(&self) -> Option<ObjectId> {
        let id = match self.selected_blend() {
            // (In a file, a layer can have a type that cannot share rows.)
            Some((_, layers)) => {
                let d = self.doc.design();
                let takes = |id: &&ObjectId| d.object(**id).is_some_and(|o| o.kind.takes_blend());
                *layers.iter().find(takes)?
            }
            None => self.selection.single()?,
        };
        if self.selected_blend().is_some_and(|(_, l)| self.locked_blend(&l)) {
            return None;
        }
        let o = self.doc.design().object(id)?;
        (!o.locked && o.kind.takes_blend()).then_some(id)
    }

    fn no_blend(&mut self) -> bool {
        let d = self.doc.design();
        let ids = match self.selected_blend() {
            Some((_, layers)) => layers,
            None => self.selection.single().into_iter().collect(),
        };
        if ids.iter().any(|id| d.object(*id).is_some_and(|o| o.locked)) {
            self.message = tr("The object, or a layer of its blend, is locked. Unlock it first.").into();
            return false;
        }
        self.message = tr(
            "Select one satin column, or one fill whose stitches are rows or rings (not Maze or Stipple, for example).",
        )
        .into();
        false
    }

    /// Makes a two-color blend of the selected fill or satin column: the
    /// object goes from dense to open, and a copy in `second` above it from
    /// open to dense. One undo step.
    pub fn make_blend(&mut self, second: ThreadId) -> bool {
        let d = self.doc.design();
        let Some(id) = self.blend_target() else {
            return self.no_blend();
        };
        if d.thread(second).is_none() {
            self.message = tr("Choose the second color.").into();
            return false;
        }
        let Some(first) = d.object(id).map(|o| o.thread) else {
            return false;
        };
        if self.refuse_linked(&[id]) {
            return false;
        }
        let ids = self
            .doc
            .edit(tr("Color blend"), |d| d.make_blend(id, &[first, second], &TWO));
        self.selection.set_all(ids.unwrap_or_default());
        true
    }

    /// Makes the blend `blend` of the selected object, or changes the
    /// selected blend to it. One undo step.
    pub fn use_blend(&mut self, blend: &Blend, threads: BlendThreads) -> bool {
        let Some(id) = self.blend_target() else {
            return self.no_blend();
        };
        if self.refuse_linked(&[id]) {
            return false;
        }
        let label = fill("Blend {}", &[&crate::i18n::tr(&blend.name)]);
        let Some(ids) = self.doc.edit(label, |d| d.apply_blend(id, blend, threads)) else {
            return false;
        };
        self.selection.set_all(ids);
        true
    }

    /// Adds a layer on top of the selected blend. One undo step.
    pub fn add_blend_layer(&mut self) {
        let Some((g, layers)) = self.selected_blend().filter(|(_, l)| l.len() < MAX_LAYERS) else {
            return;
        };
        if self.locked_blend(&layers) {
            return;
        }
        let new = self.doc.edit(tr("Add blend layer"), |d| d.add_blend_layer(g));
        if let Some(new) = new {
            self.selection.set(new);
        }
    }

    pub(crate) fn locked_blend(&self, layers: &[ObjectId]) -> bool {
        let d = self.doc.design();
        layers.iter().any(|id| d.object(*id).is_none_or(|o| o.locked))
    }

    /// The counts of the target in one color and as a blend: the selected
    /// blend, or `pick` made of the selected object. `None` while a thread
    /// makes them.
    fn blend_counts(&mut self, ctx: &egui::Context, pick: Option<&Blend>) -> Option<(Counts, Counts)> {
        use std::hash::{Hash, Hasher};
        let id = self.blend_target()?;
        let layers = self.selected_blend().map(|(_, l)| l);
        let d = self.doc.design();
        let threads = self.blends.threads();
        let ids = layers.clone().unwrap_or_else(|| vec![id]);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for id in &ids {
            d.object(*id).map(|o| (o.id.0, o.revision, o.thread.0)).hash(&mut h);
        }
        d.threads.len().hash(&mut h);
        (threads == BlendThreads::OfTheBlend).hash(&mut h);
        pick.map(|b| serde_json::to_string(b).unwrap_or_default()).hash(&mut h);
        let key = h.finish();
        let n = &mut self.blend_numbers;
        if let Some((k, rx)) = &n.job {
            match rx.try_recv() {
                Ok(c) => {
                    n.key = Some(*k);
                    n.counts = Some(c);
                    n.job = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    // It failed: not again for the same object.
                    n.key = Some(*k);
                    n.counts = None;
                    n.job = None;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if n.key == Some(key) {
            return n.counts;
        }
        // One job at a time: the next one starts when it is done.
        if n.job.is_none() {
            let only = |ids: &[ObjectId]| {
                let mut d = d.clone();
                let others: Vec<ObjectId> = d.objects().iter().map(|o| o.id).filter(|i| !ids.contains(i)).collect();
                for o in others {
                    d.remove_object(o);
                }
                d
            };
            let mut plain = only(&[id]);
            if let Some(o) = plain.object_mut(id)
                && layers.is_some()
            {
                o.kind.set_share(None);
            }
            let mut blend = only(&ids);
            if let Some(b) = pick {
                blend.apply_blend(id, b, threads);
            }
            let options = self.plan_options();
            let counts = move |d: &Design| {
                let s = emb_stitch::build_plan(d, &options, &mut Default::default()).stitches;
                (s.stitch_count(), s.trim_count(), s.color_count())
            };
            let (tx, rx) = mpsc::channel();
            let repaint = ctx.clone();
            let work = move || {
                tx.send((counts(&plain), counts(&blend))).ok();
                repaint.request_repaint();
            };
            let thread = std::thread::Builder::new()
                .name("blend-counts".into())
                .stack_size(crate::resources::JOB_STACK);
            if self.stitch_tiles.sync {
                work();
            } else if thread.spawn(work).is_err() {
                return None;
            }
            self.blend_numbers.job = Some((key, rx));
            if self.stitch_tiles.sync {
                return self.blend_counts(ctx, pick);
            }
        }
        None
    }

    /// Selects the object of a blend in the place of a layer that went.
    pub fn select_joined_blends(&mut self) {
        let news = self.doc.blend_news();
        if !news.places.is_empty() {
            let ids = news.now(self.selection.ids());
            if ids != self.selection.ids() {
                self.selection.set_all(ids);
            }
        }
    }

    /// Adds what the last changes did to blends to the message.
    pub fn show_blend_news(&mut self) {
        self.select_joined_blends();
        let news = self.doc.take_blend_news();
        let mut lines = Vec::new();
        if news.joined > 0 {
            lines.push(tr("The blend is one object now, in the color of its first layer: its layers cannot share rows any more.").to_string());
        }
        if news.lost_colors > 0 {
            lines.push(fill(
                "Color changes at a stitch that went with a layer: {}.",
                &[&news.lost_colors],
            ));
        }
        for l in lines {
            self.message = format!("{} {l}", self.message).trim().to_string();
        }
    }

    fn counts_line(&mut self, ui: &mut egui::Ui, pick: Option<&Blend>) {
        let text = match self.blend_counts(ui.ctx(), pick) {
            Some((one, b)) => fill(
                "In one color: {} stitches, trims: {}. Blend: {} stitches, trims: {}, colors: {}.",
                &[&one.0, &one.1, &b.0, &b.1, &b.2],
            ),
            None => tr("Counting the stitches…").into(),
        };
        ui.weak(text).on_hover_text(tr(crate::words::BLEND_COUNTS_HELP));
    }
}

/// The rows of a blend as a picture: the first row is at the top.
fn swatch(painter: &egui::Painter, rect: egui::Rect, b: &Blend) {
    let n = 26;
    let h = rect.height() / n as f32;
    for (k, c) in b.rows(n).into_iter().enumerate() {
        if let Some(c) = c {
            let top = rect.top() + k as f32 * h;
            let row = egui::Rect::from_min_size(egui::pos2(rect.left(), top), egui::vec2(rect.width(), h));
            painter.rect_filled(row, 0.0, Color32::from_rgb(c.0, c.1, c.2));
        }
    }
}

/// The ready-made blends and the blends of the user.
fn gallery(ui: &mut egui::Ui, w: &mut BlendsWindow, mine: &user_items::Items<Blend>) {
    let mut cells = |ui: &mut egui::Ui, salt: &str, all: &[(&Blend, Option<&PathBuf>)]| {
        egui::Grid::new(salt).spacing([6.0, 6.0]).show(ui, |ui| {
            for (i, (b, file)) in all.iter().enumerate() {
                let on = w.pick.as_ref() == Some(b) && w.file.as_ref() == *file;
                if item_pictures::cell(ui, on, &b.name, |p, rect, _| swatch(p, rect, b)).clicked() {
                    w.pick = Some((*b).clone());
                    w.file = file.cloned();
                }
                if (i + 1) % item_pictures::columns(ui) == 0 {
                    ui.end_row();
                }
            }
        });
    };
    egui::ScrollArea::vertical()
        .id_salt("blend_list")
        .max_height(230.0)
        .show(ui, |ui| {
            if !mine.is_empty() {
                ui.strong(tr("My Blends"));
                cells(
                    ui,
                    "blends mine",
                    &mine.iter().map(|(b, f)| (b, Some(f))).collect::<Vec<_>>(),
                );
                ui.separator();
            }
            let all = blends();
            cells(ui, "blends", &all.iter().map(|b| (b, None)).collect::<Vec<_>>());
        });
}

/// The Blends window.
pub fn window(ctx: &egui::Context, st: &mut AppState) {
    if !st.blends.open {
        return;
    }
    let mut open = true;
    let mine: Arc<user_items::Items<Blend>> = user_items::cached::<Blend>(ctx);
    let selected = st.selected_blend();
    let height = crate::dock::list_height(st.canvas_rect, 660.0);
    crate::dock::docked(
        crate::kit::Window::new(tr("Blends")).id(egui::Id::new("Blends")),
        ctx,
        egui::Id::new("Blends"),
        st.canvas_rect,
    )
    .open(&mut open)
    .resizable(false)
    .default_width(400.0)
    .default_height(height)
    .show(ctx, |ui| {
        // Eight layers and the list are higher than a small screen.
        egui::ScrollArea::vertical().max_height(height).show(ui, |ui| {
            if let Some((g, layers)) = &selected {
                layers_ui(ui, st, *g, layers);
                ui.separator();
                crate::stitch_control::folded(ui, tr("Change to another blend"), "blend_change")
                    .show(ui, |ui| choose(ui, st, &mine));
            } else {
                ui.label(tr("Select one fill or satin column, and choose a blend."))
                    .on_hover_text(tr(crate::words::BLEND_HELP));
                choose(ui, st, &mine);
                ui.separator();
                two_colors(ui, st);
            }
            files(ui, st, selected.as_ref().map(|(_, l)| l.as_slice()));
        });
    });
    st.blends.open = open;
}

/// The list of the blends and the button that makes one.
fn choose(ui: &mut egui::Ui, st: &mut AppState, mine: &user_items::Items<Blend>) {
    gallery(ui, &mut st.blends, mine);
    ui.checkbox(&mut st.blends.of_design, tr("Nearest threads of the design"))
        .on_hover_text(tr(
            "On: each color of the blend is the nearest thread that the design has. Off: a color that the design does not have is a new thread.",
        ));
    let pick = st.blends.pick.clone();
    let can = pick.is_some() && st.blend_target().is_some();
    if can {
        st.counts_line(ui, pick.as_ref());
    }
    if crate::kit::main_button(ui, can, tr("Make Color Blend")).clicked()
        && let Some(b) = pick
    {
        let threads = st.blends.threads();
        st.use_blend(&b, threads);
    }
}

/// A blend of the color of the object and one more thread of the design.
fn two_colors(ui: &mut egui::Ui, st: &mut AppState) {
    let threads = st.doc.design().threads.clone();
    // A thread of another design, or one that went, is no choice.
    let mut second = st
        .blends
        .second
        .filter(|id| threads.iter().any(|t| t.id == *id))
        .or_else(|| threads.get(1).map(|t| t.id));
    crate::kit::row(ui, |ui| {
        crate::kit::field(ui, tr("Second color"));
        egui::ComboBox::from_id_salt("blend_second")
            .selected_text(
                second
                    .and_then(|id| threads.iter().find(|t| t.id == id))
                    .map_or(tr("(choose)").to_string(), |t| t.name.clone()),
            )
            .show_ui(ui, |ui| {
                for t in &threads {
                    ui.selectable_value(&mut second, Some(t.id), &t.name);
                }
            });
        let can = second.is_some() && st.blend_target().is_some();
        if ui
            .add_enabled(can, egui::Button::new(tr("Blend Two Colors")))
            .on_hover_text(tr("From the color of the object to the second color."))
            .clicked()
            && let Some(t) = second
        {
            st.make_blend(t);
        }
    });
    st.blends.second = second;
}

/// The layers of the selected blend: color, densities and order.
fn layers_ui(ui: &mut egui::Ui, st: &mut AppState, g: u32, layers: &[ObjectId]) {
    let threads = st.doc.design().threads.clone();
    let locked = st.locked_blend(layers);
    crate::kit::row(ui, |ui| {
        ui.label(fill("Blend with {} layers (first sews first).", &[&(layers.len())]));
        let (rect, _) = ui.allocate_exact_size(egui::vec2(60.0, 40.0), egui::Sense::hover());
        swatch(ui.painter(), rect, &st.doc.design().blend_of(layers));
    });
    st.counts_line(ui, None);
    let d = st.doc.design();
    let mut densities: Vec<Densities> = (layers.iter())
        .map(|id| d.object(*id).map_or([100.0; 5], |o| o.kind.blend_densities()))
        .collect();
    let mut action: Option<(usize, &str)> = None;
    let (mut changed, mut stop) = (false, false);
    ui.add_enabled_ui(!locked, |ui| {
        for (i, id) in layers.iter().enumerate() {
            let Some(old) = st.doc.design().object(*id).map(|o| o.thread) else {
                continue;
            };
            let mut thread = old;
            ui.separator();
            crate::kit::row(ui, |ui| {
                ui.strong(fill("Layer {}", &[&(i + 1)]));
                egui::ComboBox::from_id_salt(("blend_thread", i))
                    .selected_text(threads.iter().find(|t| t.id == thread).map_or("", |t| t.name.as_str()))
                    .show_ui(ui, |ui| {
                        for t in &threads {
                            ui.selectable_value(&mut thread, t.id, &t.name);
                        }
                    });
                if i > 0 && ui.small_button(tr("Up")).clicked() {
                    action = Some((i - 1, "swap"));
                }
                if i + 1 < layers.len() && ui.small_button(tr("Down")).clicked() {
                    action = Some((i, "swap"));
                }
                if layers.len() > 2 && ui.small_button(tr("Remove")).clicked() {
                    action = Some((i, "remove"));
                }
            });
            crate::kit::row(ui, |ui| {
                ui.label(tr("Density"))
                    .on_hover_text(tr(crate::words::BLEND_DENSITY_HELP));
                for (k, v) in densities[i].iter_mut().enumerate() {
                    let before = *v;
                    let r = ui
                        .add(
                            crate::workspace::drag(v)
                                .range(0.0..=MAX_DENSITY)
                                .speed(1.0)
                                .fixed_decimals(0)
                                .suffix(" %"),
                        )
                        .on_hover_text(place_name(k));
                    // Only a real change is an edit.
                    changed |= r.changed() && (*v - before).abs() > 1e-6;
                    stop |= r.drag_stopped() || r.lost_focus();
                }
            });
            if thread != old {
                st.doc.edit(tr("Change blend color"), |d| {
                    if let Some(obj) = d.object_mut(*id) {
                        obj.thread = thread;
                    }
                });
            }
        }
        ui.separator();
        let sums: Densities = std::array::from_fn(|k| densities.iter().map(|d| d[k]).sum());
        crate::kit::row(ui, |ui| {
            let texts: Vec<String> = sums.iter().map(|s| format!("{s:.0} %")).collect();
            ui.weak(fill("Together: {}", &[&texts.join(" · ")]))
                .on_hover_text(tr(crate::words::BLEND_SUM_HELP));
            let even = sums.iter().all(|s| (s - 100.0).abs() < 0.5);
            if ui
                .add_enabled(!even, egui::Button::new(tr("Make 100 %")).small())
                .on_hover_text(tr(
                    "Changes the densities so that they are 100 % together at each place: no open rows and no rows with two colors.",
                ))
                .clicked()
            {
                densities = share_out(&densities);
                (changed, stop) = (true, true);
            }
        });
        let more = egui::Button::new(tr("Add layer"));
        if ui.add_enabled(layers.len() < MAX_LAYERS, more).clicked() {
            action = Some((0, "add"));
        }
    });
    if changed {
        st.doc
            .edit_merged(tr("Change blend density"), MergeKey::new(format!("{g}:blend")), |d| {
                d.set_blend(layers, &densities);
            });
    }
    if stop {
        st.doc.end_merge();
    }
    match action {
        Some((_, "add")) => st.add_blend_layer(),
        Some((i, "remove")) => {
            st.doc
                .edit(tr("Remove blend layer"), |d| d.remove_blend_layer(layers, i));
        }
        Some((i, _)) => {
            st.doc.edit(tr("Move blend layer"), |d| d.swap_blend_layers(layers, i));
        }
        None => {}
    }
}

fn place_name(k: usize) -> &'static str {
    match k {
        0 => tr("At the start"),
        1 => tr("At a quarter"),
        2 => tr("In the middle"),
        3 => tr("At three quarters"),
        _ => tr("At the end"),
    }
}

/// Saves the selected blend, and renames or deletes a blend of the user.
fn files(ui: &mut egui::Ui, st: &mut AppState, layers: Option<&[ObjectId]>) {
    let ctx = ui.ctx().clone();
    ui.separator();
    crate::kit::row(ui, |ui| {
        crate::kit::field(ui, tr("Name"));
        ui.add(egui::TextEdit::singleline(&mut st.blends.name).desired_width(180.0));
    });
    let mut done = None;
    crate::kit::row(ui, |ui| {
        let save = egui::Button::new(tr("Save as My Blend"));
        if ui
            .add_enabled(layers.is_some(), save)
            .on_hover_text(tr(
                "Keeps the colors and the densities of the selected blend, for other shapes and designs.",
            ))
            .clicked()
            && let Some(l) = layers
        {
            let b = st.doc.design().blend_of(l);
            done = Some(save_blend(b, &st.blends.name));
        }
        let name = st.blends.name.clone();
        if let Some(file) = st.blends.file.clone() {
            if ui.button(tr("Rename")).clicked() {
                let r = user_items::rename::<Blend>(&file, &name);
                if let Ok(new) = &r {
                    st.blends.pick = user_items::read(new);
                    st.blends.file = Some(new.clone());
                }
                done = Some(r.map(|_| fill("Renamed to {}.", &[&name.trim()])));
            }
            let help = tr("Delete the selected one from your folder. Designs keep their copy.");
            if user_items::delete_button(ui, &mut st.blends.asked, Some(&file), help) {
                let gone = emb_geom::fs::remove_file(&file).map_err(|e| e.to_string());
                let of = st.blends.pick.take().map_or(String::new(), |b| b.name);
                st.blends.file = None;
                done = Some(gone.map(|()| fill("{} deleted.", &[&of])));
            }
        }
    });
    ui.weak(tr("My Assets exports them as files, to share them."));
    if let Some(r) = done {
        user_items::forget::<Blend>(&ctx);
        st.message = r.unwrap_or_else(|e| e);
    }
}

fn save_blend(b: Blend, name: &str) -> Result<String, String> {
    if !b.is_sound() {
        return Err(tr("A blend needs 2 to 8 layers, each with some density.").into());
    }
    let dir = user_items::dir::<Blend>().ok_or(tr("There is no folder for your files."))?;
    user_items::save_in(&dir, b, name).map(|_| fill("{} is in My Assets.", &[&name.trim()]))
}

#[cfg(test)]
mod tests {
    use emb_geom::{BBox, Path, Point};
    use emb_model::{FillParams, FillPattern, ObjectKind, Underlay};

    use super::*;
    use crate::test_util::Harness;

    fn a_fill(h: &mut Harness) -> (ObjectId, ThreadId) {
        h.st.doc.edit("Add", |d| {
            let a = d.add_thread("Red", emb_model::Rgb(200, 0, 0));
            let b = d.add_thread("Gold", emb_model::Rgb(230, 170, 30));
            let kind = ObjectKind::Fill {
                outer: Path::rect(BBox::new(Point::ZERO, Point::new(40.0, 30.0))),
                holes: Vec::new(),
                params: FillParams::default(),
            };
            (d.add_object(a, kind), b)
        })
    }

    fn draw(h: &mut Harness) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, crate::test_util::SCREEN)),
            ..Default::default()
        };
        let st = &mut h.st;
        let mut out = h.ctx.run_ui(input, |ui| window(ui.ctx(), st));
        out.textures_delta.clear();
    }

    fn densities(h: &Harness) -> Vec<Densities> {
        let d = h.st.doc.design();
        let (_, l) = h.st.selected_blend().unwrap();
        l.iter().map(|i| d.object(*i).unwrap().kind.blend_densities()).collect()
    }

    /// The first layer has the underlay, the others have none.
    fn underlay_is_in_the_first(h: &Harness) {
        let d = h.st.doc.design();
        for (i, id) in h.st.selected_blend().unwrap().1.iter().enumerate() {
            let ObjectKind::Fill { params, .. } = &d.object(*id).unwrap().kind else {
                panic!()
            };
            assert_eq!(params.underlay != Underlay::None, i == 0, "{i}");
        }
    }

    /// Two blends and a plain fill in one group: the window has the layers of
    /// one blend, and another blend for it keeps the rest.
    #[test]
    fn a_group_with_two_blends_has_two_blends() {
        let mut h = Harness::empty();
        let (first, _) = a_fill(&mut h);
        let copies = h.st.doc.edit("more", |d| {
            [60.0, 120.0].map(|x| d.duplicate_objects(&[first], emb_geom::Point::new(x, 0.0))[0])
        });
        let all = emb_model::blend::blends();
        let mut ids = vec![copies[1]];
        for id in [first, copies[0]] {
            h.st.selection.set(id);
            assert!(h.st.use_blend(&all[0], emb_model::BlendThreads::OfTheBlend));
            ids.extend(h.st.selection.ids().to_vec());
        }
        h.st.selection.set_all(ids.clone());
        h.st.group_selection();
        let (_, layers) = h.st.selected_blend().unwrap();
        assert_eq!(layers.len(), 2);
        let kept: Vec<_> = ids.iter().copied().filter(|i| !layers.contains(i)).collect();
        assert_eq!(kept.len(), 3);
        assert!(h.st.use_blend(&all[14], emb_model::BlendThreads::OfTheBlend));
        let d = h.st.doc.design();
        assert!(kept.iter().all(|i| d.object(*i).is_some()));
        assert_eq!(d.objects().len(), 6);
    }

    #[test]
    fn a_blend_inside_an_object_stays_there() {
        let mut h = Harness::empty();
        let (guest, second) = a_fill(&mut h);
        let host = h.st.doc.edit("in", |d| {
            let b = d.bbox_of(&[guest]).unwrap().expand(5.0);
            let kind = ObjectKind::Fill {
                outer: Path::rect(b),
                holes: Vec::new(),
                params: Default::default(),
            };
            let host = d.add_object(d.objects()[0].thread, kind);
            assert_eq!(d.insert_into(host, emb_model::StitchPlace::at(b.center()), &[guest]), 1);
            host
        });
        h.st.selection.set(guest);
        assert!(h.st.make_blend(second));
        h.st.add_blend_layer();
        let inside = h.st.doc.design().inserted();
        assert_eq!(inside.len(), 3);
        assert!(inside.values().all(|i| i.host == host));
    }

    #[test]
    fn a_two_color_blend_and_more_layers() {
        let mut h = Harness::empty();
        h.st.stitch_tiles.sync = true;
        let (id, second) = a_fill(&mut h);
        h.st.selection.set(id);
        assert!(h.st.make_blend(second));
        let (_, layers) = h.st.selected_blend().unwrap();
        assert_eq!(densities(&h), TWO);
        let d = h.st.doc.design();
        assert_eq!(d.object(layers[1]).unwrap().thread, second);
        assert_eq!(d.blend_ids().len(), 1);
        h.st.add_blend_layer();
        let three = densities(&h);
        assert_eq!(three.len(), 3);
        underlay_is_in_the_first(&h);
        let full = |all: &[Densities]| {
            for k in 0..5 {
                let sum: f64 = all.iter().map(|d| d[k]).sum();
                assert!((sum - 100.0).abs() < 1e-6, "{all:?}");
            }
        };
        full(&three);
        // The window draws for a blend and for a plain fill, with no edit.
        h.st.blends.open = true;
        let before = h.st.doc.undo_len();
        draw(&mut h);
        draw(&mut h);
        assert_eq!(h.st.doc.undo_len(), before, "{:?}", h.st.doc.undo_label());
        // The first layer goes down, and then a layer goes away.
        let (_, l) = h.st.selected_blend().unwrap();
        h.st.doc.edit("swap", |d| d.swap_blend_layers(&l, 0));
        assert_eq!(densities(&h)[1], three[0]);
        underlay_is_in_the_first(&h);
        let (_, l) = h.st.selected_blend().unwrap();
        h.st.selection.set(l[2]);
        h.st.doc.edit("remove", |d| d.remove_blend_layer(&l, 0));
        assert_eq!(densities(&h).len(), 2);
        full(&densities(&h));
        underlay_is_in_the_first(&h);
        h.st.selection.clear();
        let before = h.st.doc.undo_len();
        draw(&mut h);
        assert_eq!(h.st.doc.undo_len(), before);
        let mut n = 0;
        while h.st.doc.undo_label().is_some() {
            h.st.doc.undo();
            n += 1;
        }
        assert_eq!(n, 5);
    }

    #[test]
    fn a_ready_made_blend_and_its_counts() {
        let mut h = Harness::empty();
        h.st.stitch_tiles.sync = true;
        let (id, _) = a_fill(&mut h);
        h.st.selection.set(id);
        let b = blends().into_iter().find(|b| b.name == "Peacock").unwrap();
        let ctx = h.ctx.clone();
        let (one, planned) = h.st.blend_counts(&ctx, Some(&b)).unwrap();
        assert_eq!((one.2, planned.2), (1, 3));
        assert!(h.st.use_blend(&b, BlendThreads::OfTheBlend));
        // The counts before are the counts after.
        let after = h.st.blend_counts(&ctx, None).unwrap();
        assert_eq!(after, (one, planned));
        // Rows with one color each: about the thread of one color.
        assert!((planned.0 as f64) < one.0 as f64 * 1.15, "{one:?} {planned:?}");
        // To the shelf and back.
        let mine = h.st.doc.design().blend_of(&h.st.selected_blend().unwrap().1);
        let dir = std::env::temp_dir().join(format!("emb-my-blends-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        user_items::save_in(&dir, mine, "Mine").unwrap();
        let back = user_items::list_in::<Blend>(&dir).remove(0).0;
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!((back.name.as_str(), &back.layers), ("Mine", &b.layers));
        // Another one in its place: no more layers than it has.
        let two = &blends()[0];
        // A locked layer: nothing changes, and the message says why.
        let last = h.st.selected_blend().unwrap().1[2];
        let lock = |h: &mut Harness, on: bool| h.st.doc.edit("lock", |d| d.object_mut(last).unwrap().locked = on);
        lock(&mut h, true);
        assert!(!h.st.use_blend(two, BlendThreads::OfTheDesign));
        assert!(h.st.message.contains("locked"), "{}", h.st.message);
        assert_eq!(h.st.doc.design().objects().len(), 3);
        lock(&mut h, false);
        assert!(h.st.use_blend(two, BlendThreads::OfTheDesign));
        assert_eq!(h.st.selected_blend().unwrap().1.len(), 2);
        assert_eq!(h.st.doc.design().objects().len(), 2);
    }

    #[test]
    fn what_cannot_blend_stays_as_it_is() {
        let mut h = Harness::empty();
        let (id, second) = a_fill(&mut h);
        h.st.selection.set(id);
        // The window keeps such an id after a tab change.
        assert!(!h.st.make_blend(ThreadId(999)));
        h.st.doc.edit("Maze", |d| {
            if let Some(ObjectKind::Fill { params, .. }) = d.object_mut(id).map(|o| &mut o.kind) {
                params.pattern = FillPattern::Maze;
            }
        });
        let before = h.st.doc.undo_len();
        assert!(!h.st.make_blend(second));
        assert!(!h.st.message.is_empty());
        assert_eq!(h.st.doc.undo_len(), before);
    }
}
