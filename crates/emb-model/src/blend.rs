//! Color blends (P31 Milestone 7, ADR 0327): the ready-made blends of the
//! program, the blends of the user, and the rows that the layers of a blend
//! share.
//!
//! A blend is two or more layers of one shape, each in its color. Each layer
//! has a density in percent at five places from the start to the end, straight
//! between them. The layers share the rows of the shape: where the densities
//! together are 100 %, each row sews in one color, so the blend has no more
//! thread than the shape in one color. The blends are our own designs.

use serde::{Deserialize, Serialize};

use crate::object::{Accordion, ColumnPattern, FillParams, FillPattern, ObjectKind};
use crate::{BlendRecord, Design, ObjectId, Rgb, ThreadId, Underlay};

/// The densities of a layer at the start, at a quarter, in the middle, at
/// three quarters and at the end, in percent.
pub type Densities = [f64; 5];

/// The largest density of a layer, percent.
pub const MAX_DENSITY: f64 = 100.0;
/// The most layers of a blend.
pub const MAX_LAYERS: usize = 8;

/// The value at `t` (0 to 1) of five values with straight lines between.
fn at(v: &Densities, t: f64) -> f64 {
    let x = if t.is_finite() { t.clamp(0.0, 1.0) * 4.0 } else { 0.0 };
    let i = (x as usize).min(3);
    v[i] + (v[i + 1] - v[i]) * (x - i as f64)
}

/// The mean density of a layer.
pub fn mean(d: &Densities) -> f64 {
    ((d[0] + d[4]) / 2.0 + d[1] + d[2] + d[3]) / 4.0
}

/// The rows of a layer of a blend: at each place it has the part of the rows
/// between `from` and `to` (percent of all rows; more than 100 starts again
/// at 0). Row `k` has the number `k` times the golden ratio, without its whole
/// part, so the rows of each part are spread evenly, and two layers whose
/// parts do not meet have no row together.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RowShare {
    pub from: Densities,
    pub to: Densities,
    /// The rows are counted from the other end (a column that sews from its
    /// end). Not in a file.
    #[serde(skip)]
    flip: bool,
}

/// The fraction part of the golden ratio.
const GOLDEN: f64 = 0.618_033_988_749_894_9;

impl RowShare {
    /// The share of each layer with the densities `layers`, in sew order.
    pub fn of_layers(layers: &[Densities]) -> Vec<RowShare> {
        let mut from = [0.0; 5];
        layers
            .iter()
            .map(|d| {
                let mut to = from;
                for (t, d) in to.iter_mut().zip(d) {
                    *t += if d.is_finite() { d.clamp(0.0, MAX_DENSITY) } else { 0.0 };
                }
                let share = RowShare { from, to, flip: false };
                from = to;
                share
            })
            .collect()
    }

    /// The densities of the layer.
    pub fn densities(&self) -> Densities {
        std::array::from_fn(|i| {
            let d = self.to[i] - self.from[i];
            if d.is_finite() { d.clamp(0.0, MAX_DENSITY) } else { 0.0 }
        })
    }

    /// `true` if the layer has row `k` at the place `t` (0 to 1). `last` is
    /// the number of the last row (for a column that sews from its end).
    pub fn sews(&self, k: i64, last: i64, t: f64) -> bool {
        let (k, t) = if self.flip { (last - k, 1.0 - t) } else { (k, t) };
        let (from, to) = (at(&self.from, t) / 100.0, at(&self.to, t) / 100.0);
        let part = to - from;
        if !part.is_finite() || !from.is_finite() || part <= 1e-9 {
            return false;
        }
        let x = (k.rem_euclid(1 << 30) as f64 * GOLDEN).fract();
        part >= 1.0 - 1e-9 || (x - from).rem_euclid(1.0) < part
    }

    /// The share of the object with its start at its end.
    pub fn reversed(&self) -> RowShare {
        let turn = |v: &Densities| std::array::from_fn(|i| v[4 - i]);
        RowShare {
            from: turn(&self.from),
            to: turn(&self.to),
            flip: self.flip,
        }
    }

