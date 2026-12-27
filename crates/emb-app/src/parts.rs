//! A part of the design for the machine file and the output files (P28
//! Milestone 5, ADR 0276): the selected objects, or one decoration (the
//! embroidery or the rhinestones). The part keeps its place in the hoop,
//! so it sews where the whole design has it.

use std::sync::Arc;

use emb_model::{Design, ObjectId, ObjectKind};
use emb_stitch::StitchPlan;

use crate::app::AppState;
use crate::i18n::tr;

/// What goes into the files.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Part {
    #[default]
    All,
    Selection,
    Embroidery,
    Stones,
}

impl Part {
    pub const ALL: [Part; 4] = [Part::All, Part::Selection, Part::Embroidery, Part::Stones];

    pub fn label(self) -> &'static str {
        match self {
            Part::All => tr("Whole design"),
            Part::Selection => tr("Selected objects"),
            Part::Embroidery => tr("Only the embroidery"),
            Part::Stones => tr("Only the rhinestones"),
        }
    }

    /// The file names of the part: the word after `name`.
    pub fn file_name(self, name: &str) -> String {
        match self {
            Part::All => name.to_string(),
            Part::Selection => format!("{name} part"),
            Part::Embroidery => format!("{name} embroidery"),
            Part::Stones => format!("{name} stones"),
        }
    }
}

/// A part with its plan, and what it was made of.
pub struct MadePart {
    key: String,
    pub made: Arc<(Design, StitchPlan)>,
}

fn is_stones(k: &ObjectKind) -> bool {
    matches!(k, ObjectKind::Bling(_))
}

/// `d` with only the objects of `part`; `selected`: the selected objects.
fn design_of(d: &Design, part: Part, selected: &[ObjectId]) -> Design {
    let keep = |o: &emb_model::DesignObject| match part {
        Part::All => true,
        Part::Selection => selected.contains(&o.id),
        Part::Embroidery => !is_stones(&o.kind),
        Part::Stones => is_stones(&o.kind),
    };
    let gone: Vec<ObjectId> = d.objects().iter().filter(|o| !keep(o)).map(|o| o.id).collect();
    let mut out = d.clone();
    for id in gone {
        out.remove_object(id);
    }
    out
}

impl AppState {
    /// The part in the list of the output files (`Owner::part`): two
    /// selections of one design are two parts.
    pub fn part_key(&self, part: Part) -> String {
        match part {
            Part::All => String::new(),
            Part::Embroidery => "embroidery".into(),
            Part::Stones => "stones".into(),
            Part::Selection => {
                let mut ids = self.selection.ids().to_vec();
                ids.sort();
                format!("{ids:?}")
            }
        }
    }

    /// `true` if the design has `part`, and it is not the whole design.
    pub fn has_part(&self, part: Part) -> bool {
        let objects = self.doc.design().objects();
        match part {
            Part::All => true,
            Part::Selection => !self.selection.is_empty() && self.selection.ids().len() < objects.len(),
            Part::Embroidery | Part::Stones => {
                objects.iter().any(|o| is_stones(&o.kind)) && objects.iter().any(|o| o.kind.sews())
            }
        }
    }

    /// The design with only the objects of `part`, and its plan. It stays
    /// while the design and the selection do not change.
    pub fn design_part(&mut self, part: Part) -> Arc<(Design, StitchPlan)> {
        let options = self.plan_options();
        let ids = if part == Part::Selection {
            self.selection.ids().to_vec()
        } else {
            Vec::new()
        };
        let key = format!("{} {} {part:?} {ids:?} {options:?}", self.doc_id, self.doc.state_id());
        if let Some(m) = self.made_part.as_ref().filter(|m| m.key == key) {
            return m.made.clone();
        }
        let d = design_of(self.doc.design(), part, &ids);
        let plan = emb_stitch::build_plan(&d, &options, &mut emb_stitch::StitchCache::default());
        let made = Arc::new((d, plan));
        self.made_part = Some(MadePart {
            key,
            made: made.clone(),
        });
        made
    }
}

