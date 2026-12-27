//! Monograms: one to three initials in a style, with a border and
//! ornaments (P4 Milestone 5, ADR 0019).
//!
//! `emb-letter` makes the objects of a monogram from [`MonogramSpec`]: a
//! lettering object for the initials, and satin, running and fill objects
//! for the border and the ornaments. The app adds them as one group and
//! keeps a [`MonogramRecord`] in the design, so that the monogram can
//! change later. A [`MonogramTemplate`] is a spec with a name, for new
//! initials.

use emb_geom::Point;
use serde::{Deserialize, Serialize};

use crate::{ColumnPattern, FillPattern, FontRef, LetterStitch, Rgb};

/// How the initials stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MonogramStyle {
    /// The first initial only.
    Single,
    /// The initials side by side, all the same size.
    #[default]
    Block,
    /// The middle initial larger, the outer ones smaller.
    Classic,
    /// The first initial large; the other two small, one above the other,
    /// to its right.
    Stacked,
    /// The initials in a diamond shape: tallest in the middle.
    Diamond,
    /// The initials fill an oval: the outer ones shorter.
    Oval,
}

impl MonogramStyle {
    pub const ALL: [MonogramStyle; 6] = [
        MonogramStyle::Single,
        MonogramStyle::Block,
        MonogramStyle::Classic,
        MonogramStyle::Stacked,
        MonogramStyle::Diamond,
        MonogramStyle::Oval,
    ];

    pub fn name(self) -> &'static str {
        match self {
            MonogramStyle::Single => "Single letter",
            MonogramStyle::Block => "Block",
            MonogramStyle::Classic => "Classic (large middle)",
            MonogramStyle::Stacked => "Stacked",
            MonogramStyle::Diamond => "Diamond",
            MonogramStyle::Oval => "Oval",
        }
    }
}

/// The shape of the border.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BorderShape {
    #[default]
    None,
    Circle,
    Oval,
    Square,
    RoundedSquare,
    Diamond,
    /// Two circles, the outer one a running line.
    DoubleCircle,
}

impl BorderShape {
    pub const ALL: [BorderShape; 7] = [
        BorderShape::None,
        BorderShape::Circle,
        BorderShape::Oval,
        BorderShape::Square,
        BorderShape::RoundedSquare,
        BorderShape::Diamond,
        BorderShape::DoubleCircle,
    ];

    pub fn name(self) -> &'static str {
        match self {
            BorderShape::None => "None",
            BorderShape::Circle => "Circle",
            BorderShape::Oval => "Oval",
            BorderShape::Square => "Square",
            BorderShape::RoundedSquare => "Rounded square",
            BorderShape::Diamond => "Diamond",
            BorderShape::DoubleCircle => "Double circle",
        }
    }
}

/// The stitch of the border.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BorderStitch {
    #[default]
    Satin,
    Run,
    /// A triple (bean) run.
    Triple,
}

impl BorderStitch {
    pub const ALL: [BorderStitch; 3] = [BorderStitch::Satin, BorderStitch::Run, BorderStitch::Triple];

    pub fn name(self) -> &'static str {
        match self {
            BorderStitch::Satin => "Satin",
            BorderStitch::Run => "Running stitch",
            BorderStitch::Triple => "Triple run",
        }
    }
}

/// The border round the initials (and the ornaments).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Border {
    pub shape: BorderShape,
    pub stitch: BorderStitch,
    /// The width of a satin border, in mm.
    pub width_mm: f64,
    /// The space between the initials and the border, in mm.
    pub margin_mm: f64,
}

impl Default for Border {
    fn default() -> Self {
        Border {
            shape: BorderShape::None,
            stitch: BorderStitch::Satin,
            width_mm: 2.5,
            margin_mm: 3.0,
        }
    }
}

/// A small decoration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrnamentShape {
    #[default]
    None,
    Dot,
    Diamond,
    Star,
    Heart,
    Leaf,
    /// A curled line.
    Scroll,
}

impl OrnamentShape {
    pub const ALL: [OrnamentShape; 7] = [
        OrnamentShape::None,
        OrnamentShape::Dot,
        OrnamentShape::Diamond,
        OrnamentShape::Star,
        OrnamentShape::Heart,
        OrnamentShape::Leaf,
        OrnamentShape::Scroll,
    ];

