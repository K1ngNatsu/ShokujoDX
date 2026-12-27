//! Pictures in a design (P29, ADR 0300 and 0301): more than one backdrop
//! picture, and the pictures of fabrics.
//!
//! **Backdrops.** `Design::backdrop` is the picture that the picture tools
//! work on (the current one), as before. The others are in
//! `Design::pictures`, from the bottom to the top, and
//! `Design::backdrop_at` is the place of the current one between them.
//!
//! **Fabrics.** `Design::fabric_pictures` has each picture of a fabric one
//! time, with its real width: one repeat of the fabric. The background of
//! the design (`Design::background_picture`, also for each colorway) and the
//! pieces of appliqué ([`FabricFit`]) name a picture by its number, so a
//! quilt with fifty pieces of one fabric has one picture in its file.
//!
//! The bytes are shared (`Arc`): an undo step does not copy them.

use std::sync::Arc;

use emb_geom::{Point, Transform, math};
use serde::{Deserialize, Serialize};

use crate::{Backdrop, Design, DesignObject, ObjectKind, Rgb};

/// The most backdrop pictures of a design, with the current one.
pub const MAX_BACKDROPS: usize = 64;
/// The most pictures of fabrics of a design.
pub const MAX_FABRIC_PICTURES: usize = 64;
/// The most bytes of all the pictures of a design with more than one
/// picture: a file of 1 GB does not open on each computer.
pub const MAX_PICTURE_BYTES: usize = 512 * 1024 * 1024;
/// The limits of the real width of a picture of a fabric, mm.
pub const FABRIC_WIDTH_MM: std::ops::RangeInclusive<f64> = 1.0..=5000.0;
/// The longest side of a picture of a fabric, pixels. The program makes a
/// larger picture smaller before it goes in the design.
pub const MAX_FABRIC_PX: u32 = 2048;

/// A picture of a fabric: one repeat, at its real size.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FabricPicture {
    /// The number that the pieces and the background name it by.
    pub id: u32,
    pub name: String,
    /// The image file bytes (PNG or JPEG), saved as base64.
    #[serde(
        serialize_with = "crate::backdrop::to_base64",
        deserialize_with = "crate::backdrop::from_base64"
    )]
    pub data: Arc<Vec<u8>>,
    pub pixels: (u32, u32),
    /// The real width of the fabric in the picture, mm. The fabric repeats
    /// after it.
    pub width_mm: f64,
    /// The mean color of the picture: where only one color can show.
    pub color: Rgb,
}

impl PartialEq for FabricPicture {
    fn eq(&self, o: &Self) -> bool {
        self.id == o.id
            && self.name == o.name
            && (Arc::ptr_eq(&self.data, &o.data) || self.data == o.data)
            && self.pixels == o.pixels
            && self.width_mm == o.width_mm
            && self.color == o.color
    }
}

impl FabricPicture {
    pub fn height_mm(&self) -> f64 {
        self.width_mm * f64::from(self.pixels.1.max(1)) / f64::from(self.pixels.0.max(1))
    }

    /// The same fabric, whatever its number.
    fn same_fabric(&self, o: &FabricPicture) -> bool {
        FabricPicture {
            id: self.id,
            ..o.clone()
        } == *self
    }

    /// The numbers of the picture are those of a real picture.
    pub(crate) fn is_right(&self) -> bool {
        let side = 1..=4 * MAX_FABRIC_PX;
        FABRIC_WIDTH_MM.contains(&self.width_mm) && side.contains(&self.pixels.0) && side.contains(&self.pixels.1)
    }
}

/// The background colors of a colorway with no picture of a fabric.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlainBackground {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Rgb>,
    /// The second color (`Design::fabric_mix`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mix: Option<Rgb>,
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

fn no_move(p: &Point) -> bool {
    *p == Point::ZERO
}

/// The fabric of a piece: the number of the picture, and how the fabric
/// lies under the piece. With no turn and no move, the middle of the
/// picture is at the middle of the piece ([`crate::AppliquePiece::middle`]).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FabricFit {
    pub picture: u32,
    /// Degrees, clockwise on the screen.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub angle_deg: f64,
    /// How far the fabric moves from there, mm.
    #[serde(default, skip_serializing_if = "no_move")]
    pub offset: Point,
}

