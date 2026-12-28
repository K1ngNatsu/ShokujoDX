//! The cord of a line with cording, and the settings of the hand-stitch look
//! (P31 Milestone 6, ADR 0325 and 0326).
//!
//! A cord is not a thread of the machine: the operator lays it on the
//! fabric. So it is not in the threads of the design, and it changes no
//! color count and no needle. The views and the sheets show it.

use emb_geom::Polyline;
use serde::{Deserialize, Serialize};

use crate::{Design, ObjectId, ObjectKind, Rgb, RunningParams};

/// The cord of a line with cording ([`RunningParams::cording`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cord {
    /// The width of the cord, mm. The zigzag over it is wider
    /// ([`Cord::hold_width_mm`]).
    pub width_mm: f64,
    pub color: Rgb,
    /// The distance between the stitches of the zigzag that holds the cord.
    pub hold_spacing_mm: f64,
    /// The name of the cord on the worksheet (the product, its number).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
}

impl Default for Cord {
    /// The cord that the zigzag of the versions with no cord settings fits.
    fn default() -> Self {
        Cord {
            width_mm: 1.2,
            color: Rgb(184, 134, 72),
            hold_spacing_mm: 2.5,
            name: String::new(),
        }
    }
}

impl Cord {
    pub const WIDTHS_MM: std::ops::RangeInclusive<f64> = 0.4..=8.0;
    pub const HOLD_SPACINGS_MM: std::ops::RangeInclusive<f64> = 0.8..=10.0;
    /// The longest name, in characters.
    pub const MAX_NAME: usize = 60;
    /// The needle goes in this far beside the cord, mm.
    pub const BESIDE_MM: f64 = 0.4;

    /// The cord with each value in its range (a file can have any value).
    pub fn sound(&self) -> Cord {
        let within = |v: f64, r: std::ops::RangeInclusive<f64>, other: f64| {
            if v.is_finite() {
                v.clamp(*r.start(), *r.end())
            } else {
                other
            }
        };
        let d = Cord::default();
        Cord {
            width_mm: within(self.width_mm, Cord::WIDTHS_MM, d.width_mm),
            color: self.color,
            hold_spacing_mm: within(self.hold_spacing_mm, Cord::HOLD_SPACINGS_MM, d.hold_spacing_mm),
            name: self
                .name
                .chars()
                .filter(|c| !c.is_control())
                .take(Cord::MAX_NAME)
                .collect(),
        }
    }

    /// The width of the zigzag over the cord, mm: its needle points are
    /// [`Cord::BESIDE_MM`] beside the cord.
    pub fn hold_width_mm(&self) -> f64 {
        self.width_mm + 2.0 * Cord::BESIDE_MM
    }

    /// `true` if the zigzag is not the zigzag of the default cord.
    pub fn changes_stitches(&self) -> bool {
        let (s, d) = (self.sound(), Cord::default());
        s.width_mm != d.width_mm || s.hold_spacing_mm != d.hold_spacing_mm
    }
}

/// A cord on the design.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedCord {
    pub object: ObjectId,
    /// Its settings, each in its range.
    pub cord: Cord,
    /// Its middle lines, design coordinates.
    pub lines: Vec<Polyline>,
}

impl PlacedCord {
    /// The length of the cord on the design, mm.
    pub fn length_mm(&self) -> f64 {
        self.lines.iter().map(Polyline::length).sum()
    }
}

impl RunningParams {
    /// The cord of the line, with each value in its range.
    pub fn sewn_cord(&self) -> Option<Cord> {
        self.cording.then(|| self.cord.sound())
    }
}

/// The distance of the middle line of a cord from its curve, mm.
const CORD_TOL_MM: f64 = 0.05;

impl Design {
    /// The cord of the object `id`.
    pub fn cord_of(&self, id: ObjectId) -> Option<PlacedCord> {
        let ObjectKind::Running { path, params } = &self.object(id)?.kind else {
            return None;
        };
        Some(PlacedCord {
            object: id,
            cord: params.sewn_cord()?,
            lines: path
                .flatten(CORD_TOL_MM)
                .into_iter()
                .filter(|l| l.points.len() > 1)
                .collect(),
        })
    }

    /// The cords of the design in sew order.
    pub fn cords(&self) -> Vec<PlacedCord> {
        self.objects().iter().filter_map(|o| self.cord_of(o.id)).collect()
    }
}

/// The parts of the hand-stitch look, each with a value of its own. They go
/// with the setting `hand_mm`, which moves the needle points the same in all
/// directions.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct HandLook {
    /// The needle points move along the stitches by up to this much: long
    /// and short stitches, uneven ends.
    #[serde(skip_serializing_if = "crate::object::is_zero")]
    pub along_mm: f64,
    /// They move across the stitches by up to this much: the stitches have
    /// different angles.
    #[serde(skip_serializing_if = "crate::object::is_zero")]
    pub across_mm: f64,
    /// This part of the stitches sews three times, as a thicker thread.
    #[serde(skip_serializing_if = "crate::object::is_zero")]
    pub thick_percent: f64,
    /// Another number gives another random look with the same settings.
    #[serde(skip_serializing_if = "is_first")]
    pub look: u32,
}

fn is_first(n: &u32) -> bool {
    *n == 0
}

impl HandLook {
    pub const MAX_MM: f64 = 1.5;
    /// The highest number of a look.
    pub const MAX_LOOK: u32 = 99;

    /// With each value in its range.
    pub fn sound(&self) -> HandLook {
        let within = |v: f64, max: f64| if v.is_finite() { v.clamp(0.0, max) } else { 0.0 };
        HandLook {
            along_mm: within(self.along_mm, Self::MAX_MM),
            across_mm: within(self.across_mm, Self::MAX_MM),
            thick_percent: within(self.thick_percent, 100.0),
            look: self.look.min(Self::MAX_LOOK),
        }
    }

    /// `true` if the look changes the stitches of an object that has the
    /// hand-stitch effect `hand_mm`.
    pub fn is_active(&self, hand_mm: f64) -> bool {
        let s = self.sound();
        s.along_mm > 0.0 || s.across_mm > 0.0 || s.thick_percent > 0.0 || (hand_mm > 0.0 && s.look != 0)
    }
}

#[cfg(test)]
mod tests {
    use emb_geom::{Path, Point};

    use super::*;

    #[test]
    fn a_design_gives_its_cords_with_their_length() {
        let mut d = Design::new("Cord");
        let t = d.add_thread("Gold", Rgb(200, 160, 40));
        let mut params = RunningParams {
            cording: true,
            ..Default::default()
        };
        params.cord.width_mm = 900.0;
        params.cord.name = "a\u{7}b".into();
        let id = d.add_object(
            t,
            ObjectKind::Running {
                path: Path::new().move_to(Point::ZERO).line_to(Point::new(30.0, 40.0)),
                params,
            },
        );
        let c = d.cords();
        assert_eq!((c.len(), c[0].object), (1, id));
        assert!((c[0].length_mm() - 50.0).abs() < 1e-9);
        assert_eq!((c[0].cord.width_mm, c[0].cord.name.as_str()), (8.0, "ab"));
        assert_eq!(d.threads.len(), 1, "a cord is no thread");
        assert_eq!(Cord::default().hold_width_mm(), 2.0, "the zigzag of before");
    }
}