    pub fn name(self) -> &'static str {
        match self {
            OrnamentShape::None => "None",
            OrnamentShape::Dot => "Dot",
            OrnamentShape::Diamond => "Diamond",
            OrnamentShape::Star => "Star",
            OrnamentShape::Heart => "Heart",
            OrnamentShape::Leaf => "Leaf",
            OrnamentShape::Scroll => "Scroll",
        }
    }
}

/// Where the ornaments go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrnamentPlace {
    /// One on each side of the initials (mirrored).
    #[default]
    Sides,
    /// One above and one below the initials.
    TopBottom,
    /// Both.
    All,
}

impl OrnamentPlace {
    pub const ALL: [OrnamentPlace; 3] = [OrnamentPlace::Sides, OrnamentPlace::TopBottom, OrnamentPlace::All];

    pub fn name(self) -> &'static str {
        match self {
            OrnamentPlace::Sides => "Left and right",
            OrnamentPlace::TopBottom => "Above and below",
            OrnamentPlace::All => "All four sides",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Ornaments {
    pub shape: OrnamentShape,
    pub place: OrnamentPlace,
    /// The size of one ornament, in mm.
    pub size_mm: f64,
}

impl Default for Ornaments {
    fn default() -> Self {
        Ornaments {
            shape: OrnamentShape::None,
            place: OrnamentPlace::Sides,
            size_mm: 6.0,
        }
    }
}

/// The most borders and ornaments of a monogram (P32, ADR 0344).
pub const MAX_BORDERS: usize = 4;
pub const MAX_ORNAMENTS: usize = 8;
/// The most objects of one ornament that comes from a design.
pub const MAX_ORNAMENT_PARTS: usize = 400;

/// One more border, round the borders before it (P32, ADR 0344).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MoreBorder {
    #[serde(default)]
    pub border: Border,
    /// The type of the column of a satin border.
    #[serde(default, skip_serializing_if = "is_satin")]
    pub column: ColumnPattern,
    pub color: Rgb,
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

fn is_satin(c: &ColumnPattern) -> bool {
    *c == ColumnPattern::Satin
}

/// Where one ornament goes: beside, over or under the initials.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrnamentSpot {
    #[default]
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl OrnamentSpot {
    pub const ALL: [OrnamentSpot; 8] = [
        OrnamentSpot::Left,
        OrnamentSpot::Right,
        OrnamentSpot::Top,
        OrnamentSpot::Bottom,
        OrnamentSpot::TopLeft,
        OrnamentSpot::TopRight,
        OrnamentSpot::BottomLeft,
        OrnamentSpot::BottomRight,
    ];

    pub fn name(self) -> &'static str {
        match self {
            OrnamentSpot::Left => "Left",
            OrnamentSpot::Right => "Right",
            OrnamentSpot::Top => "Above",
            OrnamentSpot::Bottom => "Below",
            OrnamentSpot::TopLeft => "Above, left",
            OrnamentSpot::TopRight => "Above, right",
            OrnamentSpot::BottomLeft => "Below, left",
            OrnamentSpot::BottomRight => "Below, right",
        }
    }

    /// The direction from the middle of the initials: -1, 0 or 1 for each
    /// axis (Y down).
    pub fn direction(self) -> (f64, f64) {
        match self {
            OrnamentSpot::Left => (-1.0, 0.0),
            OrnamentSpot::Right => (1.0, 0.0),
            OrnamentSpot::Top => (0.0, -1.0),
            OrnamentSpot::Bottom => (0.0, 1.0),
            OrnamentSpot::TopLeft => (-1.0, -1.0),
            OrnamentSpot::TopRight => (1.0, -1.0),
            OrnamentSpot::BottomLeft => (-1.0, 1.0),
            OrnamentSpot::BottomRight => (1.0, 1.0),
        }
    }
}

/// The stitch of one ornament.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrnamentStitch {
    /// A fill (the scroll: a triple run).
    #[default]
    Fill,
    /// A satin column along the edge.
    SatinLine,
    /// A triple run along the edge.
    Triple,
}