impl FabricFit {
    pub fn new(picture: u32) -> FabricFit {
        FabricFit {
            picture,
            angle_deg: 0.0,
            offset: Point::ZERO,
        }
    }

    /// The fabric turns and moves with its piece. It does not change its
    /// size, and a mirror does not turn its picture round.
    pub(crate) fn transform(&mut self, t: &Transform) {
        let (s, c) = math::sin_cos_deg(self.angle_deg);
        let v = t.apply_vector(Point::new(c, s));
        if v.length_sq() > 0.0 {
            let a = math::to_degrees(math::atan2(v.y, v.x)).rem_euclid(360.0);
            // Remove rounding noise near whole degrees.
            let r = a.round();
            self.angle_deg = if (a - r).abs() < 1e-9 { r.rem_euclid(360.0) } else { a };
        }
        self.offset = t.apply_vector(self.offset);
    }
}

/// The pieces of appliqué of `o` for a change (none for other kinds).
fn pieces_mut(o: &mut DesignObject) -> &mut [crate::AppliquePiece] {
    match &mut o.kind {
        ObjectKind::Applique { pieces, .. } => pieces,
        _ => &mut [],
    }
}

fn pieces_of(o: &DesignObject) -> &[crate::AppliquePiece] {
    match &o.kind {
        ObjectKind::Applique { pieces, .. } => pieces,
        _ => &[],
    }
}

impl Design {
    // ---- Backdrops ----

    /// The backdrop pictures, from the bottom to the top.
    pub fn backdrops(&self) -> Vec<&Backdrop> {
        let mut all: Vec<&Backdrop> = self.pictures.iter().collect();
        if let Some(b) = &self.backdrop {
            all.insert(self.backdrop_at.min(all.len()), b);
        }
        all
    }

    /// The place of the current picture in [`Design::backdrops`].
    pub fn current_backdrop(&self) -> Option<usize> {
        self.backdrop
            .is_some()
            .then(|| self.backdrop_at.min(self.pictures.len()))
    }

    /// Makes picture `i` of [`Design::backdrops`] the current one. `false`
    /// if it is not there, or if it is the current one already.
    pub fn set_current_backdrop(&mut self, i: usize) -> bool {
        if self.current_backdrop() == Some(i) || i >= self.backdrops().len() {
            return false;
        }
        let at = self.backdrop_at.min(self.pictures.len());
        if let Some(b) = self.backdrop.take() {
            self.pictures.insert(at, b);
        }
        self.backdrop = Some(self.pictures.remove(i));
        self.backdrop_at = i;
        true
    }

    /// Puts a picture on top of the others and makes it the current one.
    pub fn add_backdrop(&mut self, b: Backdrop) {
        let at = self.backdrop_at.min(self.pictures.len());
        if let Some(old) = self.backdrop.replace(b) {
            self.pictures.insert(at, old);
        }
        self.backdrop_at = self.pictures.len();
    }

    /// Removes the current picture. The one under it is the current one
    /// then, else the one over it.
    pub fn remove_backdrop(&mut self) -> Option<Backdrop> {
        let gone = self.backdrop.take();
        let at = self.backdrop_at.min(self.pictures.len());
        self.backdrop_at = 0;
        if !self.pictures.is_empty() {
            let i = at.saturating_sub(1);
            self.backdrop = Some(self.pictures.remove(i));
            self.backdrop_at = i;
        }
        gone
    }

    /// Moves the current picture one place up or down. `false` if it cannot.
    pub fn move_backdrop(&mut self, up: bool) -> bool {
        let Some(at) = self.current_backdrop() else {
            return false;
        };
        let to = if up { at + 1 } else { at.wrapping_sub(1) };
        let there = to <= self.pictures.len();
        if there {
            self.backdrop_at = to;
        }
        there
    }

    /// Removes all the backdrop pictures.
    pub fn clear_backdrops(&mut self) {
        self.backdrop = None;
        self.pictures.clear();
        self.backdrop_at = 0;
    }

    // ---- Fabrics ----

    /// The color of a piece of appliqué where one color shows: the mean
    /// color of its picture, else its color.
    pub fn piece_color(&self, pc: &crate::AppliquePiece, params: &crate::AppliqueParams) -> Rgb {
        let picture = pc.picture.and_then(|f| self.fabric_picture(f.picture));
        picture.map_or_else(|| pc.fabric_color(params), |p| p.color)
    }

