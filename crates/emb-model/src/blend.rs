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

use crate::object::{Accordion, ColumnPattern, FillParams, FillPattern, ObjectKind, SatinParams};
use crate::{Design, ObjectId, Rgb, ThreadId, Underlay};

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
    /// The rows and the densities are counted from the other end (a shape
    /// that is mirrored, a column that sews from its end).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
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
            let i = if self.flip { 4 - i } else { i };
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

    /// The same rows, counted from the other end: the share of an object
    /// that is turned round.
    pub fn from_the_end(&self) -> RowShare {
        RowShare {
            flip: !self.flip,
            ..*self
        }
    }

    /// The share of a part of the object whose start, quarters and end are
    /// at the places `p` (0 to 1) of the object.
    pub fn at_places(&self, p: [f64; 5]) -> RowShare {
        // (The densities of a share that is turned round are from its end.)
        let cut = |v: &Densities| std::array::from_fn(|i| at(v, if self.flip { 1.0 - p[4 - i] } else { p[i] }));
        RowShare {
            from: cut(&self.from),
            to: cut(&self.to),
            flip: self.flip,
        }
    }

    /// The share of the part `span` (0 to 1) of the object.
    pub fn part(&self, span: (f64, f64)) -> RowShare {
        // (The densities of a share that is turned round are from its end.)
        let (a, b) = if self.flip { (1.0 - span.1, 1.0 - span.0) } else { span };
        let cut = |v: &Densities| std::array::from_fn(|i| at(v, a + (b - a) * i as f64 / 4.0));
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

/// Two layers whose boxes differ by less than this lie on each other.
const SAME_PLACE_MM: f64 = 1.0;

/// The numbers of the blends of pieces start here ([`blends_of_parts`]).
const OF_PIECES: u32 = 1 << 31;

/// The numbers of the blends of the parts `kinds` that take the place of a
/// layer of the blend `blend`. One part is the same layer. The pieces of a
/// layer that is cut have numbers from the number and from their shape: the
/// layers of a blend have one shape, so where all are cut in the same way,
/// the pieces of each place are a blend again. A piece of a layer that is cut
/// alone is a layer of no blend.
pub(crate) fn blends_of_parts(blend: Option<u32>, kinds: &[&ObjectKind]) -> Vec<Option<u32>> {
    let Some(blend) = blend.filter(|_| kinds.len() > 1) else {
        return vec![blend; kinds.len()];
    };
    let of = |k: &&ObjectKind| {
        let paths: Vec<&emb_geom::Path> = match k {
            ObjectKind::Fill { outer, holes, .. } => std::iter::once(outer).chain(holes).collect(),
            ObjectKind::Satin { geometry, .. } => vec![&geometry.rail_a, &geometry.rail_b],
            _ => return None,
        };
        let mut hash = 0xcbf2_9ce4_8422_2325_u64 ^ u64::from(blend);
        for p in paths.into_iter().flat_map(|p| p.points()) {
            for v in [p.x, p.y] {
                hash = (hash ^ ((v * 100.0).round() as i64 as u64)).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
        Some((hash ^ (hash >> 32)) as u32 | OF_PIECES)
    };
    kinds.iter().map(of).collect()
}

/// Gives the part `part` of the fill `whole` (cut for a hooping) its part of
/// the densities, so a blend goes on over the cut.
pub(crate) fn share_of_part(whole: &ObjectKind, part: &mut ObjectKind) {
    // The rows of the curved types have no straight way across: their part
    // sews the rows of the whole.
    if let (ObjectKind::Fill { outer, holes, params }, ObjectKind::Fill { params: own, .. }) = (whole, &mut *part)
        && params.has_curve_profile()
        && (params.active_share().is_some() || params.active_accordion().is_some())
    {
        let all = || std::sync::Arc::new((outer.clone(), holes.clone()));
        own.whole = Some(params.whole.clone().unwrap_or_else(all));
        return;
    }
    if let (
        ObjectKind::Satin { geometry: all, .. },
        ObjectKind::Satin {
            geometry: g,
            params: SatinParams { share: Some(s), .. },
        },
    ) = (whole, &mut *part)
    {
        let on = [(&all.rail_a, &g.rail_a), (&all.rail_b, &g.rail_b)];
        let on = on.map(|(w, p)| places_along(w, p));
        if let [Some(a), Some(b)] = on {
            **s = s.at_places(std::array::from_fn(|i| (a[i] + b[i]) / 2.0));
        }
        return;
    }
    let across = |k: &ObjectKind| {
        let ObjectKind::Fill { outer, params, .. } = k else {
            return None;
        };
        params.share.as_ref().filter(|_| params.is_row_type())?;
        let (s, c) = emb_geom::math::sin_cos_deg(params.angle_deg);
        let line = params.direction.as_ref().filter(|d| d.points.len() >= 2);
        let place = |p: emb_geom::Point| line.map_or(p.y * c - p.x * s, |d| d.place(p));
        let v = outer.flatten(0.05).into_iter().flat_map(|l| l.points).map(place);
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

/// Where five places of `part`, from its start to its end, are along `whole`
/// (0 to 1).
fn places_along(whole: &emb_geom::Path, part: &emb_geom::Path) -> Option<[f64; 5]> {
    let line = |p: &emb_geom::Path| -> Vec<emb_geom::Point> {
        let mut pts = Vec::new();
        for l in p.flatten(0.05) {
            let start = l.points.first().copied().filter(|_| l.closed);
            pts.extend(l.points);
            pts.extend(start);
        }
        pts
    };
    let (w, p) = (line(whole), line(part));
    let length = |l: &[emb_geom::Point]| l.windows(2).map(|s| s[0].distance(s[1])).sum::<f64>();
    let (all, own) = (length(&w), length(&p));
    if all <= 0.0 || own <= 0.0 {
        return None;
    }
    let place = |q: emb_geom::Point| {
        let (mut best, mut at, mut done) = (f64::INFINITY, 0.0, 0.0);
        for s in w.windows(2) {
            let len = s[0].distance(s[1]);
            let v = s[1] - s[0];
            let t = if len > 0.0 {
                ((q - s[0]).dot(v) / (len * len)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let far = q.distance(s[0] + v * t);
            if far < best {
                (best, at) = (far, (done + len * t) / all);
            }
            done += len;
        }
        at
    };
    let point = |t: f64| {
        let mut left = own * t;
        for s in p.windows(2) {
            let len = s[0].distance(s[1]);
            if left <= len && len > 0.0 {
                return s[0] + (s[1] - s[0]) * (left / len);
            }
            left -= len;
        }
        p[p.len() - 1]
    };
    Some(std::array::from_fn(|i| place(point(i as f64 / 4.0))))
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
                if params.share.is_none() {
                    params.whole = None;
                }
            }
            _ => {}
        }
    }

    fn share(&self) -> Option<&RowShare> {
        match self {
            ObjectKind::Satin { params, .. } => params.share.as_deref(),
            ObjectKind::Fill { params, .. } => params.share.as_deref(),
            _ => None,
        }
    }

    /// Gives the object, which is made of `old` (Convert to Satin, a column
    /// that is cut), the rows of `old` if it can share them.
    pub fn take_share(&mut self, old: &ObjectKind) {
        if let Some(share) = old.share().filter(|_| self.takes_blend()) {
            self.set_share(Some(*share));
            // The upper layers have no underlay.
            let none = match old {
                ObjectKind::Satin { params, .. } => params.underlay == Underlay::None,
                ObjectKind::Fill { params, .. } => params.underlay == Underlay::None,
                _ => false,
            };
            if let (true, Some(u)) = (none, self.fill_underlay()) {
                *u = Underlay::None;
            }
        }
    }

    /// The stitches are of the same type, so the layers of a blend can share
    /// their rows.
    fn same_rows(&self, o: &ObjectKind) -> bool {
        match (self, o) {
            (ObjectKind::Fill { params: a, .. }, ObjectKind::Fill { params: b, .. }) => {
                a.pattern.same_type(&b.pattern) && a.has_density_profile() == b.has_density_profile()
            }
            (ObjectKind::Satin { params: a, .. }, ObjectKind::Satin { params: b, .. }) => {
                a.pattern.same_type(&b.pattern)
            }
            _ => std::mem::discriminant(self) == std::mem::discriminant(o),
        }
    }

    /// The layer `self` of a blend with the stitches of the layer `lead`. It
    /// keeps its shape, its rows, its stamps and its underlay.
    fn with_type_of(&self, lead: &ObjectKind) -> ObjectKind {
        let mut new = lead.clone();
        match (&mut new, self) {
            (ObjectKind::Fill { outer, holes, .. }, ObjectKind::Fill { outer: o, holes: h, .. }) => {
                (*outer, *holes) = (o.clone(), h.clone());
            }
            (ObjectKind::Satin { geometry, .. }, ObjectKind::Satin { geometry: g, .. }) => *geometry = g.clone(),
            _ => {}
        }
        new.set_share(self.share().copied());
        // (An open type takes the underlay away, and not all types can have
        // stamps.)
        let own = match (self, lead) {
            (ObjectKind::Fill { params: a, .. }, ObjectKind::Fill { params: b, .. }) => {
                let own = a.with_pattern(b.pattern.clone());
                if let ObjectKind::Fill { params, .. } = &mut new {
                    params.stamps = own.stamps;
                    params.whole = own.whole;
                }
                Some(own.underlay)
            }
            (ObjectKind::Satin { params: a, .. }, ObjectKind::Satin { params: b, .. }) => {
                if let ObjectKind::Satin { params, .. } = &mut new {
                    params.stamps = a.stamps.clone();
                    params.stamps.retain(|_| b.pattern.takes_stamps());
                }
                Some(if b.pattern.is_open() {
                    Underlay::None
                } else {
                    a.underlay.clone()
                })
            }
            _ => self.clone().fill_underlay().map(|u| u.clone()),
        };
        if let (Some(u), Some(own)) = (new.fill_underlay(), own)
            && (own == Underlay::None || *u == Underlay::None)
        {
            *u = own;
        }
        new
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

    /// A profile of this type sews only with `curve_profile`, or it sews in
    /// another way with it.
    pub fn needs_curve_profile(&self) -> bool {
        let columns = match &self.pattern {
            FillPattern::Columns { column } => column.has_shared_rows(),
            FillPattern::FlexiSplit { .. } => true,
            _ => false,
        };
        columns || self.has_curve_profile()
    }

    /// Gives the fill the density profile `a` (`None`: no profile).
    pub fn set_accordion(&mut self, a: Option<Accordion>) {
        self.accordion = a;
        if self.share.is_none() {
            self.whole = None;
        }
        self.curve_profile = self.accordion.is_some() && self.needs_curve_profile();
    }

    /// The share of the rows that sews on a curved type.
    pub fn active_share(&self) -> Option<&RowShare> {
        self.share.as_deref().filter(|_| self.has_density_profile())
    }
}

/// What a change did to blends, for the message to the user.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BlendNews {
    /// So many blends became one object, because the new stitch type or the
    /// command cannot share rows.
    pub joined: usize,
    /// So many color changes at a stitch went with a layer.
    pub lost_colors: usize,
    /// The layers that went, each with the object that has its rows now.
    pub places: Vec<(ObjectId, ObjectId)>,
}

impl BlendNews {
    pub(crate) fn add(&mut self, o: BlendNews) {
        self.joined += o.joined;
        self.lost_colors += o.lost_colors;
        self.places.extend(o.places);
    }

    /// The objects `ids` as they are after the change: the object of the
    /// blend in the place of a layer that went.
    pub fn now(&self, ids: &[ObjectId]) -> Vec<ObjectId> {
        let mut now: Vec<ObjectId> = Vec::new();
        for id in ids {
            let mut id = *id;
            for (gone, kept) in &self.places {
                if *gone == id {
                    id = *kept;
                }
            }
            if !now.contains(&id) {
                now.push(id);
            }
        }
        now
    }
}

impl Design {
    /// The blends whose layers are all in `ids`, each with its layers in sew
    /// order.
    fn blends_in(&self, ids: &[ObjectId]) -> Vec<Vec<ObjectId>> {
        let blends: std::collections::BTreeSet<u32> = ids.iter().filter_map(|id| self.object(*id)?.blend).collect();
        let layers = |b: &u32| -> Vec<ObjectId> {
            let all = self.objects().iter().filter(|o| o.blend == Some(*b));
            all.map(|o| o.id).collect()
        };
        let mut all: Vec<Vec<ObjectId>> = blends.iter().map(layers).collect();
        all.retain(|l| l.len() > 1 && l.iter().all(|id| ids.contains(id)));
        all
    }

    /// Makes one object of each blend whose layers are all in `ids`: the
    /// first layer, with all rows. It gets the functions at stitches of the
    /// other layers. Returns the layers that went.
    pub fn join_blends(&mut self, ids: &[ObjectId]) -> Vec<ObjectId> {
        let mut gone = Vec::new();
        for layers in self.blends_in(ids) {
            self.join_blend(&layers);
            gone.extend_from_slice(&layers[1..]);
        }
        gone
    }

    /// The blend with the layers `layers` becomes its first layer, with all
    /// rows.
    fn join_blend(&mut self, layers: &[ObjectId]) {
        self.join_layers(layers[0], &layers[1..]);
        self.leave_blend(layers[0]);
        self.blend_news.joined += 1;
        let gone = layers[1..].iter().map(|id| (*id, layers[0]));
        self.blend_news.places.extend(gone);
    }

    /// The layers `gone` go, and the layer `kept` gets their functions.
    fn join_layers(&mut self, kept: ObjectId, gone: &[ObjectId]) {
        self.blend_news.lost_colors += self.join_functions(kept, gone);
        let last = gone.last().and_then(|id| self.object(*id)).map(|o| o.functions);
        let stop = gone.iter().any(|id| self.object(*id).is_some_and(|o| o.functions.stop));
        if let (Some(f), Some(o)) = (last, self.object_mut(kept)) {
            // What the machine does after the last layer.
            o.functions.stop |= stop;
            o.functions.trim = f.trim;
        }
        let mut all = vec![kept];
        all.extend_from_slice(gone);
        self.replace_inserted(&all, &[kept]);
        for id in gone {
            self.remove_object(*id);
        }
    }

    /// Joins the objects `ids`, if they are layers of one blend that sew one
    /// after the other (two layers of one color): the first one gets the rows
    /// of all, and the others go. `None`: they are something else.
    pub fn join_next_layers(&mut self, ids: &[ObjectId]) -> Option<ObjectId> {
        let blend = self.blend_of_object(*ids.first()?)?;
        let layers = self.blend_layers(blend);
        let at = layers.iter().position(|l| *l == ids[0])?;
        if ids.len() < 2 || layers.get(at..at + ids.len()) != Some(ids) {
            return None;
        }
        let shares: Vec<RowShare> = (ids.iter())
            .map(|id| self.object(*id)?.kind.share().copied())
            .collect::<Option<_>>()?;
        if (shares.windows(2)).any(|s| s[0].to != s[1].from || s[0].flip != s[1].flip) {
            return None;
        }
        let all = RowShare {
            to: shares[shares.len() - 1].to,
            ..shares[0]
        };
        self.join_layers(ids[0], &ids[1..]);
        if let Some(o) = self.object_mut(ids[0]) {
            o.kind.set_share(Some(all));
        }
        Some(ids[0])
    }

    /// The object `id` is a layer of no blend any more: it has all rows.
    pub(crate) fn leave_blend(&mut self, id: ObjectId) {
        if self
            .object(id)
            .is_some_and(|o| o.blend.is_some() || o.kind.share().is_some())
            && let Some(o) = self.object_mut(id)
        {
            o.blend = None;
            o.kind.set_share(None);
        }
    }

    /// `ids` with one object for each blend whose layers are all in it. With
    /// `join`, the blends become this object; else (a command that keeps the
    /// objects) they stay.
    pub(crate) fn without_upper_layers(&mut self, ids: &[ObjectId], join: bool) -> Vec<ObjectId> {
        let gone = if join {
            self.join_blends(ids)
        } else {
            let all = self.blends_in(ids);
            all.into_iter().flat_map(|l| l.into_iter().skip(1)).collect()
        };
        ids.iter().copied().filter(|id| !gone.contains(id)).collect()
    }

    /// After a change of the design `before`: all layers of a blend have one
    /// type of stitches. A layer that got another type gives it to the other
    /// layers. If the type cannot share rows, the blend is one object: the
    /// first layer, with all rows. So no full layers sew on top of each other.
    /// A blend that was in this state before the change and that the change
    /// did not touch stays as it is. `false`: a locked layer would change.
    pub(crate) fn settle_blend_types(&mut self, before: &Design) -> bool {
        let mut blends: std::collections::BTreeMap<u32, Vec<std::sync::Arc<crate::DesignObject>>> = Default::default();
        for o in self.objects() {
            if let Some(b) = o.blend {
                blends.entry(b).or_default().push(o.clone());
            }
        }
        blends
            .values()
            .filter(|l| l.len() > 1)
            .all(|l| self.settle_blend_type(l, before))
    }

    /// Settles the blend with the layers `now`.
    fn settle_blend_type(&mut self, now: &[std::sync::Arc<crate::DesignObject>], before: &Design) -> bool {
        let Some(first) = now.first() else { return true };
        if now
            .iter()
            .all(|o| o.kind.takes_blend() && o.kind.same_rows(&first.kind))
        {
            return true;
        }
        let old: Vec<Option<&crate::DesignObject>> = now.iter().map(|o| before.object(o.id)).collect();
        let other = |i: &usize| old[*i].is_some_and(|b| !b.kind.same_rows(&now[*i].kind));
        let new = |i: &usize| old[*i].is_none();
        let touched = |i: &usize| old[*i].is_none_or(|b| b.kind != now[*i].kind);
        let all = 0..now.len();
        let lead = (all.clone().find(other))
            .or_else(|| all.clone().find(new))
            .or_else(|| all.clone().find(|i| !now[*i].kind.takes_blend()));
        let Some(lead) = lead.filter(|_| all.clone().any(|i| touched(&i))) else {
            return true;
        };
        // A layer that the user moved or reshaped is a shape of its own: it
        // does not change with the others, and it does not go.
        // (A line in the place of a column has another box, so the boxes of
        // before count too.)
        let boxes = |i: usize| {
            let now = now[i].control_bbox();
            [now, old[i].map_or(now, |b| b.control_bbox())]
        };
        let near = |i: &usize| {
            let close = |a: &Option<emb_geom::BBox>, b: &Option<emb_geom::BBox>| match (a, b) {
                (Some(a), Some(b)) => a.min.distance(b.min) < SAME_PLACE_MM && a.max.distance(b.max) < SAME_PLACE_MM,
                _ => false,
            };
            *i == lead || boxes(*i).iter().zip(&boxes(lead)).any(|(a, b)| close(a, b))
        };
        let same: Vec<usize> = all.filter(near).collect();
        let kind = &now[lead].kind;
        let join = !kind.takes_blend();
        if same.len() < 2 {
            if join {
                self.leave_blend(now[lead].id);
            }
            return true;
        }
        let differs = |i: &usize| !now[*i].kind.same_rows(kind);
        if same
            .iter()
            .any(|i| now[*i].locked && !other(i) && !new(i) && (join || differs(i)))
        {
            return false;
        }
        // (Of a blend that becomes one object, only the first layer stays.)
        let stay = if join { &same[..1] } else { &same[..] };
        for i in stay.iter().filter(|i| differs(i)) {
            if let Some(o) = self.object_mut(now[*i].id) {
                o.kind = now[*i].kind.with_type_of(kind);
            }
        }
        // A script can give a layer a new kind with no rows: it keeps the
        // rows that it had, and an upper layer has no underlay.
        for i in same.iter().filter(|i| !join && other(i)) {
            if now[*i].kind.share().is_none()
                && let Some(share) = old[*i].and_then(|b| b.kind.share()).copied()
                && let Some(o) = self.object_mut(now[*i].id)
            {
                o.kind.set_share(Some(share));
                if let Some(u) = o.kind.fill_underlay().filter(|_| *i != 0) {
                    *u = Underlay::None;
                }
            }
        }
        if join {
            let ids: Vec<ObjectId> = same.iter().map(|i| now[*i].id).collect();
            self.join_blend(&ids);
        }
        true
    }

    /// The pieces `new` of layers that were cut: where all the objects of a
    /// group are layers of blends, each blend gets a group of its own.
    pub fn group_blends(&mut self, new: &[ObjectId]) {
        let groups: std::collections::BTreeSet<u32> = new.iter().filter_map(|id| self.object(*id)?.group).collect();
        for g in groups {
            let all: Vec<(ObjectId, Option<u32>)> = (self.objects().iter())
                .filter(|o| o.group == Some(g))
                .map(|o| (o.id, self.blend_of_object(o.id)))
                .collect();
            let blends: std::collections::BTreeSet<Option<u32>> = all.iter().map(|a| a.1).collect();
            if blends.len() < 2 || blends.contains(&None) || all.iter().any(|a| !new.contains(&a.0)) {
                continue;
            }
            for b in blends.into_iter().skip(1) {
                let own = self.new_group_id();
                for (id, _) in all.iter().filter(|a| a.1 == b) {
                    if let Some(o) = self.object_mut(*id) {
                        o.group = Some(own);
                    }
                }
            }
        }
    }

    /// The layers of the blend `blend`, in sew order.
    pub fn blend_layers(&self, blend: u32) -> Vec<ObjectId> {
        let layers = self.objects().iter().filter(|o| o.blend == Some(blend));
        layers.map(|o| o.id).collect()
    }

    /// The blends of the design: the numbers that two or more layers have.
    pub fn blend_ids(&self) -> std::collections::BTreeSet<u32> {
        let mut one = std::collections::BTreeSet::new();
        (self.objects().iter())
            .filter_map(|o| o.blend)
            .filter(|b| !one.insert(*b))
            .collect()
    }

    /// The object `id` is a layer of this blend.
    pub fn blend_of_object(&self, id: ObjectId) -> Option<u32> {
        let blend = self.object(id)?.blend?;
        (self.blend_layers(blend).len() > 1).then_some(blend)
    }

    /// A number that no blend has, also no blend of an object that a link
    /// keeps.
    pub fn new_blend_id(&self) -> u32 {
        let kept = crate::project::kept_originals(self).filter_map(|o| o.blend);
        let all = self.objects().iter().filter_map(|o| o.blend).chain(kept);
        all.filter(|b| *b < OF_PIECES).max().map_or(1, |b| b + 1)
    }

    /// Gives the blends of the objects `ids` (copies) new numbers.
    pub(crate) fn renumber_blends(&mut self, ids: &std::collections::HashSet<ObjectId>) {
        let mut next = self.new_blend_id();
        let mut new = std::collections::BTreeMap::new();
        let layers: Vec<(ObjectId, u32)> = (self.objects().iter())
            .filter(|o| ids.contains(&o.id))
            .filter_map(|o| Some((o.id, o.blend?)))
            .collect();
        for (id, old) in layers {
            let blend = *new.entry(old).or_insert_with(|| {
                next += 1;
                next - 1
            });
            if let Some(o) = self.object_mut(id) {
                o.blend = Some(blend);
            }
        }
    }

    /// Gives the layers of the blends of a file of before ADR 0329 their
    /// number. Such a blend has only a group (with a record in version 0.9.0),
    /// and other objects can be in it too. So the layers are the objects of
    /// the group with a density profile or a share, all of one shape, or the
    /// two that are alone in the group.
    pub(crate) fn settle_blends(&mut self) {
        let profile = |k: &ObjectKind| match k {
            ObjectKind::Satin { params, .. } => params.share.is_some() || params.accordion.is_some(),
            ObjectKind::Fill { params, .. } => params.share.is_some() || params.accordion.is_some(),
            _ => false,
        };
        let shared = |k: &ObjectKind| match k {
            ObjectKind::Satin { params, .. } => params.share.is_some(),
            ObjectKind::Fill { params, .. } => params.share.is_some(),
            _ => false,
        };
        let shape = |k: &ObjectKind| match k {
            ObjectKind::Satin { geometry, .. } => ObjectKind::Satin {
                geometry: geometry.clone(),
                params: Default::default(),
            },
            ObjectKind::Fill { outer, holes, .. } => ObjectKind::Fill {
                outer: outer.clone(),
                holes: holes.clone(),
                params: Default::default(),
            },
            k => k.clone(),
        };
        let mut groups: std::collections::BTreeSet<u32> = self.blends.iter().map(|b| b.group).collect();
        groups.extend(
            (self.objects().iter())
                .filter(|o| shared(&o.kind))
                .filter_map(|o| o.group),
        );
        for g in groups {
            let all: Vec<_> = self.objects().iter().filter(|o| o.group == Some(g)).collect();
            let layers: Vec<_> = (all.iter())
                .filter(|o| o.blend.is_none() && o.kind.takes_blend() && profile(&o.kind))
                .collect();
            let Some(first) = layers.first().map(|o| shape(&o.kind)) else {
                continue;
            };
            let two = all.len() == 2;
            let ids: Vec<ObjectId> = (layers.iter())
                .filter(|o| two || shape(&o.kind) == first)
                .map(|o| o.id)
                .collect();
            if ids.len() < 2 {
                continue;
            }
            let blend = self.new_blend_id();
            for id in ids {
                if let Some(o) = self.object_mut(id) {
                    o.blend = Some(blend);
                }
            }
        }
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
        // The layers that are there stay, with their functions; the ones
        // that are too many go into the last one.
        let mut ids = self.other_layers(id).ok()?;
        ids.push(id);
        ids.sort_by_key(|x| self.index_of(*x));
        // (In a file, a layer can have a type that cannot share rows.)
        let first = (ids.iter())
            .filter_map(|x| self.object(*x))
            .find(|o| o.kind.takes_blend())?;
        let (mut base, old) = (first.kind.clone(), first.group);
        if let ObjectKind::Fill { params, .. } = &mut base {
            // The new blend goes over this shape.
            params.whole = None;
        }
        let gone = ids.split_off(ids.len().min(colors.len()));
        if !gone.is_empty() {
            self.join_layers(ids[ids.len() - 1], &gone);
        }
        // The shape stays in its group: the other objects of it are no
        // layers.
        let group = old.unwrap_or_else(|| self.new_group_id());
        let blend = self.new_blend_id();
        let mut upper = base.clone();
        // The first layer has the underlay.
        if let Some(u) = upper.fill_underlay() {
            *u = Underlay::None;
        }
        let last = ids[ids.len() - 1];
        let there = ids.len();
        for thread in &colors[there..] {
            let at = self.index_of(ids[ids.len() - 1])? + 1;
            ids.push(self.insert_object(at, *thread, upper.clone()));
        }
        for (k, x) in ids.iter().enumerate() {
            if let Some(o) = self.object_mut(*x) {
                o.group = Some(group);
                o.blend = Some(blend);
                o.thread = colors[k];
                o.kind = if k == 0 { base.clone() } else { upper.clone() };
            }
        }
        self.set_blend(&ids, densities);
        self.replace_inserted(&[last], &ids[there - 1..]);
        Some(ids)
    }

    /// The other layers of the blend that `id` is in (they go when a new
    /// blend is made of it). An error: one of them is locked.
    fn other_layers(&self, id: ObjectId) -> Result<Vec<ObjectId>, ()> {
        let mut all = self.blend_of_object(id).map_or_else(Vec::new, |b| self.blend_layers(b));
        all.retain(|x| *x != id);
        let locked = |x: &ObjectId| self.object(*x).is_none_or(|o| o.locked);
        if all.iter().any(locked) { Err(()) } else { Ok(all) }
    }

    fn densities_of(&self, layers: &[ObjectId]) -> Vec<Densities> {
        let of = |id: &ObjectId| self.object(*id).map_or([0.0; 5], |o| o.kind.blend_densities());
        layers.iter().map(of).collect()
    }

    /// Adds a layer on top of the blend `blend`, in the color of the last
    /// layer: it takes a part of the rows of that layer, more and more to
    /// the end.
    pub fn add_blend_layer(&mut self, blend: u32) -> Option<ObjectId> {
        let mut layers = self.blend_layers(blend);
        if layers.len() >= MAX_LAYERS {
            return None;
        }
        let top = *layers.last()?;
        let mut densities = self.densities_of(&layers);
        let last = densities.last_mut()?;
        let new: Densities = std::array::from_fn(|i| last[i] * i as f64 / 4.0);
        *last = std::array::from_fn(|i| last[i] - new[i]);
        densities.push(new);
        let (thread, group, mut kind) = self.object(top).map(|o| (o.thread, o.group, o.kind.clone()))?;
        if let Some(u) = kind.fill_underlay() {
            *u = Underlay::None;
        }
        let id = self.insert_object(self.index_of(top)? + 1, thread, kind);
        let o = self.object_mut(id)?;
        (o.group, o.blend) = (group, Some(blend));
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
        assert_eq!(d.blend_ids().len(), 1);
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

    /// A locked layer that has the new type already does not stop a change of
    /// the others; one with another type does.
    #[test]
    fn a_locked_layer_with_the_new_type_does_not_stop_a_change() {
        let set = |d: &mut Design, id: ObjectId, to: &FillPattern| {
            if let ObjectKind::Fill { params, .. } = &mut d.object_mut(id).unwrap().kind {
                *params = std::mem::take(params).with_pattern(to.clone());
            }
        };
        for (locked, ok) in [(FillPattern::Spiral, true), (FillPattern::Contour, false)] {
            let (mut d, id) = design();
            let three = blends().into_iter().find(|b| b.layers.len() == 3).unwrap();
            let ids = d.apply_blend(id, &three, BlendThreads::OfTheBlend).unwrap();
            set(&mut d, ids[1], &locked);
            d.object_mut(ids[1]).unwrap().locked = true;
            let before = d.clone();
            set(&mut d, ids[0], &FillPattern::Spiral);
            assert_eq!(d.settle_blend_types(&before), ok);
            if ok {
                let spiral = |id: &ObjectId| {
                    matches!(&d.object(*id).unwrap().kind,
                        ObjectKind::Fill { params, .. } if params.pattern.same_type(&FillPattern::Spiral))
                };
                assert!(ids.iter().all(spiral));
            }
        }
    }

    /// A design with a blend and with a plain fill 50 mm away.
    fn with_a_neighbor() -> (Design, Vec<ObjectId>, ObjectId) {
        let (mut d, id) = design();
        let t = d.threads[0].id;
        let mut other = d.object(id).unwrap().kind.clone();
        other.transform(&Transform::translate(50.0, 0.0));
        let other = d.add_object(t, other);
        let ids = d.apply_blend(id, &blends()[0], BlendThreads::OfTheBlend).unwrap();
        (d, ids, other)
    }

    fn group(d: &mut Design, ids: &[ObjectId]) {
        let g = d.new_group_id();
        for id in ids {
            d.object_mut(*id).unwrap().group = Some(g);
        }
    }

    /// The review of P31: any object of a group with a blend was a layer, and
    /// another blend deleted it.
    #[test]
    fn a_blend_in_a_group_has_only_its_own_layers() {
        let (mut d, ids, other) = with_a_neighbor();
        let plain = d.object(other).unwrap().kind.clone();
        let second = d.apply_blend(other, &blends()[14], BlendThreads::OfTheBlend).unwrap();
        group(&mut d, &[ids.clone(), second.clone()].concat());
        let blend = d.blend_of_object(ids[1]).unwrap();
        assert_eq!(d.blend_layers(blend), ids);
        let g = d.object(other).unwrap().group;
        let new = d.apply_blend(ids[0], &blends()[14], BlendThreads::OfTheBlend).unwrap();
        assert_eq!((new.len(), d.objects().len()), (3, 6), "the other blend stays");
        assert!(d.objects().iter().all(|o| o.group == g), "the group stays");
        assert_eq!(d.blend_layers(d.blend_of_object(other).unwrap()), second);
        // A plain fill in the group is no layer.
        let (mut d, ids, other) = with_a_neighbor();
        group(&mut d, &[ids.clone(), vec![other]].concat());
        assert_eq!(d.blend_of_object(other), None);
        let layers = d.blend_layers(d.blend_of_object(ids[0]).unwrap());
        d.set_blend(&layers, &share_out(&[[50.0; 5], [90.0; 5]]));
        d.apply_blend(ids[0], &blends()[1], BlendThreads::OfTheBlend).unwrap();
        assert_eq!(d.object(other).unwrap().kind, plain);
        // Ungrouped, it is a blend still.
        for o in d.objects().iter().map(|o| o.id).collect::<Vec<_>>() {
            d.object_mut(o).unwrap().group = None;
        }
        assert_eq!(d.blend_layers(d.blend_of_object(ids[0]).unwrap()).len(), 2);
    }

    /// A copy, a pasted copy and a file have blends of their own.
    #[test]
    fn a_copy_of_a_blend_is_a_blend_of_its_own() {
        let (mut d, ids, _) = with_a_neighbor();
        let copy = d.duplicate_objects(&ids, Point::new(0.0, 60.0));
        assert_eq!(d.blend_layers(d.blend_of_object(copy[0]).unwrap()), copy);
        assert_eq!(d.blend_layers(d.blend_of_object(ids[0]).unwrap()), ids);
        // In another design, which has a blend with the same number.
        let objects: Vec<_> = (ids.iter()).map(|id| d.object(*id).unwrap().clone()).collect();
        let (mut to, own, _) = with_a_neighbor();
        let pasted = to.paste_objects(&objects, &d.threads);
        assert_eq!(to.blend_layers(to.blend_of_object(pasted[1]).unwrap()), pasted);
        assert_eq!(to.blend_layers(to.blend_of_object(own[0]).unwrap()), own);
        // One layer alone is no blend, and it does not join one.
        let one = to.paste_objects(&objects[..1], &d.threads);
        assert_eq!(to.blend_of_object(one[0]), None);
        assert_eq!(to.blend_ids().len(), 2);
        let back = crate::project::from_str(&crate::project::to_string(&to)).unwrap();
        assert!(back.same_content(&to));
        // A mirror copy.
        let turned = d.copies_of(&ids, &[Transform::scale(-1.0, 1.0)]).remove(0);
        assert_eq!(d.blend_layers(d.blend_of_object(turned[0]).unwrap()), turned);
    }

    /// All layers cut by one line are a blend on each side; a layer that is
    /// cut alone is no layer any more.
    #[test]
    fn the_pieces_of_a_blend_are_blends() {
        let halves = |k: &ObjectKind| -> Vec<ObjectKind> {
            let ObjectKind::Fill { holes, params, .. } = k else {
                panic!()
            };
            [(0.0, 15.0), (15.0, 40.0)]
                .map(|(a, b)| ObjectKind::Fill {
                    outer: Path::rect(BBox::new(Point::new(a, 0.0), Point::new(b, 30.0))),
                    holes: holes.clone(),
                    params: params.clone(),
                })
                .to_vec()
        };
        let (mut d, ids, _) = with_a_neighbor();
        let mut cut = Vec::new();
        for id in &ids {
            let parts = halves(&d.object(*id).unwrap().kind);
            cut.push(d.replace_with(*id, parts));
        }
        assert_eq!(d.blend_ids().len(), 2);
        for (a, b) in cut[0].iter().zip(&cut[1]) {
            let layers = [*a, *b];
            assert_eq!(d.blend_layers(d.blend_of_object(layers[0]).unwrap()), layers);
        }
        let (mut d, ids, _) = with_a_neighbor();
        let parts = halves(&d.object(ids[0]).unwrap().kind);
        let cut = d.replace_with(ids[0], parts);
        assert!(cut.iter().chain(&ids[1..]).all(|id| d.blend_of_object(*id).is_none()));
    }

    /// A blend of version 0.9.0: a group with a record, and profiles. A plain
    /// fill that the user put in its group is no layer.
    #[test]
    fn an_old_blend_is_found_when_the_file_opens() {
        let (mut d, id) = design();
        let kind = d.object(id).unwrap().kind.clone();
        let t = d.threads[1].id;
        let layer = |end: bool| {
            let mut k = kind.clone();
            if let ObjectKind::Fill { params, .. } = &mut k {
                let (a, b) = if end { (10.0, 100.0) } else { (100.0, 10.0) };
                params.accordion = Some(crate::decor::blend_profile(a, b));
            }
            k
        };
        d.object_mut(id).unwrap().kind = layer(false);
        let top = d.add_object(t, layer(true));
        let mut far = kind.clone();
        far.transform(&Transform::translate(50.0, 0.0));
        let far = d.add_object(t, far);
        let mut shaded = layer(true);
        shaded.transform(&Transform::translate(100.0, 0.0));
        let shaded = d.add_object(t, shaded);
        group(&mut d, &[id, top, far, shaded]);
        let g = d.object(id).unwrap().group.unwrap();
        d.blends.push(crate::BlendRecord { group: g });
        let text = crate::project::to_string(&d);
        assert!(text.contains("\"version\": 1"));
        let mut d = crate::project::from_str(&text).unwrap();
        assert_eq!(d.blend_layers(d.blend_of_object(top).unwrap()), [id, top]);
        assert!(crate::project::to_string(&d).contains("\"version\": 1"));
        let new = d.apply_blend(id, &blends()[0], BlendThreads::OfTheBlend).unwrap();
        assert_eq!((new.len(), d.objects().len()), (2, 4));
        assert!(d.object(far).is_some() && d.object(shaded).is_some());
    }

    /// The same for two columns: the profile alone makes them layers.
    #[test]
    fn an_old_blend_of_columns_is_found_when_the_file_opens() {
        let (mut d, fill) = design();
        d.remove_object(fill);
        let line = Path::new().move_to(Point::ZERO).line_to(Point::new(40.0, 0.0));
        let ids: Vec<ObjectId> = [(100.0, 10.0), (10.0, 100.0)]
            .into_iter()
            .enumerate()
            .map(|(i, (a, b))| {
                let kind = ObjectKind::Satin {
                    geometry: crate::SatinGeometry::from_centerline(&line, 5.0),
                    params: crate::SatinParams {
                        accordion: Some(crate::decor::blend_profile(a, b)),
                        ..Default::default()
                    },
                };
                let t = d.threads[i].id;
                d.add_object(t, kind)
            })
            .collect();
        group(&mut d, &ids);
        let g = d.object(ids[0]).unwrap().group.unwrap();
        d.blends.push(crate::BlendRecord { group: g });
        let d = crate::project::from_str(&crate::project::to_string(&d)).unwrap();
        assert_eq!(d.blend_layers(d.blend_of_object(ids[0]).unwrap()), ids);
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