impl OrnamentStitch {
    pub const ALL: [OrnamentStitch; 3] = [OrnamentStitch::Fill, OrnamentStitch::SatinLine, OrnamentStitch::Triple];

    pub fn name(self) -> &'static str {
        match self {
            OrnamentStitch::Fill => "Fill",
            OrnamentStitch::SatinLine => "Satin line",
            OrnamentStitch::Triple => "Triple run",
        }
    }
}

/// An object of an ornament that comes from a design, with its color.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrnamentPart {
    pub color: Rgb,
    pub kind: crate::ObjectKind,
    /// Its other threads, its machine functions and its start and end. `None`:
    /// a part that the program makes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loose: Option<Box<crate::Loose>>,
}

impl OrnamentPart {
    /// A part that the program makes.
    pub fn new(color: Rgb, kind: crate::ObjectKind) -> OrnamentPart {
        OrnamentPart {
            color,
            kind,
            loose: None,
        }
    }

    /// The object `o` of the design `d` as a part.
    pub fn of(d: &crate::Design, o: &crate::DesignObject) -> Option<OrnamentPart> {
        Some(OrnamentPart {
            color: d.thread(o.thread)?.color,
            kind: o.kind.clone(),
            loose: Some(Box::new(crate::Loose::of(d, o))),
        })
    }

    pub fn transform(&mut self, t: &emb_geom::Transform) {
        self.kind.transform(t);
        if let Some(l) = &mut self.loose {
            l.transform(t);
        }
    }
}

/// One ornament with a place, a size and a color of its own (P32, ADR 0344).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ornament {
    #[serde(default)]
    pub shape: OrnamentShape,
    #[serde(default)]
    pub spot: OrnamentSpot,
    /// The size of its longer side, in mm.
    pub size_mm: f64,
    pub color: Rgb,
    #[serde(default, skip_serializing_if = "is_default")]
    pub stitch: OrnamentStitch,
    /// The pattern of its fill.
    #[serde(default, skip_serializing_if = "is_default")]
    pub pattern: FillPattern,
    /// The objects of a design of the user, in place of `shape`: they keep
    /// their stitches and their colors.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub design: Vec<OrnamentPart>,
    /// The name of that design, for the list.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub design_name: String,
    /// The pictures of the fabrics that the objects of `design` have, each one
    /// time.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fabrics: Vec<crate::FabricPicture>,
}

impl Ornament {
    pub fn new(shape: OrnamentShape, spot: OrnamentSpot, color: Rgb) -> Ornament {
        Ornament {
            shape,
            spot,
            size_mm: 6.0,
            color,
            stitch: OrnamentStitch::Fill,
            pattern: FillPattern::Tatami,
            design: Vec::new(),
            design_name: String::new(),
            fabrics: Vec::new(),
        }
    }
}

/// The stitches of the initials (P32, ADR 0344).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct LetterLook {
    #[serde(default, skip_serializing_if = "is_default")]
    pub stitch: LetterStitch,
    #[serde(default, skip_serializing_if = "is_satin")]
    pub column: ColumnPattern,
    #[serde(default, skip_serializing_if = "is_default")]
    pub pattern: FillPattern,
}

/// Everything about a monogram except the initials.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonogramSpec {
    pub style: MonogramStyle,
    pub font: FontRef,
    /// The height of the largest initial, in mm.
    pub height_mm: f64,
    #[serde(default)]
    pub border: Border,
    #[serde(default)]
    pub ornaments: Ornaments,
    pub letter_color: Rgb,
    pub border_color: Rgb,
    pub ornament_color: Rgb,
    /// The stitches of the initials. An older program drops this setting and
    /// the ones below: the objects in the design stay the same.
    #[serde(default, skip_serializing_if = "is_default")]
    pub letters: LetterLook,
    /// The type of the column of a satin border.
    #[serde(default, skip_serializing_if = "is_satin")]
    pub border_column: ColumnPattern,
    /// The borders round `border` (at most [`MAX_BORDERS`] with it).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub more_borders: Vec<MoreBorder>,
    /// Ornaments with a place and a color of their own (at most
    /// [`MAX_ORNAMENTS`] with those of `ornaments`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub more_ornaments: Vec<Ornament>,
}

