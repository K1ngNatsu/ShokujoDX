//! Machine profiles from `data/machines.toml`.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{FileSettings, HoopCatalog, ModelError};

/// The built-in profiles, from `data/machines.toml` at build time.
pub static BUILTIN_MACHINES_TOML: &str = include_str!("../../../data/machines.toml");

/// File format ids that a profile can name. Lowercase file extensions.
pub const KNOWN_FORMATS: &[&str] = &[
    "vp3", "dst", "pes", "pec", "exp", "jef", "xxx", "hus", "sew", "vip", "tbf", "tap", "dsb", "dsz", "10o", "100",
    "u01", "dat",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MachineProfile {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brand: Option<String>,
    /// Format that the export dialog selects first.
    pub default_format: String,
    /// Formats that the machine reads.
    pub formats: Vec<String>,
    /// Hoop preset ids that fit the machine.
    pub hoops: Vec<String>,
    pub max_stitch_length_mm: f64,
    pub min_stitch_length_mm: f64,
    /// Used for the estimated sew time.
    pub stitches_per_minute: u32,
    /// Gaps between objects of one color up to this length get a travel
    /// stitch; longer gaps get a trim. If not set, the engine default (2 mm).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trim_gap_mm: Option<f64>,
    /// DST and TAP: the number of jump records that make a trim (the
    /// machine cuts the thread after so many jumps). Default 3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trim_jumps: Option<u32>,
    /// DST and TAP: the move of each jump of a trim, mm. Default 0.4.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trim_jump_mm: Option<f64>,
    /// The number of needles of a multi-needle machine (ADR 0063). `None`:
    /// one needle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needles: Option<u8>,
    /// The number of heads of a machine that sews more pieces at a time
    /// (P13 Milestone 1). `None`: one head.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heads: Option<u8>,
    /// The settings of its machine files (ADR 0333).
    #[serde(default, skip_serializing_if = "FileSettings::is_standard")]
    pub file: FileSettings,
    /// The number of needles that the user set in the program, if it is not
    /// that of the profile. It is not in the file of the machine.
    #[serde(skip)]
    pub needles_now: Option<u8>,
}

/// The most heads of a machine.
pub const MAX_HEADS: u32 = 50;

/// The values that machine files can have for [`MachineProfile::trim_jumps`].
pub const TRIM_JUMPS_RANGE: std::ops::RangeInclusive<u32> = 1..=9;
/// The values for [`MachineProfile::trim_jump_mm`].
pub const TRIM_JUMP_MM_RANGE: std::ops::RangeInclusive<f64> = 0.2..=6.0;

impl MachineProfile {
    fn validate(&self) -> Result<(), String> {
        let id = &self.id;
        if id.is_empty()
            || !id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
        {
            return Err(format!("machine id {id:?} must use only a-z, 0-9, '_' and '-'"));
        }
        if self.formats.is_empty() {
            return Err(format!("machine {id}: formats is empty"));
        }
        for f in &self.formats {
            if !KNOWN_FORMATS.contains(&f.as_str()) {
                return Err(format!("machine {id}: unknown format {f:?}"));
            }
        }
        if self.trim_jumps.is_some_and(|n| !TRIM_JUMPS_RANGE.contains(&n)) {
            return Err(format!("machine {id}: trim_jumps must be 1 to 9"));
        }
        if self.trim_jump_mm.is_some_and(|v| !TRIM_JUMP_MM_RANGE.contains(&v)) {
            return Err(format!("machine {id}: trim_jump_mm must be 0.2 to 6.0"));
        }
        if self
            .needles
            .is_some_and(|n| !crate::needles::NEEDLES_RANGE.contains(&n))
        {
            return Err(format!(
                "machine {id}: needles must be 1 to {}",
                crate::needles::MAX_NEEDLES
            ));
        }
        if self.heads.is_some_and(|n| n == 0 || u32::from(n) > MAX_HEADS) {
            return Err(format!("machine {id}: heads must be 1 to {MAX_HEADS}"));
        }
        if !self.formats.contains(&self.default_format) {
            return Err(format!("machine {id}: default_format must be in formats"));
        }
        if self.hoops.is_empty() {
            return Err(format!("machine {id}: hoops is empty"));
        }
        let (min, max) = (self.min_stitch_length_mm, self.max_stitch_length_mm);
        if !(min.is_finite() && max.is_finite() && min > 0.0 && min < max) {
            return Err(format!(
                "machine {id}: stitch lengths must be more than 0, with min less than max"
            ));
        }
        if self.file != self.file.in_range() {
            return Err(format!("machine {id}: a value of its file settings is out of range"));
        }
        if self.stitches_per_minute == 0 {
            return Err(format!("machine {id}: stitches_per_minute must be more than 0"));
        }
        if let Some(g) = self.trim_gap_mm
            && !(g.is_finite() && g >= 0.0)
        {
            return Err(format!("machine {id}: trim_gap_mm must be 0 or more"));
        }
        Ok(())
    }
}

/// The times for the sew-time estimate of a machine. The user can change
/// them for each machine (Hoop > Machine Settings).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SewTimes {
    pub stitches_per_minute: u32,
    /// Seconds for a color change: the operator changes the thread on a
    /// single-needle machine; a multi-needle machine changes by itself.
    pub color_change_s: f64,
    pub trim_s: f64,
    /// Seconds for a stop (for example to put on appliqué fabric).
    pub stop_s: f64,
    /// The number of heads: the pieces that the machine sews at a time
    /// (P13 Milestone 1).
    pub heads: u32,
    /// Seconds to hoop one piece and to take it out of the hoop after it
    /// sews.
    pub hoop_s: f64,
    /// Seconds to take the hoops off the machine and put the next hoops on.
    pub frame_change_s: f64,
    /// True if the operator hoops the next pieces while the machine sews
    /// (a second set of hoops).
    pub hoop_while_sewing: bool,
}