    pub fn fabric_picture(&self, id: u32) -> Option<&FabricPicture> {
        self.fabric_pictures.iter().find(|p| p.id == id)
    }

    /// The picture of the fabric behind the design, if there is one.
    pub fn background_fabric(&self) -> Option<&FabricPicture> {
        self.background
            .and(self.background_picture)
            .and_then(|id| self.fabric_picture(id))
    }

    /// Adds a picture of a fabric (with a new number) and returns its
    /// number. A picture that is there already is not added again.
    pub fn add_fabric_picture(&mut self, mut p: FabricPicture) -> u32 {
        if let Some(old) = self.fabric_pictures.iter().find(|o| o.same_fabric(&p)) {
            return old.id;
        }
        let used = self.fabric_pictures.iter().map(|p| p.id).max().unwrap_or(0);
        p.id = match used.checked_add(1) {
            Some(id) => id,
            // The last number is used (a damaged file): the first free one.
            None => (1..u32::MAX).find(|id| self.fabric_picture(*id).is_none()).unwrap_or(1),
        };
        let id = p.id;
        self.fabric_pictures.push(p);
        id
    }

    /// Puts the fabric `id` behind the design; `None`: the background color
    /// of before the picture. The mean color of the fabric is the background
    /// color, for all that shows one color.
    pub fn set_background_picture(&mut self, id: Option<u32>) {
        let plain = PlainBackground {
            color: self.background,
            mix: self.fabric_mix,
        };
        let old = self.background_fabric().is_some();
        match id.and_then(|id| self.fabric_picture(id)).map(|p| p.color) {
            Some(c) => {
                if !old {
                    self.background_before = Some(plain);
                }
                self.background = Some(c);
                self.fabric_mix = None;
            }
            None => {
                if let Some(b) = self.background_before.take().filter(|_| old) {
                    (self.background, self.fabric_mix) = (b.color, b.mix);
                }
            }
        }
        self.background_picture = id;
    }

    /// Sets the background color: a color takes the place of the picture of
    /// a fabric.
    pub fn set_background_color(&mut self, color: Option<Rgb>) {
        self.background = color;
        self.background_picture = None;
        self.background_before = None;
    }

    /// Removes the picture `id`: the pieces and the backgrounds show their
    /// color again.
    pub fn remove_fabric_picture(&mut self, id: u32) {
        if self.background_picture == Some(id) {
            self.set_background_picture(None);
        }
        self.fabric_pictures.retain(|p| p.id != id);
        for c in self.colorways.iter_mut().filter(|c| c.background_picture == Some(id)) {
            c.background_picture = None;
            if let Some(b) = c.background_before.take() {
                (c.background, c.fabric_mix) = (b.color, b.mix);
            }
        }
        let uses = |o: &DesignObject| pieces_of(o).iter().any(|p| p.picture.is_some_and(|f| f.picture == id));
        for oid in self
            .objects
            .iter()
            .filter(|o| uses(o))
            .map(|o| o.id)
            .collect::<Vec<_>>()
        {
            if let Some(o) = self.object_mut(oid) {
                for p in pieces_mut(o) {
                    p.picture = p.picture.filter(|f| f.picture != id);
                }
            }
        }
    }

    /// The number of pieces that have the fabric `id`.
    pub fn pieces_with_fabric(&self, id: u32) -> usize {
        let pieces = self.objects.iter().flat_map(|o| pieces_of(o));
        pieces.filter(|p| p.picture.is_some_and(|f| f.picture == id)).count()
    }