impl MonogramSpec {
    /// A block monogram in `font` with no border or ornaments.
    pub fn new(font: FontRef) -> MonogramSpec {
        MonogramSpec {
            style: MonogramStyle::Block,
            font,
            height_mm: 30.0,
            border: Border::default(),
            ornaments: Ornaments::default(),
            letter_color: Rgb(25, 35, 90),
            border_color: Rgb(180, 140, 40),
            ornament_color: Rgb(180, 140, 40),
            letters: LetterLook::default(),
            border_column: ColumnPattern::Satin,
            more_borders: Vec::new(),
            more_ornaments: Vec::new(),
        }
    }

    /// The number of ornaments of `ornaments`.
    pub fn first_ornaments(&self) -> usize {
        match (self.ornaments.shape, self.ornaments.place) {
            (OrnamentShape::None, _) => 0,
            (_, OrnamentPlace::All) => 4,
            _ => 2,
        }
    }

    /// The first spot with no ornament.
    pub fn free_spot(&self) -> Option<OrnamentSpot> {
        let first = self.first_ornaments() > 0;
        let sides = first && self.ornaments.place != OrnamentPlace::TopBottom;
        let ends = first && self.ornaments.place != OrnamentPlace::Sides;
        OrnamentSpot::ALL.into_iter().find(|s| {
            let taken = match s {
                OrnamentSpot::Left | OrnamentSpot::Right => sides,
                OrnamentSpot::Top | OrnamentSpot::Bottom => ends,
                _ => false,
            };
            !taken && !self.more_ornaments.iter().any(|o| o.spot == *s)
        })
    }

    /// `true` if the numbers and the lists of the spec can be those of a
    /// monogram (a file can have any).
    pub fn is_right(&self) -> bool {
        let size = |v: f64| v.is_finite() && v.abs() <= crate::project::MAX_COORD_MM;
        let border = |b: &Border| size(b.width_mm) && size(b.margin_mm);
        size(self.height_mm)
            && size(self.ornaments.size_mm)
            && border(&self.border)
            && self.more_borders.len() < MAX_BORDERS
            && self.more_borders.iter().all(|b| border(&b.border))
            && self.more_ornaments.len() <= MAX_ORNAMENTS
            && self.more_ornaments.iter().all(|o| {
                size(o.size_mm)
                    && o.fabrics.len() <= crate::fabric_picture::MAX_FABRIC_PICTURES
                    && o.fabrics.iter().all(|f| f.is_right())
                    && o.design.len() <= MAX_ORNAMENT_PARTS
                    && o.design.iter().all(|p| {
                        crate::project::kind_in_range(&p.kind) && p.loose.as_ref().is_none_or(|l| l.is_right())
                    })
            })
    }
}

/// A monogram in a design: the group of its objects, the initials and the
/// spec, and the middle of the monogram in the design.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonogramRecord {
    pub group: u32,
    pub initials: String,
    pub spec: MonogramSpec,
    pub center: Point,
}

/// A named monogram spec for new initials.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonogramTemplate {
    pub name: String,
    pub spec: MonogramSpec,
}

/// The file extension of monogram templates (JSON).
pub const TEMPLATE_EXTENSION: &str = "monogram";

impl MonogramTemplate {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn from_json(s: &str) -> Result<MonogramTemplate, String> {
        let t: MonogramTemplate = serde_json::from_str(s).map_err(|e| e.to_string())?;
        if t.spec.is_right() {
            Ok(t)
        } else {
            Err(emb_geom::text::tr("a number of the monogram is out of range").into())
        }
    }

