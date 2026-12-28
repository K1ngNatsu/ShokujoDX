use std::sync::Arc;

use emb_geom::{BBox, Point, Transform};
use serde::{Deserialize, Serialize};

use crate::object::fresh_revision;
use crate::{Backdrop, Colorway, CurrentProperties, DesignObject, ObjectId, ObjectKind, Rgb, Style, Thread, ThreadId};

/// Two colors this near (CIE ΔE) are one thread ([`Design::nearest_thread`]).
const NEAR_THREAD_DE: f64 = 12.0;

/// One embroidery design.
///
/// `Design` is cheap to clone: objects are shared with `Arc` and an edit
/// clones only the objects that it changes (see [`Design::object_mut`]).
/// The undo history in [`crate::Document`] keeps clones of `Design`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Design {
    pub name: String,
    pub threads: Vec<Thread>,
    /// Private, so that each change goes through `object_mut` and gets a new revision.
    pub(crate) objects: Vec<Arc<DesignObject>>,
    #[serde(default)]
    pub hoop: HoopPlacement,
    /// Machine profile id from `machines.toml`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine: Option<String>,
    #[serde(default)]
    pub rotation: Rotation,
    /// A bitmap under the design, for tracing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backdrop: Option<Backdrop>,
    /// The other pictures under the design, from the bottom to the top
    /// (P29, ADR 0300; see `fabric_picture`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<Backdrop>,
    /// The place of `backdrop` between them (0: at the bottom).
    #[serde(default, skip_serializing_if = "no_place")]
    pub backdrop_at: usize,
    /// The pictures of the fabrics of the design (P29, ADR 0301).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fabric_pictures: Vec<crate::FabricPicture>,
    /// Guide lines for snapping, in view coordinates (after the design rotation).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub guides: Vec<Guide>,
    /// The zero of the rulers that the user set, in view coordinates
    /// (ADR 0311). `None`: the hoop center.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ruler_zero: Option<Point>,
    /// Construction lines and points (ADR 0089), in view coordinates. They
    /// do not sew.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<ConstructionMark>,
    /// The background (fabric) color of the current colorway. `None`: the
    /// normal canvas color.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<Rgb>,
    /// The number of the picture of the fabric behind the design, in the
    /// current colorway (P29, ADR 0301). It shows with a background color
    /// only, which is then its mean color.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_picture: Option<u32>,
    /// The background of before the picture: it comes back when the picture
    /// goes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_before: Option<crate::fabric_picture::PlainBackground>,
    /// Color versions of the design (see `colorway`). Empty: only the
    /// current colors.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colorways: Vec<Colorway>,
    /// The index of the current colorway.
    #[serde(default)]
    pub colorway: usize,
    /// Notes for the worksheets (job details, comments).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    /// Fabric preset id from `fabrics.toml` (see `fabric`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fabric: Option<String>,
    /// The second color of the fabric of the current colorway (ADR 0127):
    /// the light threads of a denim, the second fiber of a heather. `None`:
    /// the fabric has one color.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fabric_mix: Option<Rgb>,
    /// The sew-out has no topping, also if the fabric names one: the
    /// worksheet shows no topping, and in the 3D view thin stitches sink
    /// into a pile (ADR 0127).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_topping: bool,
    /// The stitch settings of new objects (see `style`).
    #[serde(default, skip_serializing_if = "CurrentProperties::is_default")]
    pub current: CurrentProperties,
    /// Named sets of stitch settings (see `style`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub styles: Vec<Style>,
    /// The monograms of the design (see `monogram`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub monograms: Vec<crate::MonogramRecord>,
    /// The team names list of the design (see `teamnames`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team_names: Option<crate::TeamNames>,
    /// The multi blends of the design (see `decor`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blends: Vec<crate::BlendRecord>,
    /// The buttonholes that the Buttonholes window can change (see `buttonhole`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub buttonholes: Vec<crate::ButtonholeRecord>,
    /// The objects that each appliqué made from a selection replaced (see
    /// `applique_from`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub applique_origins: Vec<crate::AppliqueOrigin>,
    /// The border traces of the design (see `trace`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub border_traces: Vec<crate::BorderTrace>,
    /// The linked shaping results of the design (see `link`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shape_links: Vec<crate::ShapeLink>,
    /// The links from sketches to the objects made from them (see
    /// `sketch_link`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sketch_links: Vec<crate::SketchLink>,
    /// Where the needle starts and ends the design (ADR 0032).
    #[serde(default, skip_serializing_if = "StartEnd::is_off")]
    pub start_end: StartEnd,
    /// The hoopings of a design that is larger than the hoop (see `hooping`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hooping: Option<crate::HoopingLayout>,
    /// The product under the design on the canvas (see `product`). It does not sew.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product: Option<crate::ProductView>,
    /// The repeats of the design (see `repeat`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<crate::RepeatSpec>,
    /// The running-stitch object that sews the registration marks of the
    /// rhinestone template (P9 Milestone 5, ADR 0039).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template_marks: Option<ObjectId>,
    /// The needles that the user gave threads of the design, for a
    /// multi-needle machine (see `needles`, ADR 0063).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub needles: Vec<crate::NeedlePin>,
    /// The order of the design (P13 Milestone 2): customer, order number,
    /// garment, sizes, placement, due date. `None`: no order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<crate::order::OrderInfo>,
    /// Where the work on the design is (P28 Milestone 1, ADR 0270).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<crate::order::DesignStatus>,
    /// Words that the library finds the design by (P28 Milestone 1).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// The trim distance of the design (P22 Milestone 2, ADR 0169): a gap
    /// to the next part of the same color up to this length gets a travel
    /// stitch, a longer gap a trim. `None`: the trim distance of the
    /// machine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trim_gap_mm: Option<f64>,
    /// The length of the travel stitches between the objects (P25
    /// Milestone 6, ADR 0262). `None`: one stitch over a gap up to the trim
    /// distance, and 2.5 mm on longer ways.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub travel_stitch_mm: Option<f64>,
    /// Where the frame goes out to for the operator (P29 Milestone 4,
    /// ADR 0304): the place of the needle on the machine, in mm from the
    /// middle of the hoop (Y down: the back of the machine is less than 0).
    /// `None`: the middle of the back of the hoop. The stitch plan moves a
    /// place outside the hoop to the nearest one in it. An appliqué uses it
    /// with `AppliqueParams::frame_out`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame_out: Option<Point>,
    /// For each lettering with a knockout, the revisions of the objects
    /// that cut it at the last `settle_knockouts` (ADR 0093). Not saved.
    #[serde(skip)]
    pub(crate) knockout_seen: crate::knockout::Seen,
    /// For each border trace and linked shape, a key of the area of the
    /// objects that it reads, when it was made last (ADR 0234). Not saved.
    #[serde(skip)]
    pub(crate) links_seen: crate::link::Seen,
    /// What the change that is made now did to the blends. Not saved;
    /// `Document` takes it after the change.
    #[serde(skip)]
    pub(crate) blend_news: crate::blend::BlendNews,
}