    /// The same rows, counted from the other end.
    pub fn from_the_end(&self) -> RowShare {
        RowShare {
            flip: !self.flip,
            ..*self
        }
    }

    /// The share of the part `span` (0 to 1) of the object.
    pub fn part(&self, span: (f64, f64)) -> RowShare {
        let cut = |v: &Densities| std::array::from_fn(|i| at(v, span.0 + (span.1 - span.0) * i as f64 / 4.0));
        RowShare {
            from: cut(&self.from),
            to: cut(&self.to),
            flip: self.flip,
        }
    }
}

/// The densities of a layer with an accordion profile (a blend of a version
/// before the row shares; `None`: all of them 100 %).
pub fn densities_of(a: Option<&Accordion>) -> Densities {
    std::array::from_fn(|i| a.map_or(100.0, |a| 100.0 / a.factor(i as f64 / 4.0)))
}

/// Gives the part `part` of the fill `whole` (cut for a hooping) its part of
/// the densities, so a blend goes on over the cut.
pub(crate) fn share_of_part(whole: &ObjectKind, part: &mut ObjectKind) {
    let across = |k: &ObjectKind| {
        let ObjectKind::Fill { outer, params, .. } = k else {
            return None;
        };
        // The rows of the other types have no straight way across.
        params.share.as_ref().filter(|_| params.is_row_type())?;
        let (s, c) = emb_geom::math::sin_cos_deg(params.angle_deg);
        let v = outer
            .flatten(0.05)
            .into_iter()
            .flat_map(|l| l.points)
            .map(|p| p.y * c - p.x * s);
        let (lo, hi) = v.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
        (hi > lo).then_some((lo, hi))
    };
    let (Some(w), Some(p)) = (across(whole), across(part)) else {
        return;
    };
    if let ObjectKind::Fill { params, .. } = part
        && let Some(s) = &mut params.share
    {
        let at = |v: f64| ((v - w.0) / (w.1 - w.0)).clamp(0.0, 1.0);
        **s = s.part((at(p.0), at(p.1)));
    }
}

/// The densities `layers`, changed so that they are 100 % together at each
/// place. A place where no layer has rows gets the same part of each layer.
pub fn share_out(layers: &[Densities]) -> Vec<Densities> {
    let sums: Densities = std::array::from_fn(|k| layers.iter().map(|d| d[k]).sum());
    let one = |d: &Densities| {
        std::array::from_fn(|k| {
            if sums[k] > 1e-9 {
                d[k] * 100.0 / sums[k]
            } else {
                100.0 / layers.len() as f64
            }
        })
    };
    layers.iter().map(one).collect()
}

/// A layer of a [`Blend`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlendLayer {
    pub color: Rgb,
    pub density: Densities,
}

/// A blend of the program or of the user, for any shape. A design does not
/// need it any more when it is made: the layers have their own settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Blend {
    pub name: String,
    pub layers: Vec<BlendLayer>,
}

impl Blend {
    /// The numbers and the counts are in their limits (a file can come from
    /// another person).
    pub fn is_sound(&self) -> bool {
        let name = self.name.chars().count();
        (1..=crate::split::MAX_NAME).contains(&name)
            && (2..=MAX_LAYERS).contains(&self.layers.len())
            && (self.layers.iter().flat_map(|l| l.density)).all(|d| (0.0..=MAX_DENSITY).contains(&d))
            && (self.layers.iter()).all(|l| l.density.iter().any(|d| *d > 0.0))
    }

    /// The colors of `n` rows from the start to the end, for a picture of the
    /// blend (`None`: an open row).
    pub fn rows(&self, n: usize) -> Vec<Option<Rgb>> {
        let densities: Vec<Densities> = self.layers.iter().map(|l| l.density).collect();
        let shares = RowShare::of_layers(&densities);
        (0..n)
            .map(|k| {
                let t = (k as f64 + 0.5) / n.max(1) as f64;
                let i = shares.iter().rposition(|s| s.sews(k as i64, n as i64 - 1, t))?;
                Some(self.layers[i].color)
            })
            .collect()
    }
}