/// The choice of the part, if the design has one.
pub fn choice(ui: &mut eframe::egui::Ui, st: &AppState, id: &str, part: &mut Part) {
    // The selection can go while the window is open.
    if !st.has_part(*part) {
        *part = Part::All;
    }
    eframe::egui::ComboBox::from_id_salt(id)
        .selected_text(part.label())
        .width(200.0)
        .show_ui(ui, |ui| {
            for p in Part::ALL {
                ui.add_enabled_ui(st.has_part(p), |ui| {
                    ui.selectable_value(part, p, p.label());
                });
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use emb_model::{HoopCatalog, MachineCatalog, StitchKind};

    fn state() -> AppState {
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        st.start_on_machine("husqvarna_topaz20", None);
        st.add_sample_objects();
        st
    }

    #[test]
    fn a_part_sews_at_its_place_in_the_hoop() {
        let mut st = state();
        assert!(!st.has_part(Part::Stones) && !st.has_part(Part::Embroidery));
        st.selection.clear();
        assert!(!st.has_part(Part::Selection));
        let id = st.doc.design().objects()[3].id;
        st.selection.set(id);
        assert!(st.has_part(Part::Selection));
        let whole = st.plan_view().plan.clone();
        let made = st.design_part(Part::Selection);
        assert_eq!(made.0.objects().len(), 1);
        assert!(made.1.stitches.stitch_count() < whole.stitches.stitch_count());
        // Its box is the box of the object in the whole design.
        let span = whole.spans.iter().find(|s| s.object == id).unwrap();
        let of = |r: &[emb_model::StitchRecord]| {
            emb_geom::BBox::from_points(r.iter().filter(|r| r.kind == StitchKind::Stitch).map(|r| r.pos)).unwrap()
        };
        let (a, b) = (
            of(&whole.stitches.records[span.records.clone()]),
            of(&made.1.stitches.records),
        );
        assert!(a.center().distance(b.center()) < 0.5, "{a:?} {b:?}");
        // Made one time.
        assert!(Arc::ptr_eq(&made, &st.design_part(Part::Selection)));
        st.doc.edit("Notes", |d| d.notes = "x".into());
        assert!(!Arc::ptr_eq(&made, &st.design_part(Part::Selection)));
    }

    #[test]
    fn the_output_of_a_part_writes_no_project() {
        let mut st = state();
        let id = st.doc.design().objects()[0].id;
        st.selection.set(id);
        st.doc.edit("Stones", |d| {
            let t = d.threads[0].id;
            d.add_object(
                t,
                ObjectKind::Bling(Box::new(emb_model::Bling::new(
                    Default::default(),
                    emb_model::BlingLayout::Stones {
                        points: vec![emb_geom::Point::ZERO],
                    },
                ))),
            );
        });
        let dir = std::env::temp_dir().join(format!("emb-part-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for part in [Part::Selection, Part::Embroidery, Part::Stones] {
            st.queue_output_part(&dir, "rose", part).unwrap();
            st.wait_jobs();
        }
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|f| f.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert!(!names.iter().any(|n| n.ends_with(".embproj")), "{names:?}");
        assert!(names.contains(&"rose part.vp3".into()) && names.contains(&"rose embroidery.vp3".into()));
        assert!(names.contains(&"rose stones template.svg".into()) && !names.contains(&"rose stones.vp3".into()));
        assert!(
            st.file_path.is_none() && st.doc.is_modified(),
            "the design is not saved"
        );
        // The machine file alone.
        let file = dir.join("one.dst");
        st.export_part_to(&file, crate::export::Format::Dst, Part::Selection)
            .unwrap();
        let one = emb_library::read_machine_file(&file).unwrap();
        assert_eq!(one.color_count(), 1);
        assert!(!dir.join("one.embproj").exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A selected object that sews inside another one sews alone when its
    /// host is not in the part, and a host sews without the objects in it.
    #[test]
    fn a_part_of_objects_in_objects() {
        let mut st = state();
        let ids: Vec<ObjectId> = st.doc.design().objects().iter().map(|o| o.id).collect();
        let (host, guest) = (ids[0], ids[1]);
        let at = st.doc.design().bbox_of(&[host]).unwrap().center();
        st.doc.edit("In", |d| {
            assert_eq!(d.insert_into(host, emb_model::StitchPlace::at(at), &[guest]), 1);
        });
        let whole = st.plan_view().plan.clone();
        for (one, spans) in [(guest, 1), (host, 1)] {
            st.selection.set(one);
            let made = st.design_part(Part::Selection);
            assert!(made.0.inserted().is_empty());
            let of: Vec<ObjectId> = made.1.spans.iter().map(|s| s.object).collect();
            assert_eq!(of, vec![one; spans]);
            assert!(made.1.stitches.stitch_count() > 20);
            assert!(made.1.stitches.stitch_count() < whole.stitches.stitch_count());
        }
        // The two together are as in the design.
        st.selection.set_all([host, guest]);
        let made = st.design_part(Part::Selection);
        assert_eq!(made.0.inserted().len(), 1);
        assert_eq!(made.1.spans.iter().filter(|s| s.object == host).count(), 2);
    }
}