/// A guide line across the canvas. `vertical` guides are at `x = pos`,
/// the others at `y = pos` (mm, view coordinates).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Guide {
    pub vertical: bool,
    pub pos: f64,
    #[serde(default, skip_serializing_if = "GuideStyle::is_default")]
    pub style: GuideStyle,
}

impl Guide {
    pub fn new(vertical: bool, pos: f64) -> Guide {
        Guide {
            vertical,
            pos,
            style: GuideStyle::default(),
        }
    }
}

/// How a guide or a construction mark shows, and whether it can move.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GuideStyle {
    /// The color of the line (`None`: the guide color of the Options).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<Rgb>,
    /// A solid line (else dashed).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub solid: bool,
    /// A locked mark does not move with a drag (the menu and the edit
    /// window still change it).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
}

impl GuideStyle {
    pub fn is_default(&self) -> bool {
        *self == GuideStyle::default()
    }
}

/// The shape of a construction mark, in view coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MarkShape {
    /// A line across the canvas through `through`, at `angle_deg`
    /// (counterclockwise from the right, on the screen).
    Line { through: Point, angle_deg: f64 },
    /// A point.
    Point { at: Point },
}

/// A construction line or point (ADR 0089): a help for drawing that does
/// not sew. Points snap to it as to the guides.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ConstructionMark {
    pub shape: MarkShape,
    #[serde(default, skip_serializing_if = "GuideStyle::is_default")]
    pub style: GuideStyle,
}