/// The ready-made blends, in the order of the list.
pub fn blends() -> Vec<Blend> {
    const TWO: [Densities; 2] = [[100.0, 75.0, 50.0, 25.0, 0.0], [0.0, 25.0, 50.0, 75.0, 100.0]];
    const THREE: [Densities; 3] = [
        [100.0, 50.0, 0.0, 0.0, 0.0],
        [0.0, 50.0, 100.0, 50.0, 0.0],
        [0.0, 0.0, 0.0, 50.0, 100.0],
    ];
    const FOUR: [Densities; 4] = [
        [100.0, 40.0, 0.0, 0.0, 0.0],
        [0.0, 60.0, 60.0, 0.0, 0.0],
        [0.0, 0.0, 40.0, 60.0, 0.0],
        [0.0, 0.0, 0.0, 40.0, 100.0],
    ];
    const FIVE: [Densities; 5] = [
        [100.0, 0.0, 0.0, 0.0, 0.0],
        [0.0, 100.0, 0.0, 0.0, 0.0],
        [0.0, 0.0, 100.0, 0.0, 0.0],
        [0.0, 0.0, 0.0, 100.0, 0.0],
        [0.0, 0.0, 0.0, 0.0, 100.0],
    ];
    // The second color in the middle.
    const GLOW: [Densities; 2] = [[100.0, 60.0, 15.0, 60.0, 100.0], [0.0, 40.0, 85.0, 40.0, 0.0]];
    // A little of the second color at one side.
    const TINT: [Densities; 2] = [[100.0, 100.0, 85.0, 65.0, 45.0], [0.0, 0.0, 15.0, 35.0, 55.0]];
    let b = |name: &str, colors: &[u32], densities: &[Densities]| Blend {
        name: name.into(),
        layers: colors
            .iter()
            .zip(densities)
            .map(|(c, density)| BlendLayer {
                color: Rgb((c >> 16) as u8, (c >> 8) as u8, *c as u8),
                density: *density,
            })
            .collect(),
    };
    vec![
        b("Dawn", &[0xF7C59F, 0xE85D6A], &TWO),
        b("Ember", &[0x4A1515, 0xF2542D], &TWO),
        b("Deep Sea", &[0x0B3C5D, 0x3FB8AF], &TWO),
        b("Meadow", &[0x2F6B2F, 0xC7D36F], &TWO),
        b("Lavender Field", &[0x5B3E96, 0xC9B6E4], &TWO),
        b("Denim", &[0x1F3A5F, 0x8FB3D9], &TWO),
        b("Coffee with Milk", &[0x4B2E1E, 0xC8A27C], &TWO),
        b("Steel", &[0x3C4650, 0xC3CCD4], &TWO),
        b("Rose Petal", &[0xB0224F, 0xF6B6C8], &TWO),
        b("Honey", &[0xA65A00, 0xFFD166], &TWO),
        b("Mint Ice", &[0x1E8C7A, 0xD2F5EA], &TWO),
        b("Night Sky", &[0x10123A, 0x4C5BD4], &TWO),
        b("Evening Sun", &[0x5A1E6E, 0xE8505B, 0xF9B233], &THREE),
        b("Autumn Leaf", &[0x6B7A1E, 0xD9822B, 0xA32020], &THREE),
        b("Peacock", &[0x123A7A, 0x0F8B8D, 0x7BC950], &THREE),
        b("Flame", &[0xC1121F, 0xF77F00, 0xFCD34D], &THREE),
        b("Berries", &[0x3D0C45, 0x9B2A77, 0xEE8FB8], &THREE),
        b("Glacier", &[0x1B4F72, 0x5DADE2, 0xEAF6FB], &THREE),
        b("Forest", &[0x1B3A1B, 0x3E7C3A, 0xA7C957], &THREE),
        b("Old Copper", &[0x8C4A2F, 0xC98352, 0x5BA199], &THREE),
        b("Peach", &[0xFFE0C2, 0xFFB088, 0xE8694A], &THREE),
        b("Soft Rainbow", &[0xE4572E, 0xF3A712, 0x76B041, 0x17BEBB], &FOUR),
        b("Tropical Water", &[0xF4E9CD, 0x9AD9C8, 0x2FA4B5, 0x14507A], &FOUR),
        b("Twilight", &[0xF2A65A, 0xC8553D, 0x588B8B, 0x1C2E4A], &FOUR),
        b(
            "Color Wheel",
            &[0xD62828, 0xF7A11B, 0x57A639, 0x1D7DB5, 0x6A3D9A],
            &FIVE,
        ),
        b("Pearl", &[0xA99BBD, 0xFBF4FF], &GLOW),
        b("Rose Heart", &[0x8E1B3A, 0xF4A3B5], &GLOW),
        b("Sunlit Leaf", &[0x2D6A2D, 0xD8E86B], &GLOW),
        b("Moonlight", &[0x1D2951, 0xDDE6F5], &GLOW),
        b("Blush", &[0xFBE3DC, 0xE07A7A], &TINT),
        b("Frost", &[0x5B9BD5, 0xF4FAFF], &TINT),
        b("Golden Edge", &[0x7A1F2B, 0xE2B33C], &TINT),
    ]
}