impl Default for SewTimes {
    fn default() -> Self {
        SewTimes {
            stitches_per_minute: 600,
            color_change_s: 30.0,
            trim_s: 5.0,
            stop_s: 30.0,
            heads: 1,
            hoop_s: 60.0,
            frame_change_s: 20.0,
            hoop_while_sewing: true,
        }
    }
}

impl SewTimes {
    /// The sew time of the stitches `s` in minutes, with `extra_stops` more
    /// stops (for example the thread changes of ADR 0063).
    pub fn minutes_of(&self, s: &crate::StitchDesign, extra_stops: usize) -> f64 {
        let stops = s.records.iter().filter(|r| r.kind == crate::StitchKind::Stop).count();
        self.minutes(
            s.stitch_count(),
            s.color_count().saturating_sub(1),
            s.trim_count(),
            stops + extra_stops,
        )
    }

    /// The sew time in minutes.
    pub fn minutes(&self, stitches: usize, color_changes: usize, trims: usize, stops: usize) -> f64 {
        stitches as f64 / f64::from(self.stitches_per_minute.max(1))
            + (color_changes as f64 * self.color_change_s + trims as f64 * self.trim_s + stops as f64 * self.stop_s)
                / 60.0
    }
}

impl MachineProfile {
    /// The default times of the machine: its speed, and general times for
    /// color changes, trims and stops.
    pub fn sew_times(&self) -> SewTimes {
        SewTimes {
            stitches_per_minute: self.stitches_per_minute,
            heads: self.heads.map_or(1, u32::from),
            ..SewTimes::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MachineCatalog {
    #[serde(rename = "machine", default)]
    pub machines: Vec<MachineProfile>,
}

impl MachineCatalog {
    /// Parses and validates a machine catalog in TOML. Use
    /// [`MachineCatalog::validate_hoops`] to check the hoop ids.
    pub fn from_toml_str(s: &str) -> Result<Self, ModelError> {
        let cat: MachineCatalog = toml::from_str(s).map_err(|source| ModelError::Toml {
            what: "machine catalog",
            source,
        })?;
        cat.validate()?;
        Ok(cat)
    }

    pub fn load(path: &std::path::Path) -> Result<Self, ModelError> {
        let s = emb_geom::fs::read_to_string(path).map_err(|source| ModelError::Io {
            path: path.display().to_string(),
            source,
        })?;
        Self::from_toml_str(&s)
    }

    /// The profiles from `data/machines.toml` at build time.
    pub fn builtin() -> Self {
        Self::from_toml_str(BUILTIN_MACHINES_TOML).expect("built-in data/machines.toml is valid (tested)")
    }

    pub fn validate(&self) -> Result<(), ModelError> {
        let invalid = |message| ModelError::Invalid {
            what: "machine catalog",
            message,
        };
        let mut ids = BTreeSet::new();
        for m in &self.machines {
            m.validate().map_err(invalid)?;
            if !ids.insert(m.id.as_str()) {
                return Err(invalid(format!("machine id {:?} is used more than once", m.id)));
            }
        }
        Ok(())
    }

    /// Checks that each hoop id in each profile is in the hoop catalog.
    pub fn validate_hoops(&self, hoops: &HoopCatalog) -> Result<(), ModelError> {
        for m in &self.machines {
            for h in &m.hoops {
                if hoops.get(h).is_none() {
                    return Err(ModelError::Invalid {
                        what: "machine catalog",
                        message: format!("machine {}: hoop {h:?} is not in the hoop catalog", m.id),
                    });
                }
            }
        }
        Ok(())
    }

    /// Takes the hoops that are not in the hoop catalog out of the
    /// machines. Returns the names of the machines that changed.
    pub fn drop_missing_hoops(&mut self, hoops: &HoopCatalog) -> Vec<String> {
        let mut changed = Vec::new();
        for m in &mut self.machines {
            let before = m.hoops.len();
            m.hoops.retain(|h| hoops.get(h).is_some());
            if m.hoops.len() != before {
                changed.push(m.name.clone());
            }
        }
        changed
    }

    pub fn get(&self, id: &str) -> Option<&MachineProfile> {
        self.machines.iter().find(|m| m.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sew_minutes() {
        let t = SewTimes {
            stitches_per_minute: 600,
            color_change_s: 30.0,
            trim_s: 6.0,
            stop_s: 60.0,
            ..SewTimes::default()
        };
        // 1 min of stitches, 2 color changes (1 min), 10 trims (1 min), 1 stop (1 min).
        assert!((t.minutes(600, 2, 10, 1) - 4.0).abs() < 1e-9);
        let topaz = MachineCatalog::builtin();
        let m = topaz.get("husqvarna_topaz20").unwrap();
        assert_eq!(m.sew_times().stitches_per_minute, m.stitches_per_minute);
    }

    #[test]
    fn the_library_has_the_brands_and_a_generic_profile_for_each_format() {
        let c = MachineCatalog::builtin();
        let hoops = crate::HoopCatalog::builtin();
        c.validate_hoops(&hoops).unwrap();
        for brand in [
            "Brother",
            "Baby Lock",
            "Janome",
            "Elna",
            "Husqvarna Viking",
            "Pfaff",
            "Singer",
            "Bernina",
            "Tajima",
        ] {
            assert!(c.machines.iter().any(|m| m.brand.as_deref() == Some(brand)), "{brand}");
        }
        for (id, format) in [
            ("generic", "dst"),
            ("generic_pes", "pes"),
            ("generic_jef", "jef"),
            ("generic_vp3", "vp3"),
            ("generic_exp", "exp"),
        ] {
            assert_eq!(c.get(id).unwrap().default_format, format);
        }
        // The first hoop of a machine of the library is its largest field.
        // A generic profile lists its hoop for new designs first; the Topaz
        // 20 and the profiles of the multi-needle brands list their hoops
        // another way.
        let area = |id: &String| hoops.get(id).map_or(0.0, |h| h.width_mm * h.height_mm);
        for m in &c.machines {
            if m.brand.is_none() || m.id == "husqvarna_topaz20" || m.needles == Some(15) {
                assert!(m.brand.is_some() || m.hoops[0] == "medium_130x180", "{}", m.id);
                continue;
            }
            let first = area(&m.hoops[0]);
            assert!(m.hoops.iter().all(|h| area(h) <= first), "{}", m.id);
        }
        // Each hoop of a machine fits in its field (the first hoop).
        for m in c.machines.iter().filter(|m| m.brand.is_some() && m.needles != Some(15)) {
            let field = hoops.get(&m.hoops[0]).unwrap();
            for id in &m.hoops {
                let h = hoops.get(id).unwrap();
                assert!(
                    h.width_mm <= field.width_mm + 1e-9 && h.height_mm <= field.height_mm + 1e-9,
                    "{}: {id}",
                    m.id
                );
            }
        }
    }

    /// The fields of the multi-needle models are wide: the Brother pages
    /// give "14" x 8"", the Baby Lock guides "360 mm (W) × 200 mm (H)" and
    /// Tajima "D:200mm W:300mm" (ADR 0236). The brand profiles with 15
    /// needles keep their list of hoop classes.
    #[test]
    fn the_multi_needle_models_have_wide_fields() {
        let c = MachineCatalog::builtin();
        let hoops = crate::HoopCatalog::builtin();
        let models: Vec<&MachineProfile> = c
            .machines
            .iter()
            .filter(|m| m.needles.is_some_and(|n| n > 1 && n < 15) || m.id == "brother_pr1x")
            .collect();
        assert!(models.len() >= 15, "{}", models.len());
        for m in models {
            let field = hoops.get(&m.hoops[0]).unwrap();
            assert!(field.width_mm > field.height_mm, "{}", m.id);
        }
    }

    /// The owner's industrial machine (2026-12-16): 12 needles, DST, the
    /// tubular hoops of its listings and the wide cap frame, in a field
    /// that is wide.
    #[test]
    fn the_tajima_tmex_c1201_has_its_needles_hoops_and_cap_frame() {
        let c = MachineCatalog::builtin();
        let hoops = crate::HoopCatalog::builtin();
        let m = c.get("tajima_tmex_c1201").unwrap();
        assert_eq!(m.brand.as_deref(), Some("Tajima"));
        assert_eq!(m.needles, Some(12));
        assert_eq!(m.default_format, "dst");
        let field = hoops.get(&m.hoops[0]).unwrap();
        assert_eq!((field.width_mm, field.height_mm), (450.0, 360.0));
        for id in ["round_90", "round_210", "rect_240x300", "square_300x300", "cap_360x75"] {
            assert!(m.hoops.iter().any(|h| h == id), "{id}");
        }
        assert!(m.hoops.iter().any(|h| hoops.get(h).is_some_and(|h| h.cap)));
    }

    #[test]
    fn builtin_catalog_is_valid() {
        let cat = MachineCatalog::builtin();
        cat.validate_hoops(&HoopCatalog::builtin()).unwrap();
        let topaz = cat.get("husqvarna_topaz20").unwrap();
        assert_eq!(topaz.default_format, "vp3");
        // The 360 x 200 hoop does not fit the Topaz 20.
        assert!(!topaz.hoops.iter().any(|h| h == "extra_large_360x200"));
        for id in ["tajima", "happy", "toyota", "ricoma", "bai", "highland"] {
            let m = cat.get(id).unwrap_or_else(|| panic!("no profile {id}"));
            assert!(m.hoops.iter().any(|h| h == "field_360x500"), "{id}");
        }
        assert_eq!(cat.get("happy").unwrap().default_format, "tap");
        for id in ["tajima", "happy", "toyota", "ricoma", "bai", "highland", "barudan"] {
            assert_eq!(cat.get(id).unwrap().needles, Some(15), "{id}");
        }
        assert_eq!(topaz.needles, None);
        assert_eq!(topaz.sew_times().heads, 1);
        let two = MachineCatalog::from_toml_str(
            "[[machine]]
id='m'
name='M'
default_format='dst'
formats=['dst']
hoops=['small_100x100']
             max_stitch_length_mm=12.0
min_stitch_length_mm=0.3
stitches_per_minute=600
heads=6",
        )
        .unwrap();
        assert_eq!(two.machines[0].sew_times().heads, 6);
    }

    #[test]
    fn rejects_bad_profiles() {
        let base = |extra: &str| {
            format!(
                "[[machine]]\nid='m'\nname='M'\ndefault_format='dst'\nformats=['dst']\nhoops=['small_100x100']\n\
                 max_stitch_length_mm=12.0\nmin_stitch_length_mm=0.3\nstitches_per_minute=600\n{extra}"
            )
        };
        assert!(MachineCatalog::from_toml_str(&base("")).is_ok());
        let bad = [
            base("").replace("default_format='dst'", "default_format='pes'"),
            base("").replace("formats=['dst']", "formats=['xyz']"),
            base("").replace("min_stitch_length_mm=0.3", "min_stitch_length_mm=20.0"),
            base("").replace("stitches_per_minute=600", "stitches_per_minute=0"),
            base("speed=1"),
            base("needles=16"),
            base("needles=0"),
            base("heads=0"),
            base("heads=51"),
            base("file={start_jumps=51}"),
            base("file={shortest_mm=0.0}"),
        ];
        for s in &bad {
            assert!(MachineCatalog::from_toml_str(s).is_err(), "accepted: {s}");
        }
        let own = MachineCatalog::from_toml_str(&base("file={no_trims=true, shortest_mm=0.5}")).unwrap();
        assert!(own.machines[0].file.no_trims);
        assert_eq!(own.machines[0].shortest_stitch_mm(), 0.5);
        let text = toml::to_string(&own).unwrap();
        assert_eq!(MachineCatalog::from_toml_str(&text).unwrap(), own);
        let unknown_hoop = MachineCatalog::from_toml_str(&base("").replace("small_100x100", "nope")).unwrap();
        assert!(unknown_hoop.validate_hoops(&HoopCatalog::builtin()).is_err());
    }
}
