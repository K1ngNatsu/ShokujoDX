//! Undo and redo history. See ADR 0004.
//!
//! A [`Document`] owns a [`Design`]. The only way to change the design is
//! [`Document::edit`] (or its variants), so each change is in the history.
//! Each history entry is a full snapshot of the design. Snapshots are cheap
//! because objects are shared with `Arc` (see [`Design::object_mut`]).
//!
//! A change that puts the design out of the range of a project file is not
//! made (ADR 0139): the design stays as it was, the history gets no step,
//! and [`Document::take_refused`] says why. So a design in a document is
//! always one that the program can save and open again.

use crate::Design;

static NEXT_STATE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// State ids are unique in the process, also across documents, so a cache
/// keyed by `Document::state_id` cannot mix up two documents.
fn fresh_state() -> u64 {
    NEXT_STATE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// Default maximum number of undo steps.
pub const DEFAULT_UNDO_LIMIT: usize = 200;

/// Identifies a continuous edit, for example a slider drag on one parameter
/// of one object. Edits with the same key that follow each other become one undo step.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MergeKey(pub String);

impl MergeKey {
    pub fn new(key: impl Into<String>) -> Self {
        MergeKey(key.into())
    }
}

#[derive(Debug, Clone)]
struct Entry {
    label: String,
    design: Design,
    state: u64,
}

/// A design with its undo and redo history.
#[derive(Debug, Clone)]
pub struct Document {
    design: Design,
    undo: Vec<Entry>,
    redo: Vec<Entry>,
    limit: usize,
    merge_key: Option<MergeKey>,
    /// The redo steps that the first edit of the open merge cleared:
    /// `cancel_merge` puts them back.
    merge_redo: Vec<Entry>,
    /// Identifies the current design state. Each edit gives a new value.
    state: u64,
    saved_state: Option<u64>,
    /// The reason is in the pictures of the design.
    refused_pictures: bool,
    /// The reason is a locked layer of a blend.
    refused_blend: bool,
    /// Why the last change was not made (`take_refused`).
    refused: Option<String>,
    /// What the changes did to blends (`take_blend_news`).
    blend_news: crate::blend::BlendNews,
}

impl Default for Document {
    fn default() -> Self {
        Self::new(Design::default())
    }
}

impl Document {
    /// Makes a document with an empty history. The design counts as saved.
    pub fn new(design: Design) -> Self {
        let state = fresh_state();
        Self {
            design,
            undo: Vec::new(),
            redo: Vec::new(),
            limit: DEFAULT_UNDO_LIMIT,
            merge_key: None,
            merge_redo: Vec::new(),
            state,
            saved_state: Some(state),
            refused: None,
            refused_pictures: false,
            refused_blend: false,
            blend_news: Default::default(),
        }
    }

    /// What the changes since the last call did to blends, for the message
    /// to the user.
    pub fn take_blend_news(&mut self) -> crate::blend::BlendNews {
        std::mem::take(&mut self.blend_news)
    }

    pub fn design(&self) -> &Design {
        &self.design
    }

    /// Sets the maximum number of undo steps. The oldest steps are removed first.
    #[cfg(test)]
    pub fn set_limit(&mut self, limit: usize) {
        self.limit = limit.max(1);
        self.trim();
    }

    /// Applies a change as one undo step with the given label. A change
    /// that puts the design out of range is not made (`take_refused`).
    pub fn edit<R>(&mut self, label: impl Into<String>, f: impl FnOnce(&mut Design) -> R) -> R {
        self.end_merge_state();
        let before = self.design.clone();
        let r = f(&mut self.design);
        if let Some(before) = self.settle(before) {
            self.push_snapshot(label.into(), before);
        }
        r
    }

    /// The reason why the last change was not made, one time: the change
    /// put the hoop, an object or the product more than 1 km from the origin
    /// (`project::out_of_range`), or gave it a number that is not a real
    /// number. The design did not change, and the history has no new step.
    pub fn take_refused(&mut self) -> Option<String> {
        self.refused_pictures = false;
        self.refused_blend = false;
        self.refused.take()
    }

    /// `true` if the last change was not made (`take_refused` gives why).
    pub fn is_refused(&self) -> bool {
        self.refused.is_some()
    }

    /// `true` if the last change was not made because of the pictures of the
    /// design: too many of them, or too large.
    pub fn is_refused_for_pictures(&self) -> bool {
        self.is_refused() && self.refused_pictures
    }

    /// `true` if the last change was not made because a layer of a blend is
    /// locked: the layers of a blend change together.
    pub fn is_refused_for_blend(&self) -> bool {
        self.is_refused() && self.refused_blend
    }

    fn refuse_for_blend(&mut self) {
        self.refused_blend = true;
        self.refused = Some("a layer of the blend is locked, and all layers of a blend have one stitch type".into());
    }

    /// What the changes since the last [`Document::take_blend_news`] did to
    /// blends.
    pub fn blend_news(&self) -> &crate::blend::BlendNews {
        &self.blend_news
    }

    /// Ends a change of the design: makes the parts that follow the objects
    /// again. Returns the design of before, for the history. If the change
    /// put the design out of range, the design of before comes back, and
    /// the result is `None`.
    fn settle(&mut self, before: Design) -> Option<Design> {
        let Some(news) = self.design.settle_parts(&before) else {
            self.design = before;
            self.refuse_for_blend();
            return None;
        };
        match crate::project::out_of_range(&self.design, Some(&before)) {
            None => {
                self.blend_news.add(news);
                Some(before)
            }
            Some(why) => {
                self.refused_pictures = self.design.wrong_pictures() == Some(why.as_str());
                self.refused_blend = false;
                self.design = before;
                self.refused = Some(why);
                None
            }
        }
    }

    /// Applies a change that can fail. If `f` returns `Err`, the design does
    /// not change and the history does not get a new step.
    pub fn try_edit<R, E>(
        &mut self,
        label: impl Into<String>,
        f: impl FnOnce(&mut Design) -> Result<R, E>,
    ) -> Result<R, E> {
        let mut work = self.design.clone();
        let r = f(&mut work)?;
        let Some(news) = work.settle_parts(&self.design) else {
            self.refuse_for_blend();
            return Ok(r);
        };
        if let Some(why) = crate::project::out_of_range(&work, Some(&self.design)) {
            self.refused_pictures = work.wrong_pictures() == Some(why.as_str());
            self.refused_blend = false;
            self.refused = Some(why);
            return Ok(r);
        }
        self.blend_news.add(news);
        self.end_merge_state();
        let before = std::mem::replace(&mut self.design, work);
        self.push_snapshot(label.into(), before);
        Ok(r)
    }

    /// Applies a change that merges with the previous edit if that edit had
    /// the same merge key. Use this for slider drags and node drags, then call
    /// [`Document::end_merge`] when the drag stops.
    pub fn edit_merged<R>(&mut self, label: impl Into<String>, key: MergeKey, f: impl FnOnce(&mut Design) -> R) -> R {
        let before = self.design.clone();
        let r = f(&mut self.design);
        let Some(before) = self.settle(before) else {
            return r;
        };
        if self.merge_key.as_ref() != Some(&key) || self.undo.is_empty() {
            let redo = std::mem::take(&mut self.redo);
            self.push_snapshot(label.into(), before);
            self.merge_key = Some(key);
            self.merge_redo = redo;
        } else {
            // Same continuous edit: keep the snapshot from before the first part.
            self.state = self.new_state();
        }
        r
    }

    /// Changes the design as a part of the last edit: no new undo step, and
    /// an undo goes back to the design before that edit. For a result that
    /// a background job made for an edit, which the user did not ask for
    /// alone (the routes of new letters, P20 Milestone 4). With no undo
    /// step, the design changes with no step. A change out of range is not
    /// made (`take_refused`). A merge goes on.
    pub fn amend<R>(&mut self, f: impl FnOnce(&mut Design) -> R) -> R {
        let before = self.design.clone();
        let r = f(&mut self.design);
        if self.settle(before).is_some() {
            self.state = self.new_state();
        }
        r
    }

    /// Stops merging. The next `edit_merged` call makes a new undo step.
    pub fn end_merge(&mut self) {
        self.finish_merge();
    }

    /// Ends the open merge. If its changes together changed nothing (a drag
    /// that ended where it began), its undo step goes.
    fn finish_merge(&mut self) {
        let same = |e: &Entry| e.design.same_content(&self.design);
        if self.merge_key.is_some()
            && self.undo.last().is_some_and(same)
            && let Some(entry) = self.undo.pop()
        {
            self.redo = std::mem::take(&mut self.merge_redo);
            self.design = entry.design;
            self.state = entry.state;
        }
        self.end_merge_state();
    }

    /// `true` while the edits with `key` make one undo step: the last undo
    /// step is theirs.
    pub fn is_merging(&self, key: &MergeKey) -> bool {
        self.merge_key.as_ref() == Some(key)
    }

    /// Takes back the edits with `key` while they merge: the design and its
    /// state are as before the first of them, and the undo and redo steps
    /// do not have them. For a drag that the user did not mean (one finger
    /// that moved before a pinch, the audit of 2026-12-08). Returns `false`
    /// and changes nothing if the last step is not theirs.
    pub fn cancel_merge(&mut self, key: &MergeKey) -> bool {
        if self.merge_key.as_ref() != Some(key) {
            return false;
        }
        let Some(entry) = self.undo.pop() else {
            return false;
        };
        let redo = std::mem::take(&mut self.merge_redo);
        self.end_merge_state();
        self.redo = redo;
        self.design = entry.design;
        self.state = entry.state;
        true
    }

    /// No merge is open: the next `edit_merged` makes a new undo step.
    fn end_merge_state(&mut self) {
        self.merge_key = None;
        self.merge_redo.clear();
    }

    /// Stops merging only if the current merge has `key`. A panel uses this,
    /// so that it does not split a drag on the canvas into many steps.
    pub fn end_merge_of(&mut self, key: &MergeKey) {
        if self.merge_key.as_ref() == Some(key) {
            self.finish_merge();
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Label of the step that `undo` reverts.
    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|e| e.label.as_str())
    }

    /// Label of the step that `redo` applies again.
    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|e| e.label.as_str())
    }

    /// Reverts the last step. Returns its label, or `None` if there is nothing to undo.
    pub fn undo(&mut self) -> Option<String> {
        let entry = self.undo.pop()?;
        self.end_merge_state();
        let current = Entry {
            label: entry.label.clone(),
            design: std::mem::replace(&mut self.design, entry.design),
            state: self.state,
        };
        self.state = entry.state;
        self.redo.push(current);
        Some(entry.label)
    }

    /// Applies the last undone step again. Returns its label, or `None` if there is nothing to redo.
    pub fn redo(&mut self) -> Option<String> {
        let entry = self.redo.pop()?;
        self.end_merge_state();
        let current = Entry {
            label: entry.label.clone(),
            design: std::mem::replace(&mut self.design, entry.design),
            state: self.state,
        };
        self.state = entry.state;
        self.undo.push(current);
        Some(entry.label)
    }

    /// Records that the current state is saved to disk.
    pub fn mark_saved(&mut self) {
        self.saved_state = Some(self.state);
    }

    /// Records that no saved file has the current state (a design from a
    /// backup, for example).
    pub fn mark_unsaved(&mut self) {
        self.saved_state = None;
    }

    /// Returns `true` if the design is different from the last saved state.
    /// Undo back to the saved state makes this `false` again.
    pub fn is_modified(&self) -> bool {
        self.saved_state != Some(self.state)
    }

    /// Identifies the current design state. It changes on each edit, undo
    /// and redo, and comes back with undo. Use it to know when to rebuild
    /// data that depends on the design (for example the stitch plan).
    pub fn state_id(&self) -> u64 {
        self.state
    }

    /// Gives each state of the document a new [`Document::state_id`], with no
    /// change of the design: what depends on the design and on something else
    /// (the stitch plan on the settings of the machine) is made again.
    pub fn refresh_states(&mut self) {
        let saved = self.saved_state.take();
        let entries = self.undo.iter_mut().chain(&mut self.redo).chain(&mut self.merge_redo);
        for state in entries.map(|e| &mut e.state).chain([&mut self.state]) {
            let old = std::mem::replace(state, fresh_state());
            if saved == Some(old) {
                self.saved_state = Some(*state);
            }
        }
    }

    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }

    fn new_state(&mut self) -> u64 {
        fresh_state()
    }

    /// Adds the design of before a change (`before`) to the history.
    fn push_snapshot(&mut self, label: String, before: Design) {
        let entry = Entry {
            label,
            design: before,
            state: self.state,
        };
        self.undo.push(entry);
        self.redo.clear();
        self.state = self.new_state();
        self.trim();
    }

    fn trim(&mut self) {
        if self.undo.len() > self.limit {
            let extra = self.undo.len() - self.limit;
            self.undo.drain(..extra);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::tests::line;
    use crate::{ObjectKind, ThreadId};

    fn doc_with_object() -> (Document, crate::ObjectId) {
        let mut doc = Document::default();
        let id = doc.edit("Add line", |d| d.add_object(ThreadId(0), line(0.0, 10.0)));
        (doc, id)
    }

    #[test]
    fn a_change_out_of_range_is_not_made() {
        use emb_geom::Transform;
        let (mut doc, id) = doc_with_object();
        let (state, steps) = (doc.state_id(), doc.undo_len());
        let far = Transform::translate(2.0 * crate::project::MAX_COORD_MM, 0.0);
        // One step, a step of a drag, and a change that can fail.
        assert!(doc.edit("Move", |d| d.transform_objects(&[id], &far)));
        assert!(doc.take_refused().is_some_and(|w| w.contains("out of range")));
        assert_eq!(doc.take_refused(), None, "the reason is given one time");
        doc.edit_merged("Drag", MergeKey::new("drag"), |d| d.transform_objects(&[id], &far));
        assert!(doc.take_refused().is_some());
        let r: Result<bool, ()> = doc.try_edit("Move", |d| Ok(d.transform_objects(&[id], &far)));
        assert_eq!(r, Ok(true));
        assert!(doc.take_refused().is_some());
        // A number that is not a real number.
        doc.edit("Move", |d| {
            d.transform_objects(&[id], &Transform::translate(f64::NAN, 0.0))
        });
        assert!(doc.take_refused().is_some());
        assert_eq!(
            (doc.state_id(), doc.undo_len()),
            (state, steps),
            "no step and the same design"
        );
        assert_eq!(crate::project::out_of_range(doc.design(), None), None);
        // The next change in range is made.
        doc.edit("Move", |d| d.transform_objects(&[id], &Transform::translate(5.0, 0.0)));
        assert_eq!(doc.take_refused(), None);
        assert_eq!(doc.undo_len(), steps + 1);
        // A drag that goes out of range and comes back is one step.
        let key = MergeKey::new("drag");
        doc.edit_merged("Drag", key.clone(), |d| {
            d.transform_objects(&[id], &Transform::translate(1.0, 0.0))
        });
        doc.edit_merged("Drag", key.clone(), |d| d.transform_objects(&[id], &far));
        doc.edit_merged("Drag", key, |d| {
            d.transform_objects(&[id], &Transform::translate(1.0, 0.0))
        });
        assert_eq!(doc.undo_len(), steps + 2);
    }

    #[test]
    fn a_refused_change_keeps_the_redo_steps() {
        use emb_geom::Transform;
        let (mut doc, id) = doc_with_object();
        doc.edit("Move", |d| d.transform_objects(&[id], &Transform::translate(5.0, 0.0)));
        doc.undo();
        assert!(doc.can_redo());
        let far = Transform::translate(0.0, -2.0 * crate::project::MAX_COORD_MM);
        doc.edit("Far", |d| d.transform_objects(&[id], &far));
        assert!(doc.take_refused().is_some());
        assert!(
            doc.can_redo(),
            "a change that was not made does not clear the redo steps"
        );
    }

    fn stitch_len(doc: &Document, id: crate::ObjectId) -> f64 {
        match &doc.design().object(id).unwrap().kind {
            ObjectKind::Running { params, .. } => params.stitch_length_mm,
            _ => unreachable!(),
        }
    }

    fn set_stitch_len(d: &mut Design, id: crate::ObjectId, v: f64) {
        if let ObjectKind::Running { params, .. } = &mut d.object_mut(id).unwrap().kind {
            params.stitch_length_mm = v;
        }
    }

    #[test]
    fn new_states_keep_the_design_the_steps_and_the_saved_state() {
        let (mut doc, id) = doc_with_object();
        doc.mark_saved();
        let saved = doc.state_id();
        doc.edit("a", |d| set_stitch_len(d, id, 3.0));
        let now = doc.state_id();
        doc.refresh_states();
        assert!(doc.is_modified() && doc.state_id() != now);
        doc.undo();
        assert!(!doc.is_modified(), "the saved state is still the saved one");
        assert_ne!(doc.state_id(), saved, "but no cache can have it");
        doc.refresh_states();
        assert!(!doc.is_modified());
        doc.redo();
        assert_eq!(stitch_len(&doc, id), 3.0);
        assert!(doc.is_modified());
    }

    #[test]
    fn mark_unsaved() {
        let mut d = Document::new(Design::new("t"));
        assert!(!d.is_modified());
        d.mark_unsaved();
        assert!(d.is_modified());
        d.mark_saved();
        assert!(!d.is_modified());
    }

    #[test]
    fn undo_redo_round_trip() {
        let (mut doc, id) = doc_with_object();
        doc.edit("Rename", |d| d.object_mut(id).unwrap().name = Some("a".into()));
        assert_eq!(doc.undo_label(), Some("Rename"));

        assert_eq!(doc.undo().as_deref(), Some("Rename"));
        assert_eq!(doc.design().object(id).unwrap().name, None);
        assert_eq!(doc.redo().as_deref(), Some("Rename"));
        assert_eq!(doc.design().object(id).unwrap().name.as_deref(), Some("a"));

        doc.undo();
        doc.undo();
        assert!(doc.design().objects().is_empty());
        assert!(!doc.can_undo());
        assert_eq!(doc.undo(), None);
    }

    #[test]
    fn new_edit_clears_redo() {
        let (mut doc, _) = doc_with_object();
        doc.undo();
        assert!(doc.can_redo());
        doc.edit("Rename design", |d| d.name = "x".into());
        assert!(!doc.can_redo());
    }

    #[test]
    fn undo_restores_old_revision_for_cache_hits() {
        let (mut doc, id) = doc_with_object();
        let rev_before = doc.design().object(id).unwrap().revision;
        doc.edit("Length", |d| set_stitch_len(d, id, 3.0));
        assert_ne!(doc.design().object(id).unwrap().revision, rev_before);
        doc.undo();
        assert_eq!(doc.design().object(id).unwrap().revision, rev_before);
    }

    #[test]
    fn an_amend_is_part_of_the_last_step() {
        let (mut doc, id) = doc_with_object();
        doc.edit("Length", |d| set_stitch_len(d, id, 3.0));
        let undo_steps = doc.undo_len();
        let state = doc.state_id();
        doc.amend(|d| d.object_mut(id).unwrap().name = Some("routed".into()));
        assert_eq!(doc.undo_len(), undo_steps, "no new step");
        assert_ne!(doc.state_id(), state, "a new state for the caches");
        assert_eq!(doc.undo_label(), Some("Length"));
        // The undo goes back to before the edit, with the amend.
        doc.undo();
        assert_eq!(stitch_len(&doc, id), 2.5);
        assert_eq!(doc.design().object(id).unwrap().name, None);
        // A merge goes on after an amend.
        let key = MergeKey::new("len");
        doc.edit_merged("Stitch length", key.clone(), |d| set_stitch_len(d, id, 2.6));
        doc.amend(|d| d.name = "x".into());
        doc.edit_merged("Stitch length", key, |d| set_stitch_len(d, id, 2.7));
        doc.undo();
        assert_eq!(stitch_len(&doc, id), 2.5);
    }

    #[test]
    fn merged_edits_are_one_step() {
        let (mut doc, id) = doc_with_object();
        let key = MergeKey::new("len");
        for v in [2.6, 2.7, 2.8, 3.0] {
            doc.edit_merged("Stitch length", key.clone(), |d| set_stitch_len(d, id, v));
        }
        doc.end_merge();
        doc.edit_merged("Stitch length", key, |d| set_stitch_len(d, id, 4.0));

        assert_eq!(stitch_len(&doc, id), 4.0);
        doc.undo();
        assert_eq!(stitch_len(&doc, id), 3.0);
        doc.undo();
        assert_eq!(stitch_len(&doc, id), 2.5);
        assert_eq!(doc.undo_label(), Some("Add line"));
    }

    #[test]
    fn a_cancelled_merge_leaves_no_step() {
        let (mut doc, id) = doc_with_object();
        let (state, steps) = (doc.state_id(), doc.undo_len());
        let key = MergeKey::new("drag");
        // Not merging: nothing to take back.
        assert!(!doc.cancel_merge(&key));
        for v in [2.6, 2.8] {
            doc.edit_merged("Stitch length", key.clone(), |d| set_stitch_len(d, id, v));
        }
        // Another key does not take back this merge.
        assert!(!doc.cancel_merge(&MergeKey::new("other")));
        assert!(doc.cancel_merge(&key));
        assert_eq!(stitch_len(&doc, id), 2.5);
        assert_eq!((doc.state_id(), doc.undo_len()), (state, steps));
        assert!(!doc.can_redo(), "a redo does not bring the drag back");
        assert_eq!(doc.undo_label(), Some("Add line"));
        // The merge has stopped.
        assert!(!doc.cancel_merge(&key));
        assert_eq!(doc.undo_len(), steps);
        // The redo steps that the drag cleared come back with the cancel
        // (the audit of 2026-12-11), and a merge that ends drops them.
        doc.edit("Rename", |d| d.object_mut(id).unwrap().name = Some("a".into()));
        doc.undo();
        assert_eq!(doc.redo_label(), Some("Rename"));
        doc.edit_merged("Stitch length", key.clone(), |d| set_stitch_len(d, id, 2.6));
        assert!(!doc.can_redo());
        assert!(doc.cancel_merge(&key));
        assert_eq!(doc.redo_label(), Some("Rename"));
        doc.edit_merged("Stitch length", key.clone(), |d| set_stitch_len(d, id, 2.6));
        doc.end_merge();
        assert!(!doc.cancel_merge(&key));
        assert!(!doc.can_redo());
    }

    #[test]
    fn try_edit_failure_changes_nothing() {
        let (mut doc, id) = doc_with_object();
        let before = doc.undo_len();
        let r: Result<(), &str> = doc.try_edit("Bad", |d| {
            d.object_mut(id).unwrap().name = Some("half done".into());
            Err("rejected")
        });
        assert!(r.is_err());
        assert_eq!(doc.undo_len(), before);
        assert_eq!(doc.design().object(id).unwrap().name, None);
    }

    #[test]
    fn modified_flag_follows_saved_state() {
        let (mut doc, id) = doc_with_object();
        assert!(doc.is_modified());
        doc.mark_saved();
        assert!(!doc.is_modified());
        doc.edit("Rename", |d| d.object_mut(id).unwrap().name = Some("a".into()));
        assert!(doc.is_modified());
        doc.undo();
        assert!(!doc.is_modified());
        doc.redo();
        assert!(doc.is_modified());
    }

    #[test]
    fn modified_after_merged_edit_continues() {
        let (mut doc, id) = doc_with_object();
        let key = MergeKey::new("len");
        doc.edit_merged("Len", key.clone(), |d| set_stitch_len(d, id, 3.0));
        doc.mark_saved();
        doc.edit_merged("Len", key, |d| set_stitch_len(d, id, 3.5));
        assert!(doc.is_modified());
    }

    #[test]
    fn limit_drops_oldest() {
        let mut doc = Document::default();
        doc.set_limit(3);
        for i in 0..5 {
            doc.edit(format!("step {i}"), |d| d.name = format!("{i}"));
        }
        assert_eq!(doc.undo_len(), 3);
        while doc.undo().is_some() {}
        assert_eq!(doc.design().name, "1");
    }

    /// A merge that ends where it began takes its step away, and the redo
    /// steps come back.
    #[test]
    fn a_merge_with_no_change_leaves_no_step() {
        let (mut doc, id) = doc_with_object();
        doc.edit("a", |d| set_stitch_len(d, id, 3.0));
        doc.undo();
        let (steps, state) = (doc.undo_len(), doc.state_id());
        let key = MergeKey::new("drag");
        let was = doc.design().clone();
        doc.edit_merged("drag", key.clone(), |d| set_stitch_len(d, id, 4.0));
        doc.edit_merged("drag", key.clone(), |d| *d = was.clone());
        doc.end_merge();
        assert_eq!((doc.undo_len(), doc.state_id(), doc.can_redo()), (steps, state, true));
        // One that changed something keeps its step.
        doc.edit_merged("drag", key.clone(), |d| set_stitch_len(d, id, 4.0));
        doc.end_merge_of(&key);
        assert_eq!((doc.undo_len(), doc.can_redo()), (steps + 1, false));
    }
}