impl ConstructionMark {
    pub fn new(shape: MarkShape) -> ConstructionMark {
        ConstructionMark {
            shape,
            style: GuideStyle::default(),
        }
    }
}

impl MarkShape {
    /// The point and the unit direction of a line (on the screen, Y down).
    pub fn line(&self) -> Option<(Point, Point)> {
        match *self {
            MarkShape::Line { through, angle_deg } => {
                let r = emb_geom::math::to_radians(angle_deg);
                Some((through, Point::new(emb_geom::math::cos(r), -emb_geom::math::sin(r))))
            }
            MarkShape::Point { .. } => None,
        }
    }
}

/// Which hoop the design uses and where the hoop center is.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct HoopPlacement {
    pub selection: HoopSelection,
    /// Hoop center in design coordinates. A new design in a hoop has its origin at the hoop center.
    #[serde(default)]
    pub center: Point,
    /// The hoop turns by this angle on the canvas (degrees, clockwise on
    /// screen). The stitch plan turns the stitches back, so the hoop is
    /// straight in the machine file (ADR 0032).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub angle_deg: f64,
    /// Auto centering: each edit puts the hoop center at the center of the
    /// design. `false`: manual placement.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub auto_center: bool,
}

fn no_place(v: &usize) -> bool {
    *v == 0
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

/// Where the needle starts and ends the design (ADR 0032). The stitch plan
/// starts with a jump to the start point and ends with a trim and a jump to
/// the end point. No stitch sews at the points.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct StartEnd {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<Anchor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<Anchor>,
}

impl Anchor {
    pub const DESIGN_CENTER: Anchor = Anchor::DesignBox { x: 0.5, y: 0.5 };
}

impl StartEnd {
    pub fn is_off(&self) -> bool {
        self.start.is_none() && self.end.is_none()
    }
}

/// A point that the design refers to.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Anchor {
    /// A place on the box of the objects that sew, as they sit in the hoop
    /// (the design rotation and the hoop angle applied): `x` and `y` from 0
    /// (left, top) to 1 (right, bottom). The center is (0.5, 0.5).
    DesignBox {
        x: f64,
        y: f64,
    },
    HoopCenter,
    /// A point in design coordinates.
    Point {
        point: Point,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HoopSelection {
    /// No hoop boundary.
    #[default]
    OpenField,
    /// A preset id from `hoops.toml`.
    Preset { id: String },
}

/// Design-level rotation in quarter turns, applied when the engine builds the stitch plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub enum Rotation {
    #[default]
    Deg0,
    Deg90,
    Deg180,
    Deg270,
}

impl Rotation {
    pub fn degrees(self) -> u16 {
        match self {
            Rotation::Deg0 => 0,
            Rotation::Deg90 => 90,
            Rotation::Deg180 => 180,
            Rotation::Deg270 => 270,
        }
    }

    /// Returns the next rotation, 90° clockwise.
    pub fn turned_cw(self) -> Rotation {
        match self {
            Rotation::Deg0 => Rotation::Deg90,
            Rotation::Deg90 => Rotation::Deg180,
            Rotation::Deg180 => Rotation::Deg270,
            Rotation::Deg270 => Rotation::Deg0,
        }
    }
}

impl TryFrom<u16> for Rotation {
    type Error = String;
    fn try_from(v: u16) -> Result<Self, Self::Error> {
        match v {
            0 => Ok(Rotation::Deg0),
            90 => Ok(Rotation::Deg90),
            180 => Ok(Rotation::Deg180),
            270 => Ok(Rotation::Deg270),
            _ => Err(format!("invalid rotation {v}, expected 0, 90, 180 or 270")),
        }
    }
}

impl From<Rotation> for u16 {
    fn from(r: Rotation) -> u16 {
        r.degrees()
    }
}

impl Default for Design {
    fn default() -> Self {
        Self::new("Untitled")
    }
}