    /// The pictures of the fabrics of `objects`, for a clipboard.
    pub fn fabric_pictures_of<'a>(&self, objects: impl IntoIterator<Item = &'a DesignObject>) -> Vec<FabricPicture> {
        let used: std::collections::BTreeSet<u32> = objects
            .into_iter()
            .flat_map(|o| pieces_of(o).iter().filter_map(|p| p.picture))
            .map(|f| f.picture)
            .collect();
        (self.fabric_pictures.iter())
            .filter(|p| used.contains(&p.id))
            .cloned()
            .collect()
    }

    /// Gives the pieces of `objects` (from another design) the numbers that
    /// their fabrics have in this design: a fabric of `pictures` that is not
    /// here is added. A number with no picture goes.
    pub fn take_fabrics(&mut self, objects: &mut [DesignObject], pictures: &[FabricPicture]) {
        let mut map: std::collections::BTreeMap<u32, Option<u32>> = std::collections::BTreeMap::new();
        for p in objects.iter_mut().flat_map(|o| pieces_mut(o).iter_mut()) {
            let Some(mut f) = p.picture else { continue };
            let new = *map.entry(f.picture).or_insert_with(|| {
                let there = pictures.iter().find(|q| q.id == f.picture).cloned();
                there.map(|q| self.add_fabric_picture(q))
            });
            p.picture = new.map(|id| {
                f.picture = id;
                f
            });
        }
    }

    /// The object `kind` of this design with the color of its fabric in place
    /// of its picture: for a letter of a font or a key, which have no pictures.
    pub fn with_plain_fabric(&self, mut kind: ObjectKind) -> ObjectKind {
        if let ObjectKind::Applique { pieces, .. } = &mut kind {
            for p in pieces {
                if let Some(f) = p.picture.take() {
                    p.fabric = self.fabric_picture(f.picture).map(|q| q.color).or(p.fabric);
                }
            }
        }
        kind
    }

    /// What is wrong with the pictures of the design, if they are more or
    /// larger than a design can keep, or have no real size.
    pub(crate) fn wrong_pictures(&self) -> Option<&'static str> {
        use emb_geom::text::tr;
        if self.pictures.is_empty() && self.fabric_pictures.is_empty() {
            return None;
        }
        if self.pictures.len() >= MAX_BACKDROPS {
            return Some(tr("the design has too many backdrop pictures"));
        }
        if self.fabric_pictures.len() > MAX_FABRIC_PICTURES {
            return Some(tr("the design has too many pictures of fabrics"));
        }
        let bytes = (self.backdrops().iter().map(|b| b.data.len()))
            .chain(self.fabric_pictures.iter().map(|p| p.data.len()))
            .sum::<usize>();
        if bytes > MAX_PICTURE_BYTES {
            return Some(tr("the pictures of the design are too large"));
        }
        if !self.fabric_pictures.iter().all(FabricPicture::is_right) {
            return Some(tr("a picture of a fabric has no real size"));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::{BBox, Path};

    use super::*;
    use crate::{AppliqueParams, AppliquePiece, Document, project};

    fn picture(name: &str) -> Backdrop {
        Backdrop::new(name, name.as_bytes().to_vec(), (4, 2), Point::ZERO, 50.0)
    }

    fn fabric(name: &str, color: Rgb) -> FabricPicture {
        FabricPicture {
            id: 0,
            name: name.into(),
            data: Arc::new(name.as_bytes().to_vec()),
            pixels: (20, 10),
            width_mm: 80.0,
            color,
        }
    }

    fn names(d: &Design) -> String {
        let at = d.current_backdrop();
        let mark = |i: usize| if Some(i) == at { "*" } else { "" };
        let all = d.backdrops();
        all.iter()
            .enumerate()
            .map(|(i, b)| format!("{}{}", b.name, mark(i)))
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn piece() -> ObjectKind {
        let square = Path::rect(BBox::new(Point::ZERO, Point::new(20.0, 20.0)));
        ObjectKind::Applique {
            pieces: vec![AppliquePiece::new(square, Vec::new())],
            params: AppliqueParams::default(),
        }
    }

    #[test]
    fn more_backdrops_keep_their_order() {
        let mut d = Design::new("p");
        assert!(d.current_backdrop().is_none() && !d.set_current_backdrop(0) && !d.move_backdrop(true));
        for n in ["a", "b", "c"] {
            d.add_backdrop(picture(n));
        }
        assert_eq!(names(&d), "a b c*");
        // To choose a picture does not change what is on top.
        assert!(d.set_current_backdrop(0) && !d.set_current_backdrop(0) && !d.set_current_backdrop(3));
        assert_eq!(names(&d), "a* b c");
        assert!(d.move_backdrop(true) && !d.set_current_backdrop(1));
        assert_eq!(names(&d), "b a* c");
        assert!(d.move_backdrop(true) && !d.move_backdrop(true));
        assert_eq!(names(&d), "b c a*");
        // A new one goes on top, also when another is the current one.
        d.set_current_backdrop(0);
        d.add_backdrop(picture("d"));
        assert_eq!(names(&d), "b c a d*");
        d.set_current_backdrop(1);
        let back = project::from_str(&project::to_string(&d)).unwrap();
        assert!(back.same_content(&d));
        assert_eq!(names(&back), "b c* a d");
        d.remove_backdrop();
        assert_eq!(names(&d), "b* a d");
        for _ in 0..3 {
            assert!(d.remove_backdrop().is_some());
        }
        assert!(d.backdrops().is_empty() && d.remove_backdrop().is_none());
    }

    #[test]
    fn a_design_with_one_picture_or_none_has_the_file_of_before() {
        let mut d = Design::new("p");
        let none = project::to_string(&d);
        for word in ["pictures", "backdrop", "fabric_pictures", "background_picture"] {
            assert!(!none.contains(word), "{word}");
        }
        assert!(none.contains("\"version\": 1"));
        d.add_backdrop(picture("a"));
        let one = project::to_string(&d);
        assert!(one.contains("\"backdrop\"") && !one.contains("backdrop_at") && one.contains("\"version\": 1"));
        // Pictures do not change what sews: an older program opens the file.
        d.add_backdrop(picture("b"));
        assert!(project::to_string(&d).contains("\"version\": 1"));
        d.clear_backdrops();
        assert_eq!(project::to_string(&d), none);
        let id = d.add_fabric_picture(fabric("dots", Rgb(1, 2, 3)));
        assert!(project::to_string(&d).contains("\"version\": 1"));
        d.remove_fabric_picture(id);
        assert_eq!(project::to_string(&d), none);
    }

    #[test]
    fn the_background_of_before_a_picture_comes_back() {
        let mut d = Design::new("p");
        let a = d.add_fabric_picture(fabric("dots", Rgb(1, 2, 3)));
        let b = d.add_fabric_picture(fabric("lines", Rgb(4, 5, 6)));
        for (color, mix) in [(None, None), (Some(Rgb(9, 9, 9)), Some(Rgb(8, 8, 8)))] {
            (d.background, d.fabric_mix) = (color, mix);
            let plain = d.clone();
            d.set_background_picture(Some(a));
            d.set_background_picture(Some(b));
            assert_eq!((d.background, d.fabric_mix), (Some(Rgb(4, 5, 6)), None));
            let mut d2 = project::from_str(&project::to_string(&d)).unwrap();
            d2.set_background_picture(None);
            assert!(d2.same_content(&plain));
            d.set_background_picture(None);
            assert!(d.same_content(&plain));
            d.set_background_picture(None);
            assert!(d.same_content(&plain));
        }
        // A color that the user sets after it stays.
        d.set_background_picture(Some(a));
        d.set_background_color(Some(Rgb(7, 7, 7)));
        d.set_background_picture(None);
        assert_eq!(d.background, Some(Rgb(7, 7, 7)));
        // Each colorway has its own, also when the picture goes.
        d.set_background_picture(Some(a));
        d.add_colorway("two");
        d.set_background_color(Some(Rgb(5, 5, 5)));
        d.set_background_picture(Some(a));
        d.remove_fabric_picture(a);
        assert_eq!(d.background, Some(Rgb(5, 5, 5)));
        d.switch_colorway(0);
        assert_eq!((d.background, d.background_picture), (Some(Rgb(7, 7, 7)), None));
    }

    #[test]
    fn undo_and_copies_share_the_bytes() {
        let mut doc = Document::new(Design::new("p"));
        let id = doc.edit("Fabric", |d| {
            d.add_backdrop(picture("a"));
            d.add_backdrop(picture("b"));
            d.add_fabric_picture(fabric("dots", Rgb(1, 2, 3)))
        });
        let data = doc.design().fabric_picture(id).unwrap().data.clone();
        let count = Arc::strong_count(&data);
        for k in 0..20 {
            doc.edit("Name", |d| d.name = k.to_string());
        }
        // One more owner for each undo step, no copy of the bytes.
        assert_eq!(Arc::strong_count(&data), count + 20);
        assert!(Arc::ptr_eq(&doc.design().fabric_pictures[0].data, &data));
        doc.undo();
        assert_eq!(names(doc.design()), "a b*");
    }

    #[test]
    fn fabrics_go_with_the_colorways_and_the_pieces() {
        let mut d = Design::new("p");
        let t = d.add_thread("red", Rgb(200, 0, 0));
        let a = d.add_fabric_picture(fabric("dots", Rgb(1, 2, 3)));
        let b = d.add_fabric_picture(fabric("lines", Rgb(4, 5, 6)));
        assert_ne!(a, b);
        assert_eq!(d.add_fabric_picture(fabric("dots", Rgb(1, 2, 3))), a, "one time");
        d.set_background_picture(Some(a));
        assert_eq!(d.background, Some(Rgb(1, 2, 3)));
        d.add_colorway("Second");
        d.set_background_picture(Some(b));
        d.switch_colorway(0);
        assert_eq!(d.background_fabric().unwrap().name, "dots");
        d.switch_colorway(1);
        assert_eq!(d.background_fabric().unwrap().name, "lines");
        let o = d.add_object(t, piece());
        pieces_mut(d.object_mut(o).unwrap())[0].picture = Some(FabricFit::new(b));
        assert_eq!((d.pieces_with_fabric(a), d.pieces_with_fabric(b)), (0, 1));
        let back = project::from_str(&project::to_string(&d)).unwrap();
        assert!(back.same_content(&d));
        // A copy in another design takes its fabric with it, one time.
        let objects = vec![d.object(o).unwrap().clone(), d.object(o).unwrap().clone()];
        let clip = d.fabric_pictures_of(&objects);
        assert_eq!(clip.len(), 1);
        let mut other = Design::new("q");
        other.add_fabric_picture(fabric("other", Rgb(9, 9, 9)));
        let new = other.paste_objects_with(&objects, &d.threads, &clip);
        assert_eq!(other.fabric_pictures.len(), 2);
        for id in new {
            let f = pieces_of(other.object(id).unwrap())[0].picture.unwrap();
            assert_eq!(other.fabric_picture(f.picture).unwrap().name, "lines");
        }
        // A copy with no pictures (from an older program) has no fabric.
        let mut third = Design::new("r");
        let id = third.paste_objects(&objects[..1], &d.threads)[0];
        assert!(pieces_of(third.object(id).unwrap())[0].picture.is_none());
        // Without the picture, the background is as before it.
        d.remove_fabric_picture(b);
        assert_eq!((d.background, d.background_picture), (None, None));
        assert!(pieces_of(d.object(o).unwrap())[0].picture.is_none());
        d.switch_colorway(0);
        assert!(d.background_fabric().is_some());
    }

    #[test]
    fn wrong_pictures_are_refused() {
        let good = || {
            let mut d = Design::new("p");
            d.add_fabric_picture(fabric("dots", Rgb(1, 2, 3)));
            d
        };
        let bad = |f: &dyn Fn(&mut Design)| {
            let mut d = good();
            f(&mut d);
            // The file does not open, and the program does not make the design.
            assert!(project::from_str(&project::to_string(&d)).is_err());
            assert!(project::out_of_range(&d, Some(&good())).is_some());
        };
        bad(&|d| d.fabric_pictures[0].width_mm = 0.0);
        bad(&|d| d.fabric_pictures[0].width_mm = -80.0);
        bad(&|d| d.fabric_pictures[0].width_mm = 1e9);
        bad(&|d| d.fabric_pictures[0].pixels = (0, 10));
        bad(&|d| d.fabric_pictures[0].pixels = (u32::MAX, 1));
        bad(&|d| d.fabric_pictures = vec![d.fabric_pictures[0].clone(); MAX_FABRIC_PICTURES + 1]);
        bad(&|d| {
            for _ in 0..=MAX_BACKDROPS {
                d.add_backdrop(picture("a"));
            }
        });
        bad(&|d| {
            d.add_backdrop(picture("a"));
            d.add_backdrop(picture("b"));
            d.pictures[0].width_mm = 1e300;
        });
        bad(&|d| {
            let t = d.add_thread("red", Rgb(200, 0, 0));
            let id = d.add_object(t, piece());
            let mut fit = FabricFit::new(1);
            fit.offset = Point::new(1e12, 0.0);
            pieces_mut(d.object_mut(id).unwrap())[0].picture = Some(fit);
        });
        // A number with no picture does no harm.
        let mut d = good();
        d.set_background_picture(Some(77));
        assert!(d.background_fabric().is_none());
        let back = project::from_str(&project::to_string(&d)).unwrap();
        assert!(back.background_fabric().is_none());
        // The last number: the next picture gets a free one.
        d.fabric_pictures[0].id = u32::MAX;
        assert_eq!(d.add_fabric_picture(fabric("lines", Rgb(0, 0, 0))), 1);
    }
}