    /// The templates that come with the app, in `font` (a bundled
    /// embroidery font).
    pub fn builtin(font: &FontRef) -> Vec<MonogramTemplate> {
        let t = |name: &str, style, border: Border, ornaments: Ornaments| MonogramTemplate {
            name: name.to_string(),
            spec: MonogramSpec {
                style,
                border,
                ornaments,
                ..MonogramSpec::new(font.clone())
            },
        };
        let border = |shape, stitch| Border {
            shape,
            stitch,
            ..Border::default()
        };
        let orn = |shape, place, size_mm| Ornaments { shape, place, size_mm };
        vec![
            t(
                "Classic in a circle",
                MonogramStyle::Classic,
                border(BorderShape::Circle, BorderStitch::Satin),
                Ornaments::default(),
            ),
            t(
                "Diamond with hearts",
                MonogramStyle::Diamond,
                Border::default(),
                orn(OrnamentShape::Heart, OrnamentPlace::Sides, 8.0),
            ),
            t(
                "Block in a square",
                MonogramStyle::Block,
                border(BorderShape::RoundedSquare, BorderStitch::Triple),
                orn(OrnamentShape::Dot, OrnamentPlace::Sides, 4.0),
            ),
            t(
                "Stacked in an oval",
                MonogramStyle::Stacked,
                border(BorderShape::Oval, BorderStitch::Satin),
                Ornaments::default(),
            ),
            t(
                "Oval in a double circle",
                MonogramStyle::Oval,
                border(BorderShape::DoubleCircle, BorderStitch::Satin),
                orn(OrnamentShape::Star, OrnamentPlace::TopBottom, 6.0),
            ),
            t(
                "Single letter with scrolls",
                MonogramStyle::Single,
                border(BorderShape::Diamond, BorderStitch::Run),
                orn(OrnamentShape::Scroll, OrnamentPlace::Sides, 14.0),
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_round_trip() {
        let all = MonogramTemplate::builtin(&FontRef::embroidery("Block Sans", ""));
        assert_eq!(all.len(), 6);
        for t in all {
            assert_eq!(MonogramTemplate::from_json(&t.to_json()).unwrap(), t);
        }
        let min: MonogramSpec = serde_json::from_str(
            r##"{"style":"classic","font":{"family":"F","style":""},"height_mm":20,
                "letter_color":"#000000","border_color":"#000000","ornament_color":"#000000"}"##,
        )
        .unwrap();
        assert_eq!(min.border, Border::default());
        // A monogram of today has nothing of P32 in its file.
        let text = serde_json::to_string(&min).unwrap();
        for new in ["letters", "border_column", "more_borders", "more_ornaments"] {
            assert!(!text.contains(new), "{text}");
        }
    }

    #[test]
    fn more_borders_and_ornaments_round_trip_and_have_limits() {
        let mut t = MonogramTemplate::builtin(&FontRef::embroidery("Block Sans", "")).remove(0);
        t.spec.letters.stitch = LetterStitch::Fill;
        t.spec.letters.pattern = FillPattern::Spiral;
        let more = MoreBorder {
            border: Border::default(),
            column: ColumnPattern::EStitch,
            color: Rgb(1, 2, 3),
        };
        t.spec.more_borders = vec![more; 3];
        let mut o = Ornament::new(OrnamentShape::Star, OrnamentSpot::TopLeft, Rgb(9, 8, 7));
        o.design = vec![OrnamentPart {
            loose: None,
            color: Rgb(5, 5, 5),
            kind: crate::ObjectKind::Running {
                path: emb_geom::Path::new().move_to(Point::ZERO).line_to(Point::new(5.0, 5.0)),
                params: Default::default(),
            },
        }];
        t.spec.more_ornaments = vec![o; 8];
        assert_eq!(MonogramTemplate::from_json(&t.to_json()).unwrap(), t);
        assert_eq!(t.spec.free_spot(), Some(OrnamentSpot::Left));
        let bad = |f: &dyn Fn(&mut MonogramSpec)| {
            let mut t = t.clone();
            f(&mut t.spec);
            assert!(!t.spec.is_right());
            assert!(MonogramTemplate::from_json(&t.to_json()).is_err());
        };
        bad(&|s| s.more_borders.push(more));
        bad(&|s| s.more_ornaments.push(s.more_ornaments[0].clone()));
        bad(&|s| s.more_borders[1].border.margin_mm = 1e9);
        bad(&|s| s.more_ornaments[7].size_mm = -1e9);
        bad(&|s| {
            s.more_ornaments[2].design[0].kind = crate::ObjectKind::Running {
                path: emb_geom::Path::new().move_to(Point::ZERO).line_to(Point::new(5e9, 5.0)),
                params: Default::default(),
            }
        });
    }
}