impl Design {
    /// The limits of [`Design::travel_stitch_mm`].
    pub const TRAVEL_STITCHES_MM: std::ops::RangeInclusive<f64> = 0.5..=12.0;

    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            threads: Vec::new(),
            objects: Vec::new(),
            hoop: HoopPlacement::default(),
            machine: None,
            rotation: Rotation::Deg0,
            backdrop: None,
            pictures: Vec::new(),
            backdrop_at: 0,
            fabric_pictures: Vec::new(),
            guides: Vec::new(),
            ruler_zero: None,
            marks: Vec::new(),
            background: None,
            background_picture: None,
            background_before: None,
            colorways: Vec::new(),
            colorway: 0,
            notes: String::new(),
            fabric: None,
            fabric_mix: None,
            no_topping: false,
            current: CurrentProperties::default(),
            styles: Vec::new(),
            monograms: Vec::new(),
            team_names: None,
            blends: Vec::new(),
            buttonholes: Vec::new(),
            applique_origins: Vec::new(),
            border_traces: Vec::new(),
            shape_links: Vec::new(),
            sketch_links: Vec::new(),
            start_end: StartEnd::default(),
            hooping: None,
            product: None,
            repeat: None,
            template_marks: None,
            needles: Vec::new(),
            order: None,
            status: None,
            tags: Vec::new(),
            trim_gap_mm: None,
            travel_stitch_mm: None,
            frame_out: None,
            knockout_seen: Default::default(),
            links_seen: Default::default(),
            blend_news: Default::default(),
        }
    }

    /// An appliqué asks for the frame to go out before its stops.
    pub fn frame_goes_out(&self) -> bool {
        self.objects.iter().any(|o| o.kind.frame_goes_out())
    }

    /// Objects in sew order.
    pub fn objects(&self) -> &[Arc<DesignObject>] {
        &self.objects
    }

    /// The revisions of the objects, in their order. They are not saved: a
    /// copy of the design that goes to another process takes them with it
    /// ([`Design::take_revisions`]).
    pub fn revisions(&self) -> Vec<u64> {
        self.objects.iter().map(|o| o.revision).collect()
    }

    /// Gives the objects the revisions `all` ([`Design::revisions`] of the
    /// design that this one is a copy of).
    pub fn take_revisions(&mut self, all: &[u64]) {
        for (o, r) in self.objects.iter_mut().zip(all) {
            Arc::make_mut(o).revision = *r;
        }
    }

    pub fn object(&self, id: ObjectId) -> Option<&DesignObject> {
        self.objects.iter().find(|o| o.id == id).map(|o| o.as_ref())
    }

    /// The objects `ids`, in that order (an id that is not there gives
    /// nothing). For thousands of ids, much faster than [`Design::object`]
    /// for each.
    pub fn objects_of(&self, ids: &[ObjectId]) -> Vec<&DesignObject> {
        if ids.len() < 16 {
            return ids.iter().filter_map(|id| self.object(*id)).collect();
        }
        let by_id: std::collections::HashMap<ObjectId, &DesignObject> =
            self.objects.iter().map(|o| (o.id, o.as_ref())).collect();
        ids.iter().filter_map(|id| by_id.get(id).copied()).collect()
    }

    pub fn index_of(&self, id: ObjectId) -> Option<usize> {
        self.objects.iter().position(|o| o.id == id)
    }

    /// A new object id: higher than the ids of all objects and of the
    /// originals that border traces and shape links keep.
    pub(crate) fn next_object_id(&self) -> ObjectId {
        let ids = self.objects.iter().map(|o| o.id).chain(self.kept_ids());
        ObjectId(ids.map(|id| id.0 + 1).max().unwrap_or(1))
    }

    /// Adds an object at the end of the sew order and returns its id.
    pub fn add_object(&mut self, thread: ThreadId, kind: ObjectKind) -> ObjectId {
        self.insert_object(self.objects.len(), thread, kind)
    }

    /// Inserts an object at `index` in the sew order and returns its id.
    /// An index past the end adds the object at the end.
    pub fn insert_object(&mut self, index: usize, thread: ThreadId, kind: ObjectKind) -> ObjectId {
        let id = self.next_object_id();
        let obj = DesignObject {
            id,
            revision: fresh_revision(),
            name: None,
            thread,
            start: None,
            end: None,
            group: None,
            blend: None,
            locked: false,
            functions: Default::default(),
            stitch_functions: Vec::new(),
            kind,
        };
        self.objects.insert(index.min(self.objects.len()), Arc::new(obj));
        id
    }

    /// Puts objects of `kinds` in the place of object `id` in the sew order.
    /// They keep its thread, group and machine functions; only the last one
    /// keeps a stop, and each function at a stitch goes to the object that is
    /// nearest to it (`function::share_functions`). Returns the new ids (none
    /// if there is no object `id`).
    pub fn replace_with(&mut self, id: ObjectId, kinds: Vec<ObjectKind>) -> Vec<ObjectId> {
        let Some(thread) = self.object(id).map(|o| o.thread) else {
            return Vec::new();
        };
        self.replace_with_parts(id, kinds.into_iter().map(|k| (thread, k)).collect())
    }

    /// As [`Design::replace_with`], each new object with its thread.
    pub fn replace_with_parts(&mut self, id: ObjectId, parts: Vec<(ThreadId, ObjectKind)>) -> Vec<ObjectId> {
        let Some(i) = self.index_of(id) else { return Vec::new() };
        let Some(old) = self.remove_object(id) else {
            return Vec::new();
        };
        let n = parts.len();
        let (own, kinds): (Vec<ThreadId>, Vec<ObjectKind>) = parts.into_iter().unzip();
        let refs: Vec<&ObjectKind> = kinds.iter().collect();
        let shares = crate::function::share_functions_of(&old.stitch_functions, &own, &refs);
        let blends = crate::blend::blends_of_parts(old.blend, &refs);
        let cut = n > 1;
        let new: Vec<ObjectId> = kinds
            .into_iter()
            .map(|mut k| {
                // The density of a blend goes on over the cut.
                if cut {
                    crate::blend::share_of_part(&old.kind, &mut k);
                }
                k
            })
            .zip(shares)
            .enumerate()
            .map(|(k, (kind, (thread, stitch_functions)))| {
                let new = self.insert_object(i + k, thread, kind);
                if let Some(o) = self.object_mut(new) {
                    o.group = old.group;
                    o.blend = blends[k];
                    o.functions = old.functions;
                    o.stitch_functions = stitch_functions;
                    o.functions.stop = old.functions.stop && k + 1 == n;
                }
                new
            })
            .collect();
        // An object that sews inside another one: its parts do too.
        self.replace_inserted(&[id], &new);
        new
    }

    /// Makes the parts that follow the objects again, after a change of the
    /// design `before`. Returns what it did to blends. `None`: a locked layer
    /// of a blend would change, so the change cannot be made.
    pub(crate) fn settle_parts(&mut self, before: &Design) -> Option<crate::blend::BlendNews> {
        if !self.settle_blend_types(before) {
            return None;
        }
        self.settle_links(before);
        // A cut that is made again has the type of its first piece.
        let joined = self.blend_news.joined;
        if !self.settle_blend_types(before) {
            return None;
        }
        if self.blend_news.joined != joined {
            self.settle_links(before);
        }
        self.settle_knockouts();
        self.settle_hoop();
        self.settle_inserted();
        Some(std::mem::take(&mut self.blend_news))
    }

    /// Returns the object for a change, and gives it a new revision.
    ///
    /// If an undo snapshot shares the object, this clones it first (copy on write),
    /// so the snapshot keeps the old version.
    pub fn object_mut(&mut self, id: ObjectId) -> Option<&mut DesignObject> {
        let arc = self.objects.iter_mut().find(|o| o.id == id)?;
        let obj = Arc::make_mut(arc);
        obj.revision = fresh_revision();
        Some(obj)
    }

    /// Removes object `id`. Its sketch links end: the links of a sketch,
    /// and a link with no objects left. The record of an appliqué made from
    /// a selection goes too.
    pub fn remove_object(&mut self, id: ObjectId) -> Option<Arc<DesignObject>> {
        let i = self.index_of(id)?;
        self.applique_origins.retain(|o| o.applique != id);
        if !self.sketch_links.is_empty() {
            self.sketch_links.retain_mut(|l| {
                l.objects.retain(|o| *o != id);
                l.sketch != id && !l.objects.is_empty()
            });
        }
        Some(self.objects.remove(i))
    }

    /// Moves an object to `new_index` in the sew order. Returns `false` if the id is not found.
    pub fn move_object(&mut self, id: ObjectId, new_index: usize) -> bool {
        let Some(i) = self.index_of(id) else { return false };
        let obj = self.objects.remove(i);
        self.objects.insert(new_index.min(self.objects.len()), obj);
        true
    }

    /// The first thread with this color, or a new thread named after the color.
    pub fn thread_for_color(&mut self, color: Rgb) -> ThreadId {
        if let Some(t) = self.threads.iter().find(|t| t.color == color && !t.borer) {
            return t.id;
        }
        let n = self.threads.len() + 1;
        self.add_thread(format!("Thread {n} ({})", color.to_hex()), color)
    }

    /// The thread with the color nearest to `color` if it is near (ΔE 12 or
    /// less), else [`Design::thread_for_color`]: the thread of shapes of a
    /// color.
    pub fn nearest_thread(&mut self, color: Rgb) -> ThreadId {
        let lab = crate::Lab::of(color);
        let best = self
            .threads
            .iter()
            .filter(|t| !t.borer)
            .map(|t| (t.id, crate::Lab::of(t.color).distance(lab)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        match best {
            Some((id, dist)) if dist <= NEAR_THREAD_DE => id,
            _ => self.thread_for_color(color),
        }
    }

    /// Adds a thread to the palette and returns its id.
    pub fn add_thread(&mut self, name: impl Into<String>, color: Rgb) -> ThreadId {
        let id = ThreadId(self.threads.iter().map(|t| t.id.0 + 1).max().unwrap_or(0));
        self.threads.push(Thread {
            id,
            name: name.into(),
            color,
            brand: None,
            code: None,
            ..Default::default()
        });
        id
    }

    pub fn thread(&self, id: ThreadId) -> Option<&Thread> {
        self.threads.iter().find(|t| t.id == id)
    }

    /// Bounding box of all object geometry (control points included), before rotation.
    pub fn extents(&self) -> Option<BBox> {
        self.objects.iter().filter_map(|o| o.control_bbox()).reduce(BBox::union)
    }

    /// The design rotation as a transform about the hoop center.
    pub fn rotation_transform(&self) -> Transform {
        let c = self.hoop.center;
        Transform::translate(-c.x, -c.y)
            .then(Transform::rotate_deg(f64::from(self.rotation.degrees())))
            .then(Transform::translate(c.x, c.y))
    }

    /// From view coordinates (after the design rotation) to the hoop frame:
    /// the origin at the hoop center, the hoop straight (ADR 0032).
    pub fn hoop_transform(&self) -> Transform {
        let c = self.hoop.center;
        Transform::translate(-c.x, -c.y).then(Transform::rotate_deg(-self.hoop.angle_deg))
    }

    /// From the hoop frame (machine coordinates) back to view coordinates.
    pub fn from_hoop_transform(&self) -> Transform {
        let c = self.hoop.center;
        Transform::rotate_deg(self.hoop.angle_deg).then(Transform::translate(c.x, c.y))
    }

    /// From design coordinates to machine coordinates: the design
    /// rotation, then the hoop frame (ADR 0032).
    pub fn output_transform(&self) -> Transform {
        self.rotation_transform().then(self.hoop_transform())
    }

    /// The point of an anchor, in design coordinates. `None` for a place on
    /// the design box of a design with no objects that sew.
    pub fn anchor_point(&self, a: Anchor) -> Option<Point> {
        match a {
            Anchor::DesignBox { x, y } => {
                let out = self.output_transform();
                let v = self
                    .objects
                    .iter()
                    .filter(|o| o.kind.sews())
                    .flat_map(|o| {
                        o.kind
                            .paths()
                            .filter_map(|p| p.transformed(&out).control_bbox())
                            .collect::<Vec<_>>()
                    })
                    .reduce(BBox::union)?;
                let p = Point::new(v.min.x + x * v.width(), v.min.y + y * v.height());
                Some(out.inverse()?.apply(p))
            }
            Anchor::HoopCenter => Some(self.hoop.center),
            Anchor::Point { point } => Some(point),
        }
    }

    /// With auto centering, puts the hoop center at the center of the
    /// design. `Document` calls this after each edit.
    pub fn settle_hoop(&mut self) {
        if self.hoop.auto_center
            && let Some(b) = self.extents()
        {
            self.hoop.center = b.center();
        }
    }

    /// As [`Design::color_blocks`], for the objects that sew: vectors (ADR
    /// 0024) are left out, so they do not split a color block; and those that
    /// sew inside another object (ADR 0284).
    pub fn sewn_color_blocks(&self) -> Vec<(ThreadId, Vec<ObjectId>)> {
        let mut blocks: Vec<(ThreadId, Vec<ObjectId>)> = Vec::new();
        let inside = self.inserted();
        let own = |o: &DesignObject| o.kind.sews() && !inside.contains_key(&o.id);
        for o in self.objects.iter().filter(|o| own(o)) {
            match blocks.last_mut() {
                Some((t, ids)) if *t == o.thread => ids.push(o.id),
                _ => blocks.push((o.thread, vec![o.id])),
            }
        }
        blocks
    }

    /// Groups objects that follow each other with the same thread. This is
    /// the structure of the Sequence panel.
    pub fn color_blocks(&self) -> Vec<(ThreadId, Vec<ObjectId>)> {
        let mut blocks: Vec<(ThreadId, Vec<ObjectId>)> = Vec::new();
        for o in &self.objects {
            match blocks.last_mut() {
                Some((t, ids)) if *t == o.thread => ids.push(o.id),
                _ => blocks.push((o.thread, vec![o.id])),
            }
        }
        blocks
    }

    /// The zero of the rulers in view coordinates (ADR 0311).
    pub fn ruler_origin(&self) -> Point {
        self.ruler_zero.unwrap_or(self.hoop.center)
    }

    /// Compares all saved fields. Revisions are not compared.
    pub fn same_content(&self, o: &Design) -> bool {
        self.name == o.name
            && self.threads == o.threads
            && self.hoop == o.hoop
            && self.machine == o.machine
            && self.rotation == o.rotation
            && self.backdrops() == o.backdrops()
            && self.current_backdrop() == o.current_backdrop()
            && self.fabric_pictures == o.fabric_pictures
            && self.guides == o.guides
            && self.ruler_zero == o.ruler_zero
            && self.marks == o.marks
            && self.background == o.background
            && self.background_picture == o.background_picture
            && self.background_before == o.background_before
            && self.colorways == o.colorways
            && self.colorway == o.colorway
            && self.notes == o.notes
            && self.fabric == o.fabric
            && self.fabric_mix == o.fabric_mix
            && self.no_topping == o.no_topping
            && self.needles == o.needles
            && self.order == o.order
            && self.status == o.status
            && self.tags == o.tags
            && self.current == o.current
            && self.styles == o.styles
            && self.monograms == o.monograms
            && self.team_names == o.team_names
            && self.blends == o.blends
            && self.buttonholes == o.buttonholes
            && self.applique_origins == o.applique_origins
            && self.border_traces == o.border_traces
            && self.shape_links == o.shape_links
            && self.sketch_links == o.sketch_links
            && self.start_end == o.start_end
            && self.hooping == o.hooping
            && self.product == o.product
            && self.repeat == o.repeat
            && self.template_marks == o.template_marks
            && self.trim_gap_mm == o.trim_gap_mm
            && self.travel_stitch_mm == o.travel_stitch_mm
            && self.frame_out == o.frame_out
            && self.objects.len() == o.objects.len()
            && self.objects.iter().zip(&o.objects).all(|(a, b)| a.same_content(b))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use emb_geom::Path;

    use super::*;
    use crate::RunningParams;

    pub(crate) fn line(x0: f64, x1: f64) -> ObjectKind {
        ObjectKind::Running {
            path: Path::new().move_to(Point::new(x0, 0.0)).line_to(Point::new(x1, 0.0)),
            params: RunningParams::default(),
        }
    }

    #[test]
    fn object_mut_copies_on_write() {
        let mut d = Design::new("t");
        let t = d.add_thread("Red", Rgb(255, 0, 0));
        let id = d.add_object(t, line(0.0, 10.0));
        let snapshot = d.clone();
        let rev0 = d.object(id).unwrap().revision;

        d.object_mut(id).unwrap().name = Some("changed".into());

        assert!(d.object(id).unwrap().revision > rev0);
        assert_eq!(snapshot.object(id).unwrap().revision, rev0);
        assert_eq!(snapshot.object(id).unwrap().name, None);
    }

    #[test]
    fn unchanged_objects_stay_shared() {
        let mut d = Design::new("t");
        let a = d.add_object(ThreadId(0), line(0.0, 1.0));
        let b = d.add_object(ThreadId(0), line(2.0, 3.0));
        let snapshot = d.clone();
        d.object_mut(a).unwrap().name = Some("x".into());
        let ib = d.index_of(b).unwrap();
        assert!(Arc::ptr_eq(&d.objects()[ib], &snapshot.objects()[ib]));
    }

    #[test]
    fn color_blocks_follow_sew_order() {
        let mut d = Design::new("t");
        let a = d.add_object(ThreadId(0), line(0.0, 1.0));
        let b = d.add_object(ThreadId(0), line(0.0, 1.0));
        let c = d.add_object(ThreadId(1), line(0.0, 1.0));
        let e = d.add_object(ThreadId(0), line(0.0, 1.0));
        assert_eq!(
            d.color_blocks(),
            vec![
                (ThreadId(0), vec![a, b]),
                (ThreadId(1), vec![c]),
                (ThreadId(0), vec![e])
            ]
        );
        d.move_object(e, 0);
        assert_eq!(d.color_blocks()[0], (ThreadId(0), vec![e, a, b]));
    }

    #[test]
    fn output_transform_turns_the_hoop_back() {
        let mut d = Design::new("t");
        d.hoop.center = Point::new(10.0, 0.0);
        d.hoop.angle_deg = 90.0;
        // A point right of the center is above it (at the back) in a hoop
        // that turned 90° clockwise.
        let p = d.output_transform().apply(Point::new(20.0, 0.0));
        assert!(p.distance(Point::new(0.0, -10.0)) < 1e-9, "{p:?}");
        d.rotation = Rotation::Deg90;
        let q = d.output_transform().apply(Point::new(20.0, 0.0));
        assert!(q.distance(Point::new(10.0, 0.0)) < 1e-9, "{q:?}");
    }

    #[test]
    fn anchors_on_the_design_box_follow_the_hoop() {
        let mut d = Design::new("t");
        d.add_object(ThreadId(0), line(10.0, 30.0));
        let left = Anchor::DesignBox { x: 0.0, y: 0.5 };
        assert_eq!(d.anchor_point(left), Some(Point::new(10.0, 0.0)));
        // Turned 90°, the line goes down from its start: its top is the start.
        d.rotation = Rotation::Deg90;
        let top = d.anchor_point(Anchor::DesignBox { x: 0.5, y: 0.0 }).unwrap();
        assert!(top.distance(Point::new(10.0, 0.0)) < 1e-9, "{top:?}");
        assert_eq!(d.anchor_point(Anchor::HoopCenter), Some(Point::ZERO));
        assert_eq!(Design::new("e").anchor_point(Anchor::DESIGN_CENTER), None);
    }

    #[test]
    fn auto_center_follows_the_design() {
        let mut doc = crate::Document::new(Design::new("t"));
        doc.edit("Auto", |d| d.hoop.auto_center = true);
        doc.edit("Add", |d| d.add_object(ThreadId(0), line(10.0, 30.0)));
        assert_eq!(doc.design().hoop.center, Point::new(20.0, 0.0));
        doc.undo();
        assert_eq!(doc.design().hoop.center, Point::ZERO);
    }

    #[test]
    fn rotation_about_hoop_center() {
        let mut d = Design::new("t");
        d.hoop.center = Point::new(10.0, 0.0);
        d.rotation = Rotation::Deg90;
        let p = d.rotation_transform().apply(Point::new(20.0, 0.0));
        assert_eq!(p, Point::new(10.0, 10.0));
    }
}