/// The threads of a blend that is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BlendThreads {
    /// The colors of the blend: a color that the design does not have is a
    /// new thread.
    #[default]
    OfTheBlend,
    /// For each color the nearest thread of the design.
    OfTheDesign,
}

impl ObjectKind {
    /// The object has rows that the layers of a blend can share: a satin
    /// column, and a fill whose type has a density profile.
    pub fn takes_blend(&self) -> bool {
        match self {
            ObjectKind::Satin { params, .. } => params.pattern.has_shared_rows(),
            ObjectKind::Fill { params, .. } => params.has_density_profile(),
            _ => false,
        }
    }

    /// The densities of the object as a layer of a blend.
    pub fn blend_densities(&self) -> Densities {
        match self {
            ObjectKind::Satin { params, .. } => {
                (params.share.as_deref()).map_or_else(|| densities_of(params.accordion.as_ref()), RowShare::densities)
            }
            ObjectKind::Fill { params, .. } => {
                (params.share.as_deref()).map_or_else(|| densities_of(params.active_accordion()), RowShare::densities)
            }
            _ => [100.0; 5],
        }
    }

    /// Gives the object the rows `share` (`None`: all rows). Its accordion
    /// spacing goes: the share has the density.
    pub fn set_share(&mut self, share: Option<RowShare>) {
        let share = share.map(Box::new);
        match self {
            ObjectKind::Satin { params, .. } => {
                params.accordion = None;
                params.share = share;
            }
            ObjectKind::Fill { params, .. } => {
                params.accordion = None;
                params.share = share;
            }
            _ => {}
        }
    }

    fn fill_underlay(&mut self) -> Option<&mut Underlay> {
        match self {
            ObjectKind::Satin { params, .. } => Some(&mut params.underlay),
            ObjectKind::Fill { params, .. } => Some(&mut params.underlay),
            _ => None,
        }
    }
}

impl ColumnPattern {
    /// The stitches of the column go across it one after the other, so the
    /// layers of a blend can share them.
    pub fn has_shared_rows(&self) -> bool {
        matches!(
            self,
            ColumnPattern::Satin
                | ColumnPattern::Zigzag
                | ColumnPattern::Raised { .. }
                | ColumnPattern::Tatami { .. }
                | ColumnPattern::ProgramSplit { .. }
        )
    }
}

impl FillParams {
    /// The fill type has rows or rings one after the other, so its density
    /// can change from the first to the last. (With even density, the rows of
    /// a curved fill have no order.)
    pub fn has_density_profile(&self) -> bool {
        self.is_row_type() || self.has_curve_profile()
    }

    /// The types that had a density profile before P31.
    fn is_row_type(&self) -> bool {
        if let FillPattern::Columns { column } = self.pattern {
            return column.has_shared_rows();
        }
        matches!(
            self.pattern,
            FillPattern::Tatami
                | FillPattern::ProgramSplit { .. }
                | FillPattern::FlexiSplit { .. }
                | FillPattern::UserSplit { .. }
        )
    }

    /// The types that have a density profile since P31.
    pub fn has_curve_profile(&self) -> bool {
        let even = self.even_density && self.pattern.has_even_density();
        matches!(
            self.pattern,
            FillPattern::Offset
                | FillPattern::Spiral
                | FillPattern::Circular { .. }
                | FillPattern::Contour
                | FillPattern::Florentine { .. }
                | FillPattern::Guided { .. }
                | FillPattern::Motif { .. }
        ) && !even
    }

    /// The accordion spacing that sews. On the types that have it since P31
    /// it needs `curve_profile`: a file of before can have a profile there
    /// that did nothing.
    pub fn active_accordion(&self) -> Option<&Accordion> {
        self.accordion
            .as_ref()
            .filter(|_| !self.has_curve_profile() || self.curve_profile)
    }

    /// The share of the rows that sews on a curved type.
    pub fn active_share(&self) -> Option<&RowShare> {
        self.share.as_deref().filter(|_| self.has_density_profile())
    }
}

impl Design {
    /// The layers of the blend with the group `group`, in sew order.
    pub fn blend_layers(&self, group: u32) -> Vec<ObjectId> {
        let layers = self.objects().iter().filter(|o| o.group == Some(group));
        layers.filter(|o| o.kind.takes_blend()).map(|o| o.id).collect()
    }

    /// The groups that are blends: they have a record, or their objects share
    /// their rows (a copy of a blend).
    pub fn blend_groups(&self) -> std::collections::HashSet<u32> {
        let shared = |k: &ObjectKind| match k {
            ObjectKind::Satin { params, .. } => params.share.is_some(),
            ObjectKind::Fill { params, .. } => params.share.is_some(),
            _ => false,
        };
        let mut out: std::collections::HashSet<u32> = self.blends.iter().map(|b| b.group).collect();
        let mut one = std::collections::HashSet::new();
        for g in (self.objects().iter())
            .filter(|o| shared(&o.kind))
            .filter_map(|o| o.group)
        {
            if !one.insert(g) {
                out.insert(g);
            }
        }
        out
    }

    /// The group is a blend ([`Design::blend_groups`]).
    pub fn is_blend(&self, group: u32) -> bool {
        self.blend_groups().contains(&group)
    }

    /// Gives the layers `ids` (in sew order) their densities.
    pub fn set_blend(&mut self, ids: &[ObjectId], densities: &[Densities]) {
        for (id, share) in ids.iter().zip(RowShare::of_layers(densities)) {
            if let Some(o) = self.object_mut(*id) {
                o.kind.set_share(Some(share));
            }
        }
    }

    /// Makes the blend `blend` of the object `id`: the object is the first
    /// layer (it keeps its underlay), and the other layers are copies above
    /// it. For an object that is the first layer of a blend, the other
    /// layers go first. `None`: the object is locked or has no rows to share.
    pub fn apply_blend(&mut self, id: ObjectId, blend: &Blend, threads: BlendThreads) -> Option<Vec<ObjectId>> {
        let o = self.object(id)?;
        if o.locked || !o.kind.takes_blend() || !blend.is_sound() || self.other_layers(id).is_err() {
            return None;
        }
        let from_design = self.threads.clone();
        let colors: Vec<ThreadId> = (blend.layers.iter())
            .enumerate()
            .map(|(k, l)| {
                let near = |t: &&crate::Thread| crate::Lab::of(t.color).distance(crate::Lab::of(l.color));
                let same = match threads {
                    BlendThreads::OfTheBlend => self.threads.iter().find(|t| t.color == l.color),
                    BlendThreads::OfTheDesign => (from_design.iter()).min_by(|a, b| near(a).total_cmp(&near(b))),
                };
                match same {
                    Some(t) => t.id,
                    None => self.add_thread(format!("{} {}", blend.name, k + 1), l.color),
                }
            })
            .collect();
        let densities: Vec<Densities> = blend.layers.iter().map(|l| l.density).collect();
        self.make_blend(id, &colors, &densities)
    }

    /// Makes a blend of the object `id` in the threads `colors` with
    /// `densities`, from the first layer to the last.
    pub fn make_blend(&mut self, id: ObjectId, colors: &[ThreadId], densities: &[Densities]) -> Option<Vec<ObjectId>> {
        let o = self.object(id)?;
        if o.locked || !o.kind.takes_blend() || colors.len() < 2 || colors.len() != densities.len() {
            return None;
        }
        if colors.len() > MAX_LAYERS || colors.iter().any(|t| self.thread(*t).is_none()) {
            return None;
        }
        let base = o.kind.clone();
        let old = o.group;
        let others = self.other_layers(id).ok()?;
        if !others.is_empty() {
            for other in others {
                self.remove_object(other);
            }
            self.blends.retain(|b| Some(b.group) != old);
        }
        let group = self.new_group_id();
        let at = self.index_of(id)?;
        let mut ids = vec![id];
        for (k, thread) in colors.iter().enumerate().skip(1) {
            let mut kind = base.clone();
            // The first layer has the underlay.
            if let Some(u) = kind.fill_underlay() {
                *u = Underlay::None;
            }
            ids.push(self.insert_object(at + k, *thread, kind));
        }
        for x in &ids {
            if let Some(o) = self.object_mut(*x) {
                o.group = Some(group);
            }
        }
        if let Some(o) = self.object_mut(id) {
            o.thread = colors[0];
        }
        self.set_blend(&ids, densities);
        self.replace_inserted(&[id], &ids);
        self.blends.push(BlendRecord { group });
        Some(ids)
    }

    /// The other layers of the blend that `id` is in (they go when a new
    /// blend is made of it). An error: one of them is locked.
    fn other_layers(&self, id: ObjectId) -> Result<Vec<ObjectId>, ()> {
        let group = self.object(id).and_then(|o| o.group).filter(|g| self.is_blend(*g));
        let mut all = group.map_or_else(Vec::new, |g| self.blend_layers(g));
        all.retain(|x| *x != id);
        let locked = |x: &ObjectId| self.object(*x).is_none_or(|o| o.locked);
        if all.iter().any(locked) { Err(()) } else { Ok(all) }
    }

    fn densities_of(&self, layers: &[ObjectId]) -> Vec<Densities> {
        let of = |id: &ObjectId| self.object(*id).map_or([0.0; 5], |o| o.kind.blend_densities());
        layers.iter().map(of).collect()
    }

    /// Adds a layer on top of the blend `group`, in the color of the last
    /// layer: it takes a part of the rows of that layer, more and more to
    /// the end.
    pub fn add_blend_layer(&mut self, group: u32) -> Option<ObjectId> {
        let mut layers = self.blend_layers(group);
        if layers.len() >= MAX_LAYERS {
            return None;
        }
        let top = *layers.last()?;
        let mut densities = self.densities_of(&layers);
        let last = densities.last_mut()?;
        let new: Densities = std::array::from_fn(|i| last[i] * i as f64 / 4.0);
        *last = std::array::from_fn(|i| last[i] - new[i]);
        densities.push(new);
        let (thread, mut kind) = self.object(top).map(|o| (o.thread, o.kind.clone()))?;
        if let Some(u) = kind.fill_underlay() {
            *u = Underlay::None;
        }
        let id = self.insert_object(self.index_of(top)? + 1, thread, kind);
        self.object_mut(id)?.group = Some(group);
        layers.push(id);
        self.set_blend(&layers, &densities);
        self.replace_inserted(&[top], &[top, id]);
        Some(id)
    }

    /// Removes layer `i` of the blend `layers`. The layer next to it takes
    /// its rows, so no rows stay open, and its underlay.
    pub fn remove_blend_layer(&mut self, layers: &[ObjectId], i: usize) {
        if layers.len() < 2 || i >= layers.len() {
            return;
        }
        let mut densities = self.densities_of(layers);
        let mut rest = layers.to_vec();
        let gone = densities.remove(i);
        let id = rest.remove(i);
        let next = &mut densities[i.saturating_sub(1)];
        *next = std::array::from_fn(|k| (next[k] + gone[k]).min(MAX_DENSITY));
        if i == 0 {
            self.swap_underlay(id, rest[0]);
        }
        self.remove_object(id);
        self.set_blend(&rest, &densities);
    }

    /// Layers `i` and `i + 1` of the blend `layers` change their places in
    /// the sew order. The first layer keeps the underlay.
    pub fn swap_blend_layers(&mut self, layers: &[ObjectId], i: usize) {
        let (Some(&a), Some(&b)) = (layers.get(i), layers.get(i + 1)) else {
            return;
        };
        let mut densities = self.densities_of(layers);
        let mut order = layers.to_vec();
        densities.swap(i, i + 1);
        order.swap(i, i + 1);
        if i == 0 {
            self.swap_underlay(a, b);
        }
        if let (Some(ia), Some(ib)) = (self.index_of(a), self.index_of(b)) {
            // Objects of others can be between the two.
            self.move_object(a, ib);
            self.move_object(b, ia);
        }
        self.set_blend(&order, &densities);
    }

    fn swap_underlay(&mut self, a: ObjectId, b: ObjectId) {
        let mut take = |id: ObjectId, new: Underlay| {
            let slot = self.object_mut(id)?.kind.fill_underlay()?;
            Some(std::mem::replace(slot, new))
        };
        if let Some(of_a) = take(a, Underlay::None)
            && let Some(of_b) = take(b, of_a)
        {
            take(a, of_b);
        }
    }

    /// The blend `ids` (its layers in sew order) as an item for the shelf.
    pub fn blend_of(&self, ids: &[ObjectId]) -> Blend {
        let layer = |id: &ObjectId| {
            let o = self.object(*id)?;
            Some(BlendLayer {
                color: self.thread(o.thread)?.color,
                density: o.kind.blend_densities(),
            })
        };
        Blend {
            name: "Blend".into(),
            layers: ids.iter().filter_map(layer).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::{BBox, Path, Point, Transform};

    use super::*;

    #[test]
    fn the_blends_of_the_program_are_sound_and_have_no_open_rows() {
        let all = blends();
        assert!(all.len() >= 24, "{}", all.len());
        for b in &all {
            assert!(b.is_sound(), "{}", b.name);
            assert_eq!(all.iter().filter(|o| o.name == b.name).count(), 1, "{}", b.name);
            // Together 100 % at each place, so each row has one color.
            for i in 0..5 {
                let sum: f64 = b.layers.iter().map(|l| l.density[i]).sum();
                assert!((sum - 100.0).abs() < 1e-9, "{} at {i}: {sum}", b.name);
            }
            assert!(b.rows(200).iter().all(Option::is_some), "{}", b.name);
            // A layer that goes away in the middle and comes back would have
            // a long way across the shape.
            for l in &b.layers {
                let on: Vec<usize> = (0..5).filter(|i| l.density[*i] > 0.0).collect();
                assert_eq!(on.len(), on[on.len() - 1] - on[0] + 1, "{}", b.name);
            }
        }
    }

    #[test]
    fn each_row_is_in_one_layer_and_the_parts_have_their_size() {
        let layers = [[80.0, 20.0, 50.0, 0.0, 30.0], [20.0, 80.0, 50.0, 100.0, 70.0]];
        let shares = RowShare::of_layers(&layers);
        for k in 0..4000_i64 {
            let t = k as f64 / 3999.0;
            let n = shares.iter().filter(|s| s.sews(k, 3999, t)).count();
            assert_eq!(n, 1, "row {k}");
            // From the other end, the same rows.
            for s in &shares {
                assert_eq!(
                    s.sews(k, 3999, t),
                    s.from_the_end().sews(3999 - k, 3999, 1.0 - t),
                    "row {k}"
                );
            }
        }
        let half = RowShare::of_layers(&[[50.0; 5]]);
        let n = (0..1000).filter(|k| half[0].sews(*k, 999, 0.5)).count();
        assert!((498..=502).contains(&n), "{n}");
        // More than 100 % together: rows with two colors, no open row.
        let more = RowShare::of_layers(&[[80.0; 5], [70.0; 5]]);
        assert!((0..500).all(|k| more.iter().any(|s| s.sews(k, 499, 0.3))));
        // Wrong numbers of a file do no harm.
        let bad = RowShare {
            from: [f64::NAN, f64::INFINITY, -1e300, 5.0, 1e300],
            to: [1.0; 5],
            flip: false,
        };
        for k in 0..100 {
            bad.sews(k, 99, k as f64 / 99.0);
            bad.densities();
        }
    }

    fn design() -> (Design, ObjectId) {
        let mut d = Design::new("Blend");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        d.add_thread("Blue", Rgb(0, 0, 200));
        let kind = ObjectKind::Fill {
            outer: Path::rect(BBox::new(Point::ZERO, Point::new(40.0, 30.0))),
            holes: Vec::new(),
            params: FillParams::default(),
        };
        let id = d.add_object(t, kind);
        (d, id)
    }

    #[test]
    fn a_blend_is_made_and_changed_to_another_one() {
        let (mut d, id) = design();
        let all = blends();
        let find = |n: &str| all.iter().find(|b| b.name == n).unwrap();
        let ids = d.apply_blend(id, find("Peacock"), BlendThreads::OfTheBlend).unwrap();
        assert_eq!((ids.len(), d.objects().len(), d.threads.len()), (3, 3, 5));
        assert_eq!(d.blend_of(&ids).layers, find("Peacock").layers);
        let underlay = |d: &Design, id: ObjectId| match &d.object(id).unwrap().kind {
            ObjectKind::Fill { params, .. } => params.underlay.clone(),
            _ => panic!(),
        };
        assert!(underlay(&d, ids[0]) != Underlay::None && underlay(&d, ids[1]) == Underlay::None);
        // Another blend goes in the place of the first one.
        let ids = d.apply_blend(ids[0], find("Dawn"), BlendThreads::OfTheDesign).unwrap();
        assert_eq!((ids.len(), d.objects().len(), d.threads.len()), (2, 2, 5));
        assert_eq!(d.blends.len(), 1);
        // A mirror turns the blend with the shape.
        let before = d.object(ids[0]).unwrap().kind.blend_densities();
        d.transform_objects(&ids, &Transform::scale(1.0, -1.0));
        let after = d.object(ids[0]).unwrap().kind.blend_densities();
        assert_eq!(before, [100.0, 75.0, 50.0, 25.0, 0.0]);
        assert!(after == before || after == [0.0, 25.0, 50.0, 75.0, 100.0]);
        // A locked layer stays, so the blend does too.
        d.object_mut(ids[1]).unwrap().locked = true;
        assert_eq!(d.apply_blend(ids[0], find("Peacock"), BlendThreads::OfTheBlend), None);
        assert_eq!((d.objects().len(), d.threads.len()), (2, 5));
        d.object_mut(ids[1]).unwrap().locked = false;
        // A type with no rows has no blend.
        if let ObjectKind::Fill { params, .. } = &mut d.object_mut(ids[0]).unwrap().kind {
            params.pattern = FillPattern::Maze;
        }
        assert_eq!(d.apply_blend(ids[0], find("Dawn"), BlendThreads::OfTheBlend), None);
    }

    #[test]
    fn a_blend_from_a_file_has_limits() {
        let good = &blends()[0];
        let change = |f: &dyn Fn(&mut Blend)| {
            let mut b = good.clone();
            f(&mut b);
            b.is_sound()
        };
        assert!(good.is_sound());
        assert!(!change(&|b| b.name.clear()));
        assert!(!change(&|b| b.name = "x".repeat(10_000)));
        assert!(!change(&|b| b.layers.truncate(1)));
        assert!(!change(&|b| b.layers = vec![b.layers[0].clone(); 500]));
        assert!(!change(&|b| b.layers[0].density[2] = f64::NAN));
        assert!(!change(&|b| b.layers[0].density = [0.0; 5]));
        assert!(!change(&|b| b.layers[0].density[2] = 1e300));
    }
}
