//! The production worksheet and the approval sheet (roadmap P3,
//! Milestone 5). Both are pages (`page::Page`), so the app can preview
//! them and `pdf` can write them.
//!
//! - Production worksheet: for the person at the machine. The design
//!   picture, the numbers (size, stitches, colors, trims, stops, sew time),
//!   machine, hoop and files, how the design sits in the hoop (a small
//!   diagram and its orientation), the colors in sew order, and the notes.
//! - Approval sheet: for the customer. A large picture, the size, the
//!   colors, the notes, and lines to sign.
//! - Quote sheet (P13 Milestone 1, ADR 0064): for the customer. The
//!   picture, the numbers of the design, the lines of the price, the total,
//!   and lines to sign.

use emb_geom::{BBox, Point, Transform, text, units};
use emb_model::Rgb;

use crate::Segment;
use crate::page::{Flow, Op, Page, Paper, fit_segments, wrap};

pub(crate) const MARGIN: f64 = 15.0;
/// The widest barcode on the worksheet, in mm.
pub const MAX_BARCODE_MM: f64 = 130.0;
pub(crate) const BLACK: Rgb = Rgb(0, 0, 0);
const RULE: Rgb = Rgb(160, 160, 160);
pub(crate) const BOX: Rgb = Rgb(200, 200, 200);
/// The picture background when the design has no fabric color: light
/// gray, so white thread shows.
pub(crate) const PAPER_GRAY: Rgb = Rgb(232, 232, 232);
/// The picture of the approval sheet: at most this many pixels on its
/// longest side, and at most this many pixels for each mm (254 dots for
/// each inch).
const SHEET_PICTURE_PX: f64 = 2400.0;
const SHEET_PICTURE_PX_PER_MM: f64 = 10.0;

/// One color block, in sew order.
#[derive(Debug, Clone, PartialEq)]
pub struct SheetColor {
    pub name: String,
    pub brand: Option<String>,
    pub code: Option<String>,
    pub color: Rgb,
    pub stitches: usize,
    pub length_mm: f64,
    /// The top thread that the color uses, in mm (`emb_model::thread_use`).
    pub thread_mm: f64,
    /// The needle of the color on a multi-needle machine (ADR 0063).
    pub needle: Option<u8>,
    /// The operator changes the thread on the needle before this color.
    pub thread_change: bool,
    /// The part of the design that the color sews, for example "leaves"
    /// (`Thread::part`). Empty: no name.
    pub part: String,
}

impl SheetColor {
    /// The thread as text: the name, and the brand and code if known.
    pub fn thread_text(&self) -> String {
        match (&self.brand, &self.code) {
            (Some(b), Some(k)) => format!("{} ({b} {k})", self.name),
            (None, Some(k)) => format!("{} ({k})", self.name),
            _ => self.name.clone(),
        }
    }
}

/// The thread that goes on a needle before the start (ADR 0063).
#[derive(Debug, Clone, PartialEq)]
pub struct SheetNeedle {
    pub needle: u8,
    /// The thread as text (name, brand and code).
    pub thread: String,
    pub color: Rgb,
    /// The thread is not on the needle now: the operator puts it on.
    pub put_on: bool,
}

/// How the design sits in the hoop: the hoop size, and the design box in
/// output coordinates (origin at the hoop center, Y down, the design
/// rotation applied).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HoopLayout {
    pub width_mm: f64,
    pub height_mm: f64,
    pub design: BBox,
    /// The design rotation in the hoop: 0, 90, 180 or 270 degrees clockwise.
    pub rotation_deg: u16,
    /// The hoop angle on the canvas (ADR 0032): in the hoop the design is
    /// on a slant of this many degrees the other way.
    pub hoop_angle_deg: f64,
}

impl HoopLayout {
    /// The layout of `design` in `hoop`, from its stitches in output
    /// coordinates. `None` for a design with no stitches.
    pub fn new(hoop: &emb_model::HoopPreset, design: &emb_model::Design, s: &emb_model::StitchDesign) -> Option<Self> {
        Some(HoopLayout {
            width_mm: hoop.width_mm,
            height_mm: hoop.height_mm,
            design: s.extents()?,
            rotation_deg: design.rotation.degrees(),
            hoop_angle_deg: design.hoop.angle_deg,
        })
    }

    /// The shape of the hoop as the operator puts it on the machine.
    pub fn hoop_text(&self) -> String {
        let units = units::current();
        let (w, h) = (units.fmt_dec(self.width_mm, 0), units.fmt_dec(self.height_mm, 0));
        match self.width_mm - self.height_mm {
            d if d > 0.5 => text::fill(
                "Landscape: {} from left to right, {} from the back to the front",
                &[&w, &h],
            ),
            d if d < -0.5 => text::fill(
                "Portrait: {} from left to right, {} from the back to the front",
                &[&w, &h],
            ),
            _ => text::fill(
                "Square: {} from left to right, {} from the back to the front",
                &[&w, &h],
            ),
        }
    }

    /// Where the top of the design points, and where its center is.
    pub fn design_text(&self) -> String {
        // A hoop angle of a quarter turn (a turned hooping) adds to the
        // design rotation; other angles are a slant.
        let a = self.hoop_angle_deg;
        let total = (f64::from(self.rotation_deg) - a).rem_euclid(360.0);
        let quarter = (total / 90.0).round();
        let (turn_deg, a) = if (total - quarter * 90.0).abs() < 0.05 {
            ((quarter as i32 * 90).rem_euclid(360), 0.0)
        } else {
            (self.rotation_deg as i32, a)
        };
        let turn = match turn_deg {
            90 => text::tr("Turned 90° clockwise: the top of the design is at the right side of the hoop"),
            180 => text::tr("Upside down: the top of the design is at the bottom of the hoop"),
            270 => text::tr("Turned 90° counterclockwise: the top of the design is at the left side of the hoop"),
            _ => text::tr("Upright: the top of the design is at the top of the hoop"),
        };
        let c = self.design.center();
        // `plus` and `minus` are texts with the distance in place of `{}`.
        let side = |v: f64, plus: &str, minus: &str| {
            if v.abs() < 0.5 {
                None
            } else {
                Some(text::place(
                    if v > 0.0 { plus } else { minus },
                    &[&units::current().fmt_dec(v.abs(), 0)],
                ))
            }
        };
        let off: Vec<String> = [
            side(c.x, text::tr("{} right"), text::tr("{} left")),
            side(c.y, text::tr("{} down"), text::tr("{} up")),
        ]
        .into_iter()
        .flatten()
        .collect();
        let center = match off.as_slice() {
            [] => text::tr("The design is at the hoop center.").to_string(),
            [one] => text::fill("The design center is {} from the hoop center.", &[one]),
            [x, y, ..] => text::fill("The design center is {} and {} from the hoop center.", &[x, y]),
        };
        let deg = format!("{:.1}", a.abs());
        let slant = if a.abs() < 0.05 {
            String::new()
        } else if a > 0.0 {
            text::fill(
                " The design is on a slant: turned {}° counterclockwise in the hoop.",
                &[&deg],
            )
        } else {
            text::fill(" The design is on a slant: turned {}° clockwise in the hoop.", &[&deg])
        };
        format!("{turn}. {center}{slant}")
    }

    /// The unit vector from the design center toward the top of the design.
    fn up(&self) -> Point {
        let up = match self.rotation_deg {
            90 => Point::new(1.0, 0.0),
            180 => Point::new(0.0, 1.0),
            270 => Point::new(-1.0, 0.0),
            _ => Point::new(0.0, -1.0),
        };
        emb_geom::Transform::rotate_deg(-self.hoop_angle_deg).apply(up)
    }
}

/// Width of the hoop diagram on the worksheet, in mm.
const HOOP_DIAGRAM_MM: f64 = 46.0;

/// The height of [`hoop_diagram`], in mm.
fn hoop_diagram_height(l: &HoopLayout) -> f64 {
    5.0 + l.height_mm * HOOP_DIAGRAM_MM / l.width_mm.max(l.height_mm).max(1.0)
}

/// The hoop with the design box in it, at `x, y` (top left), with "Back of
/// machine" above it and an arrow to the top of the design. Returns the y under it.
fn hoop_diagram(p: &mut Page, l: &HoopLayout, x: f64, y: f64) -> f64 {
    let s = HOOP_DIAGRAM_MM / l.width_mm.max(l.height_mm).max(1.0);
    let (w, h) = (l.width_mm * s, l.height_mm * s);
    let label = text::tr("Back of machine");
    let lw = crate::page::text_width_mm(label, 8.0);
    p.gray_text(x + (w - lw) / 2.0, y + 3.0, 8.0, label);
    let top = y + 5.0;
    let c = Point::new(x + w / 2.0, top + h / 2.0);
    p.ops.push(Op::Rect {
        rect: BBox::new(Point::new(x, top), Point::new(x + w, top + h)),
        fill: None,
        stroke: Some((0.4, BLACK)),
    });
    // The hoop center.
    for d in [Point::new(1.5, 0.0), Point::new(0.0, 1.5)] {
        p.line(c - d, c + d, 0.15, RULE);
    }
    let to_page = |q: Point| c + q * s;
    let b = BBox::new(to_page(l.design.min), to_page(l.design.max));
    p.ops.push(Op::Rect {
        rect: b,
        fill: Some(Rgb(215, 225, 240)),
        stroke: Some((0.25, Rgb(60, 90, 150))),
    });
    // An arrow from the design center toward its top.
    let up = l.up();
    let reach = (0.4 * if up.x == 0.0 { b.height() } else { b.width() }).max(2.5);
    let (from, tip) = (b.center() - up * (reach * 0.5), b.center() + up * (reach * 0.5));
    let side = Point::new(-up.y, up.x);
    let blue = Rgb(30, 60, 140);
    p.line(from, tip, 0.35, blue);
    p.line(tip, tip - up * 1.4 + side * 1.0, 0.35, blue);
    p.line(tip, tip - up * 1.4 - side * 1.0, 0.35, blue);
    top + h + 3.0
}

/// What the sheets show. The caller fills it from the design and its stitch plan.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SheetData {
    pub name: String,
    pub notes: String,
    /// The date to print, as text.
    pub date: String,
    pub machine: Option<String>,
    pub hoop: Option<String>,
    /// How the design sits in the hoop (none for an open field).
    pub hoop_layout: Option<HoopLayout>,
    pub colorway: Option<String>,
    /// File names that go with the design (machine file, project file).
    pub files: Vec<String>,
    pub size: Option<(f64, f64)>,
    pub stitches: usize,
    pub trims: usize,
    pub stops: usize,
    pub minutes: Option<f64>,
    pub colors: Vec<SheetColor>,
    /// The top and bobbin thread of the design, in mm.
    pub top_mm: f64,
    pub bobbin_mm: f64,
    /// The stitches in design mm.
    pub segments: Vec<Segment>,
    pub background: Option<Rgb>,
    /// The picture of the fabric behind the design (P29), in the
    /// coordinates of `segments`.
    pub cloth: Option<crate::cloth::ClothMap>,
    /// The fabric name, and the backing and topping for it.
    pub fabric: Option<String>,
    pub backing: Option<String>,
    pub topping: Option<String>,
    /// What the operator does at each stop, in sew order.
    pub stop_notes: Vec<String>,
    /// Appliqué fabric under the stitches: rings (holes inside) in the
    /// coordinates of `segments`, and the color.
    pub fabric_areas: Vec<(Vec<Vec<Point>>, Rgb)>,
    /// The pieces of the pattern sheet (ADR 0306), when it goes with the
    /// worksheet: their numbers are on the picture and in a list. Else empty.
    pub fabric_pieces: Vec<crate::pattern_sheet::PatternPiece>,
    /// A barcode at the top right of the production worksheet, and its
    /// text (the file name, so a shop system can find the design).
    pub barcode: Option<(crate::barcode::BarcodeKind, String)>,
    /// The company, the sections that print and so on (ADR 0271).
    pub report: crate::report::Report,
    /// Rhinestones (P9): the center, radius and color of each stone in
    /// the coordinates of `segments`, and the number of each kind of stone
    /// (its name and color).
    pub stones: SheetStones,
    pub stone_counts: StoneCounts,
    /// The cords (P31, ADR 0326): each kind with its length. They are not
    /// in the colors.
    pub cords: Vec<SheetCord>,
    /// The order of the processes of a design with more than one
    /// (embroidery and rhinestones), as steps.
    pub process_steps: Vec<String>,
    /// A multi-needle machine (ADR 0063): the thread for each needle at the
    /// start, the needles in sew order as text, and what the operator does
    /// at each thread change.
    pub needles: Vec<SheetNeedle>,
    pub needle_sequence: String,
    pub thread_changes: Vec<String>,
    /// The order of the design (P13 Milestone 2): the sheets show its rows
    /// and notes, and the barcode has its number.
    pub order: Option<emb_model::order::OrderInfo>,
    /// Where the work on the design is, for the worksheet.
    pub status: Option<emb_model::order::DesignStatus>,
    /// The tags of the design, for the CSV.
    pub tags: Vec<String>,
    /// The price of the order as text, for the approval sheet (the quote,
    /// ADR 0064). `None`: no price is set.
    pub price: Option<String>,
    /// The threads to buy for the order (ADR 0066), one line each.
    pub to_buy: Vec<String>,
    /// The picture of the design for the approval sheet and the quote (the
    /// surface of the stitches, ADR 0130) and the area of `segments` that
    /// it shows. `None`: the sheets draw the stitches as lines.
    pub picture: Option<(std::sync::Arc<crate::raster::Picture>, BBox)>,
}

impl SheetData {
    /// What is not thread in `design`: the appliqué fabric, the cords and
    /// the rhinestones.
    pub fn set_not_thread(&mut self, design: &emb_model::Design) {
        self.fabric_areas = fabric_areas(design);
        self.fabric_areas.extend(cord_areas(design));
        self.cords = cords_of(design);
        (self.stones, self.stone_counts) = stones_of(design);
    }

    /// The cords of the design `hoopings`, for each hooping by itself: a
    /// cord over a cut is a piece in each of them.
    pub fn set_cords_of_hoopings(&mut self, hoopings: &[emb_model::hooping::HoopingOut]) {
        if hoopings.len() < 2 {
            return;
        }
        let of = |(i, h): (usize, &emb_model::hooping::HoopingOut)| {
            let cords = cords_of(&h.design).into_iter();
            cords.map(move |c| SheetCord {
                hooping: Some(i + 1),
                ..c
            })
        };
        self.cords = hoopings.iter().enumerate().flat_map(of).collect();
    }

    /// The text of the barcode: the order number, else `file_name` (so a
    /// shop system finds the order or the design).
    pub fn barcode_text(&self, file_name: &str) -> String {
        match self.order.as_ref().map(|o| o.number.trim()).filter(|n| !n.is_empty()) {
            Some(n) => n.to_string(),
            None => file_name.to_string(),
        }
    }

    /// The color and the picture of the fabric behind `design`.
    pub fn set_background(&mut self, design: &emb_model::Design) {
        self.background = design.background;
        self.cloth = crate::cloth::ClothMap::behind(design);
    }

    /// Makes the picture of the approval sheet and the quote from the laid
    /// stitches `e` (in the coordinates of `segments`) in the light of
    /// `look` (ADR 0130): the threads and their shadows on a clear
    /// background, so they lie on the color of the box (the fabric color of
    /// the design) with no edge.
    pub fn set_picture(&mut self, e: &crate::picture::Embroidery, look: &crate::raster::Look) {
        let stitches = self
            .segments
            .iter()
            .filter(|s| s.kind == crate::SegmentKind::Stitch)
            .flat_map(|s| [s.a, s.b]);
        let stones = self.stones.iter().flat_map(|s| {
            [
                s.center - Point::new(s.radius, s.radius),
                s.center + Point::new(s.radius, s.radius),
            ]
        });
        let Some(b) = BBox::from_points(stitches.chain(stones)).map(|b| b.expand(1.0)) else {
            return;
        };
        let ppm = (SHEET_PICTURE_PX / b.width().max(b.height())).min(SHEET_PICTURE_PX_PER_MM);
        let pic = e.picture(b, ppm, look, None, crate::picture::FULL_DETAIL, &|_| true);
        self.picture = Some((std::sync::Arc::new(pic), b));
    }

    /// The design notes, and the notes of the order after them.
    pub fn notes_text(&self) -> String {
        match self.order.as_ref().map(|o| o.notes.trim()).filter(|n| !n.is_empty()) {
            Some(n) if self.notes.trim().is_empty() => text::fill("Order: {}", &[&n]),
            Some(n) => format!("{}\n{}", self.notes.trim_end(), text::fill("Order: {}", &[&n])),
            None => self.notes.clone(),
        }
    }

    /// The rows of the order (none with no order), with their labels in
    /// the language of the sheet; not the row `skip` (an English label).
    fn order_rows(&self, skip: Option<&str>) -> Vec<(&'static str, String)> {
        let rows = self.order.as_ref().map(|o| o.rows()).unwrap_or_default();
        rows.into_iter()
            .filter(|(k, _)| Some(*k) != skip)
            .map(|(k, v)| (text::tr(k), v))
            .collect()
    }

    /// The numbers, colors and stitches of a stitch list. The caller adds
    /// the machine, hoop, sew time, notes, date and files.
    pub fn from_stitches(name: &str, s: &emb_model::StitchDesign) -> SheetData {
        use emb_model::StitchKind;
        let thread = |i: usize| s.threads.get(i);
        let color_at = |i: usize| SheetColor {
            name: thread(i).map_or_else(|| text::fill("Thread {}", &[&(i + 1)]), |t| t.name.clone()),
            brand: thread(i).and_then(|t| t.brand.clone()),
            code: thread(i).and_then(|t| t.code.clone()),
            color: thread(i).map_or(crate::FALLBACK_COLOR, |t| t.color),
            stitches: 0,
            length_mm: 0.0,
            thread_mm: 0.0,
            needle: None,
            thread_change: false,
            part: thread(i).map(|t| t.part.trim().to_string()).unwrap_or_default(),
        };
        let mut colors = vec![color_at(0)];
        let (mut trims, mut stops) = (0, 0);
        let mut prev: Option<(StitchKind, Point)> = None;
        for r in &s.records {
            let last = colors.len() - 1;
            match r.kind {
                StitchKind::Stitch => {
                    colors[last].stitches += 1;
                    if let Some((StitchKind::Stitch, p)) = prev {
                        colors[last].length_mm += p.distance(r.pos);
                    }
                }
                StitchKind::Trim => trims += 1,
                StitchKind::Stop => stops += 1,
                StitchKind::Slow | StitchKind::Fast => {}
                StitchKind::ColorChange => colors.push(color_at(colors.len())),
                StitchKind::Jump | StitchKind::FrameOut | StitchKind::End => {}
            }
            prev = Some((r.kind, r.pos));
        }
        let stitches = s.stitch_count();
        let mut d = SheetData {
            name: name.to_string(),
            size: s.extents().map(|b| (b.width(), b.height())),
            stitches,
            trims,
            stops,
            colors: if stitches > 0 { colors } else { Vec::new() },
            segments: crate::segments(s),
            ..SheetData::default()
        };
        d.set_thread_use(s, emb_model::thread_use::DEFAULT_THICKNESS_MM);
        d
    }

    /// The needles of a multi-needle machine (ADR 0063): the needle of each
    /// color, the threads at the start, the sequence and the thread
    /// changes. Each thread change is a stop.
    pub fn set_needles(&mut self, plan: &emb_model::NeedlePlan) {
        for (i, c) in self.colors.iter_mut().enumerate() {
            c.needle = plan.blocks.get(i).copied();
            c.thread_change = plan.changes.contains(&i);
        }
        self.needles = plan
            .start
            .iter()
            .enumerate()
            .filter_map(|(k, b)| {
                let c = self.colors.get((*b)?)?;
                let needle = k as u8 + 1;
                Some(SheetNeedle {
                    needle,
                    thread: c.thread_text(),
                    color: c.color,
                    put_on: plan.loads.contains(&needle),
                })
            })
            .collect();
        self.needle_sequence = plan.sequence_text();
        self.thread_changes = plan
            .changes
            .iter()
            .filter_map(|&b| {
                let c = self.colors.get(b)?;
                Some(text::fill(
                    "Color {}: the machine stops. Put {} on needle {}.",
                    &[&(b + 1), &c.thread_text(), &(c.needle?)],
                ))
            })
            .collect();
        self.stops += plan.changes.len();
    }

    /// The thread use of the stitches `s` on a fabric `thickness_mm` thick
    /// (the caller knows the fabric of the design).
    pub fn set_thread_use(&mut self, s: &emb_model::StitchDesign, sewing: impl Into<emb_model::thread_use::Sewing>) {
        let u = emb_model::thread_use::thread_use(s, sewing);
        for (c, t) in self.colors.iter_mut().zip(&u.colors) {
            c.thread_mm = t.top_mm;
        }
        self.top_mm = u.top_mm;
        self.bobbin_mm = u.bobbin_mm;
    }
}

/// A stone on a sheet or in a picture, in output coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct SheetStone {
    pub center: Point,
    /// The radius of the circle that covers it.
    pub radius: f64,
    pub color: Rgb,
    /// The outline of a stone that is not round.
    pub outline: Option<Vec<Point>>,
    /// The most distance from a place in such a stone to its outline.
    pub half: Option<f64>,
}

impl SheetStone {
    /// Its outline; a round stone has `n` points.
    pub fn ring(&self, n: u32) -> Vec<Point> {
        match &self.outline {
            Some(o) => o.clone(),
            None => disk(self.center, self.radius, n),
        }
    }
}

fn disk(c: Point, r: f64, n: u32) -> Vec<Point> {
    (0..n)
        .map(|i| {
            let a = emb_geom::math::to_radians(360.0 / f64::from(n) * f64::from(i));
            Point::new(c.x + r * emb_geom::math::cos(a), c.y + r * emb_geom::math::sin(a))
        })
        .collect()
}

/// The stones on a sheet.
pub type SheetStones = Vec<SheetStone>;
/// The number of each kind of stone: its name and color.
pub type StoneCounts = Vec<(String, Rgb, usize)>;

/// The order of work of a design with rhinestones (P9 Milestone 5): sew,
/// make the template, put the stones on, press. `name` is the file name of
/// the output (the template files are `<name> template.*`). Empty for a
/// design with no stones.
pub fn process_steps(design: &emb_model::Design, name: &str) -> Vec<String> {
    let stones = design.stones();
    if stones.is_empty() {
        return Vec::new();
    }
    let marks = design.sewn_mark_centers().is_some();
    let mut s = vec![if design.objects().iter().any(|o| o.kind.sews()) {
        if marks {
            text::tr("Sew the embroidery (the machine file). The last color sews four crosses: the template marks.")
                .to_string()
        } else {
            text::tr("Sew the embroidery (the machine file).").to_string()
        }
    } else {
        text::tr("The design has no embroidery: only rhinestones.").to_string()
    }];
    s.push(text::fill("Cut the template ({} template.svg) from template material. Brush the {} stones into it, the largest size first.", &[&name, &stones.len()]));
    if marks {
        s.push(
            text::tr(
                "Pick up the stones with transfer tape. Mark the four crosses of the template on the tape with a pen.",
            )
            .into(),
        );
        s.push(text::tr("Put the tape on the fabric with its crosses on the sewn crosses.").into());
    } else {
        s.push(text::tr("Pick up the stones with transfer tape. Put the tape on the fabric where the picture shows the stones (no sewn marks: add them with Specialty > Template marks).").into());
    }
    s.push(text::tr("Press with a heat press (the time and temperature that the maker of the stones gives).").into());
    if marks {
        s.push(text::tr("Pull out the threads of the template marks.").into());
    }
    s
}

/// The stones of a design (`Design::stones`) in output coordinates (as
/// [`fabric_areas`]), and the number of each kind of stone.
pub fn stones_of(design: &emb_model::Design) -> (SheetStones, StoneCounts) {
    let to_out = design.output_transform();
    let stones = design.stones();
    // The depth of an outline is the same for all stones of a kind.
    let mut depths: Vec<([u64; 2], emb_model::StoneShape, f64)> = Vec::new();
    let mut half = |s: &emb_model::Stone, o: &[Point]| {
        let (size, shape) = ([s.width_mm, s.length_mm].map(f64::to_bits), s.shape);
        if let Some(d) = depths.iter().find(|d| (d.0, d.1) == (size, shape)) {
            return d.2;
        }
        let d = emb_model::stone_shape::depth(o);
        depths.push((size, shape, d));
        d
    };
    let placed = (stones.iter())
        .map(|s| {
            let center = to_out.apply(s.at);
            let outline = (!s.stone.shape.is_round())
                .then(|| s.outline().into_iter().map(|p| to_out.apply(p)).collect::<Vec<_>>());
            SheetStone {
                center,
                radius: s.radius,
                color: s.color,
                half: outline.as_deref().map(|o| half(&s.stone, o)),
                outline,
            }
        })
        .collect();
    let mut counts: StoneCounts = Vec::new();
    for s in &stones {
        let label = s.stone.label();
        match counts.iter_mut().find(|(l, c, _)| *l == label && *c == s.color) {
            Some((_, _, n)) => *n += 1,
            None => counts.push((label, s.color, 1)),
        }
    }
    (placed, counts)
}

/// The cords of a design (P31, ADR 0326) as areas in output coordinates.
pub fn cord_areas(design: &emb_model::Design) -> Vec<(Vec<Vec<Point>>, Rgb)> {
    let to_out = design.output_transform();
    let area = |c: &emb_model::PlacedCord| {
        // Lines that cross each other make one area.
        emb_geom::region::offset_lines(&c.lines, c.cord.width_mm / 2.0, emb_geom::region::Join::Round)
            .iter()
            .map(|r| {
                let rings = std::iter::once(&r.outer).chain(&r.holes);
                let rings = rings.map(|l| l.iter().map(|p| to_out.apply(*p)).collect());
                (rings.collect(), c.cord.color)
            })
            .collect::<Vec<_>>()
    };
    design.cords().iter().flat_map(area).collect()
}

/// One kind of cord on the worksheet.
#[derive(Debug, Clone, PartialEq)]
pub struct SheetCord {
    pub cord: emb_model::Cord,
    /// The number of lines with it, and their length together, mm.
    pub lines: usize,
    pub length_mm: f64,
    /// The hooping that it is laid in, from 1 (a design in more than one
    /// hooping: a cord over the cut is a piece in each).
    pub hooping: Option<usize>,
}

/// The cords of a design, one line for each kind (its name, width and
/// color).
pub fn cords_of(design: &emb_model::Design) -> Vec<SheetCord> {
    let mut out: Vec<SheetCord> = Vec::new();
    for c in design.cords() {
        let (n, mm) = (c.lines.len(), c.length_mm());
        let same = |s: &&mut SheetCord| {
            (&s.cord.name, s.cord.width_mm, s.cord.color) == (&c.cord.name, c.cord.width_mm, c.cord.color)
        };
        match out.iter_mut().find(same) {
            Some(s) => {
                s.lines += n;
                s.length_mm += mm;
            }
            None => out.push(SheetCord {
                cord: c.cord,
                lines: n,
                length_mm: mm,
                hooping: None,
            }),
        }
    }
    out
}

/// The areas of the design picture: the appliqué fabric, the cords, and
/// each stone as a disk in its color (output coordinates).
pub fn picture_areas(design: &emb_model::Design) -> Vec<(Vec<Vec<Point>>, Rgb)> {
    let mut out = areas_under_stitches(design);
    out.extend(cord_areas(design));
    out
}

/// As [`picture_areas`] with no cords, for a picture that draws the cords
/// between the stitches (`strand::segments_with_cords`).
pub fn areas_under_stitches(design: &emb_model::Design) -> Vec<(Vec<Vec<Point>>, Rgb)> {
    let mut out = fabric_areas(design);
    for s in stones_of(design).0 {
        out.push((vec![s.ring(16)], s.color));
    }
    out
}

/// The appliqué fabric of a design as areas in output coordinates (origin
/// at the hoop center, the design rotation applied), as the stitch plan.
pub fn fabric_areas(design: &emb_model::Design) -> Vec<(Vec<Vec<Point>>, Rgb)> {
    let to_out = design.output_transform();
    design
        .objects()
        .iter()
        .filter_map(|o| o.kind.applique_pieces())
        .flat_map(|(pieces, params)| {
            // Each piece in its color, the bottom layer first.
            let mut pieces = pieces.into_owned();
            pieces.sort_by_key(|pc| pc.layer);
            pieces.into_iter().map(move |pc| {
                let rings = std::iter::once(&pc.outer)
                    .chain(pc.holes.iter())
                    .flat_map(|path| path.flatten(0.1))
                    .map(|pl| pl.points.iter().map(|q| to_out.apply(*q)).collect())
                    .collect();
                (rings, design.piece_color(&pc, params))
            })
        })
        .collect()
}

fn time_text(minutes: f64) -> String {
    let secs = (minutes * 60.0).round() as i64;
    if secs >= 3600 {
        format!("{}:{:02}:{:02}", secs / 3600, secs % 3600 / 60, secs % 60)
    } else {
        format!("{}:{:02}", secs / 60, secs % 60)
    }
}

fn size_text(size: Option<(f64, f64)>) -> String {
    size.map(|(w, h)| units::current().fmt_size_both(w, h, 1, 2))
        .unwrap_or_else(|| "—".into())
}

/// The header of a page: name, kind of sheet and date, and a rule.
pub(crate) fn header(p: &mut Page, d: &SheetData, kind: &str) -> f64 {
    let width = p.width_mm - 2.0 * MARGIN;
    header_at(p, d, kind, MARGIN, width)
}

/// The header of the first page of a sheet: the company over it, if the
/// report settings have one. The name has `width` mm.
pub(crate) fn first_header(p: &mut Page, d: &SheetData, kind: &str, width: f64) -> f64 {
    let room = p.width_mm - 2.0 * MARGIN;
    let top = match d.report.letterhead(p, MARGIN, MARGIN - 3.0, room) {
        h if h > 0.0 => MARGIN + h + 1.0,
        _ => MARGIN,
    };
    header_at(p, d, kind, top, width)
}

/// The height of a header.
const HEADER_MM: f64 = 22.0;

fn header_at(p: &mut Page, d: &SheetData, kind: &str, top: f64, width: f64) -> f64 {
    p.text(MARGIN, top + 7.0, 18.0, true, crate::page::cut(&d.name, 18.0, width));
    p.gray_text(MARGIN, top + 13.0, 10.0, format!("{kind} · {}", d.date));
    let y = top + 16.0;
    p.line(Point::new(MARGIN, y), Point::new(p.width_mm - MARGIN, y), 0.3, RULE);
    y + 6.0
}

/// The picture in a box, with the size under it. Returns the box bottom.
/// With `look`, the picture of the design (`SheetData::picture`) if there
/// is one, else the stitches as lines (the worksheet: for the operator).
fn picture(p: &mut Page, d: &SheetData, area: BBox, look: bool) -> f64 {
    p.ops.push(Op::Rect {
        rect: area,
        fill: Some(d.background.unwrap_or(PAPER_GRAY)),
        stroke: Some((0.2, BOX)),
    });
    let inner = BBox::new(area.min + Point::new(4.0, 4.0), area.max - Point::new(4.0, 4.0));
    if look && let Some((pic, b)) = &d.picture {
        let scale = (inner.width() / b.width().max(1e-6))
            .min(inner.height() / b.height().max(1e-6))
            .min(1.0);
        let size = Point::new(b.width() * scale, b.height() * scale);
        let min = inner.center() - Point::new(size.x / 2.0, size.y / 2.0);
        if let Some(cloth) = &d.cloth {
            let to_design = Transform::translate(-min.x, -min.y)
                .then(Transform::scale(1.0 / scale, 1.0 / scale))
                .then(Transform::translate(b.min.x, b.min.y));
            p.ops.push(Op::Image {
                rect: area,
                picture: std::sync::Arc::new(cloth.picture(area, SHEET_PICTURE_PX_PER_MM, &to_design)),
            });
        }
        p.ops.push(Op::Image {
            rect: BBox::new(min, min + size),
            picture: pic.clone(),
        });
        return size_line(p, d, area, scale);
    }
    let (mut segments, mut fit) = fit_segments(&d.segments, inner);
    // With rhinestones, the picture fits the stitches and the stones.
    if let Some(stones) = d
        .stones
        .iter()
        .map(|s| BBox::from_center_size(s.center, 2.0 * s.radius, 2.0 * s.radius))
        .reduce(BBox::union)
    {
        let all = d
            .segments
            .iter()
            .filter(|s| s.kind == crate::SegmentKind::Stitch)
            .flat_map(|s| [s.a, s.b])
            .fold(stones, |b, q| b.union(BBox::new(q, q)));
        fit = crate::page::Fit::of(all, inner);
        segments = d
            .segments
            .iter()
            .filter(|s| s.kind == crate::SegmentKind::Stitch)
            .map(|s| Segment {
                a: fit.apply(s.a),
                b: fit.apply(s.b),
                ..*s
            })
            .collect();
    }
    let scale = fit.scale;
    for (rings, color) in &d.fabric_areas {
        p.ops.push(Op::Area {
            rings: rings
                .iter()
                .map(|r| r.iter().map(|q| fit.apply(*q)).collect())
                .collect(),
            fill: *color,
        });
    }
    if !segments.is_empty() {
        p.ops.push(Op::Stitches {
            segments,
            width_mm: (0.35 * scale).clamp(0.1, 0.6),
        });
    }
    // Each stone: a gray disk a little larger, so light stones show on a
    // light background, and the stone in its color on it.
    for s in &d.stones {
        let (c, r) = (fit.apply(s.center), s.radius * scale);
        let (large, stone) = match &s.outline {
            None => (disk(c, r + 0.15, 16), disk(c, r, 16)),
            Some(o) => {
                let o: Vec<Point> = o.iter().map(|q| fit.apply(*q)).collect();
                let k = (r + 0.15) / r;
                (o.iter().map(|q| c + (*q - c) * k).collect(), o)
            }
        };
        p.ops.push(Op::Area {
            rings: vec![large],
            fill: Rgb(110, 110, 110),
        });
        p.ops.push(Op::Area {
            rings: vec![stone],
            fill: s.color,
        });
    }
    if !look {
        crate::pattern_sheet::numbers(p, &d.fabric_pieces, |q| fit.apply(q));
    }
    size_line(p, d, area, scale)
}

/// The size of the design and its scale under the box `area`. Returns the
/// y of the line.
fn size_line(p: &mut Page, d: &SheetData, area: BBox, scale: f64) -> f64 {
    let shown = if (scale - 1.0).abs() < 0.005 {
        text::tr("shown at real size").to_string()
    } else {
        text::fill("shown at {} %", &[&format!("{:.0}", scale * 100.0)])
    };
    p.gray_text(
        area.min.x,
        area.max.y + 5.0,
        9.0,
        format!("{} · {shown}", size_text(d.size)),
    );
    area.max.y + 5.0
}

/// The brand and the code of a thread in `width` mm, at `size` points: the
/// code stays whole (the operator needs it), and a long brand ends with
/// "…".
fn brand_and_code(brand: Option<&str>, code: Option<&str>, size: f64, width: f64) -> String {
    let fits = |t: &str| crate::page::text_width_mm(t, size) <= width;
    let full = match (brand, code) {
        (Some(b), Some(k)) => format!("{b} {k}"),
        (Some(b), None) => b.to_string(),
        (None, Some(k)) => k.to_string(),
        (None, None) => return String::new(),
    };
    if fits(&full) {
        return full;
    }
    let chars: Vec<char> = brand.unwrap_or("").chars().collect();
    for n in (1..chars.len()).rev() {
        let short: String = chars[..n].iter().collect();
        let t = match code {
            Some(k) => format!("{}… {k}", short.trim_end()),
            None => format!("{}…", short.trim_end()),
        };
        if fits(&t) {
            return t;
        }
    }
    code.map_or(full.clone(), str::to_string)
}

/// Label and value rows; long values wrap to the page margin. The values
/// start after the longest label (a label can be long in a translation).
/// Returns the y below the last row. Values that are too long for the page
/// end with "…"; `keep` mm under the rows stay free.
fn rows(p: &mut Page, x: f64, mut y: f64, rows: &[(&str, String)], keep: f64) -> f64 {
    let longest = rows
        .iter()
        .map(|(k, _)| crate::page::text_width_mm(k, 9.0))
        .fold(0.0, f64::max);
    let vx = x + (longest + 2.5).max(27.0);
    let chars = ((p.width_mm - MARGIN - vx) / crate::page::text_width_mm("x", 9.5)).floor() as usize;
    let values: Vec<Vec<String>> = rows.iter().map(|(_, v)| wrap(v, chars.max(8))).collect();
    // The most lines of a value, so that all the rows are on the page.
    let left = p.height_mm - MARGIN - y - keep;
    let height = |most: usize| -> f64 {
        values
            .iter()
            .map(|l| 6.0 + 4.6 * (l.len().clamp(1, most) - 1) as f64)
            .sum()
    };
    let longest = values.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let most = (1..=longest).rev().find(|n| height(*n) <= left).unwrap_or(1);
    for ((k, _), mut lines) in rows.iter().zip(values) {
        p.gray_text(x, y, 9.0, k.to_string());
        if lines.len() > most {
            lines.truncate(most);
            if let Some(last) = lines.last_mut() {
                last.push('…');
            }
        }
        for (i, line) in lines.into_iter().enumerate() {
            if i > 0 {
                y += 4.6;
            }
            p.text(vx, y, 9.5, false, line);
        }
        y += 6.0;
    }
    y
}

/// A list with a heading; its lines go on the next page where they have no
/// place. `items`: the lines of each item (the ones after the first are a
/// little to the right).
fn list(f: &mut Flow, title: String, items: impl IntoIterator<Item = Vec<String>>) {
    f.room(5.5);
    let y = f.line(5.5);
    f.page.text(MARGIN, y, 10.0, true, title);
    for lines in items {
        for (k, line) in lines.into_iter().enumerate() {
            let y = f.line(4.8);
            f.page
                .text(MARGIN + if k == 0 { 0.0 } else { 4.0 }, y, 9.5, false, line);
        }
    }
}

/// The notes of the design.
fn notes(f: &mut Flow, notes: &str, chars: usize) {
    if !notes.trim().is_empty() {
        list(
            f,
            text::tr("Notes").into(),
            wrap(notes, chars).into_iter().map(|l| vec![l]),
        );
    }
}

/// The height of [`needle_list`] in mm.
fn needle_list_height(d: &SheetData) -> f64 {
    if d.needles.is_empty() {
        return 0.0;
    }
    let changes = if d.thread_changes.is_empty() {
        0.0
    } else {
        5.5 + 4.8 * d.thread_changes.len() as f64
    };
    8.5 + 5.5 * d.needles.len().div_ceil(2) as f64 + 9.6 + changes
}

/// The needles of a multi-needle machine (ADR 0063): the thread for each
/// needle at the start (two columns), the needle sequence, and the thread
/// changes.
fn needle_list(f: &mut Flow, d: &SheetData) {
    if d.needles.is_empty() {
        return;
    }
    // The needles stay together (15 at most).
    f.room(8.5 + 5.5 * d.needles.len().div_ceil(2) as f64 + 9.6);
    let (p, y) = (&mut f.page, f.y);
    p.text(MARGIN, y, 10.0, true, text::tr("Needles at the start"));
    let mut y = y + 5.5;
    let col_w = (p.width_mm - 2.0 * MARGIN) / 2.0;
    for (i, n) in d.needles.iter().enumerate() {
        let x = MARGIN + col_w * (i % 2) as f64;
        let yy = y + 5.5 * (i / 2) as f64;
        p.text(x, yy, 9.5, true, n.needle.to_string());
        p.ops.push(Op::Rect {
            rect: BBox::new(Point::new(x + 7.0, yy - 3.6), Point::new(x + 14.0, yy + 1.0)),
            fill: Some(n.color),
            stroke: Some((0.15, BLACK)),
        });
        let mut t: String = n.thread.chars().take(46).collect();
        if n.put_on {
            t.push_str(text::tr(" (put on)"));
        }
        p.text(x + 17.0, yy, 9.5, false, t);
    }
    y += 5.5 * d.needles.len().div_ceil(2) as f64 + 1.0;
    p.text(
        MARGIN,
        y,
        9.0,
        false,
        text::fill("Needle sequence: {}", &[&d.needle_sequence]),
    );
    y += 4.8;
    p.gray_text(
        MARGIN,
        y,
        8.5,
        text::tr("Type this sequence on the machine for DST, TAP and EXP files. TBF and U01 files have the needles."),
    );
    f.y = y + 4.8;
    if !d.thread_changes.is_empty() {
        f.y += 1.0;
        list(
            f,
            text::tr("Thread changes (*)").into(),
            d.thread_changes.iter().map(|s| vec![s.chars().take(110).collect()]),
        );
    }
    f.y += 3.0;
}

/// The list of stops with what to do at each.
fn stop_list(f: &mut Flow, stops: &[String]) {
    numbered(f, text::tr("Stops"), stops);
}

/// The pieces of fabric, with the numbers of the pattern sheet.
fn piece_list(f: &mut Flow, pieces: &[crate::pattern_sheet::PatternPiece]) {
    if !pieces.is_empty() {
        let lines = pieces.iter().map(|p| wrap(&p.line(), 100));
        list(f, text::tr("Fabric pieces").into(), lines);
        f.y += 3.0;
    }
}

/// A list with a number before each item.
fn numbered(f: &mut Flow, title: &str, items: &[String]) {
    if !items.is_empty() {
        let lines = items
            .iter()
            .enumerate()
            .map(|(i, s)| wrap(&format!("{}. {s}", i + 1), 100));
        list(f, title.into(), lines);
        f.y += 3.0;
    }
}

/// The threads to buy for the order.
fn buy_list(f: &mut Flow, lines: &[String]) {
    if !lines.is_empty() {
        list(f, text::tr("Threads to buy").into(), lines.iter().map(|l| wrap(l, 100)));
        f.y += 3.0;
    }
}

/// The order of work, when the design has more than one process.
fn step_list(f: &mut Flow, steps: &[String]) {
    numbered(f, text::tr("Order of work"), steps);
}

/// The table of colors and sizes of the order (none with no colors): a row
/// for each garment color with its sum, and a row with the sum of each
/// size. A table that is wider than the page goes on under itself.
fn order_table(f: &mut Flow, d: &SheetData) {
    use crate::page::{cut, text_width_mm};
    let Some(o) = &d.order else { return };
    let rows: Vec<&emb_model::order::ColorCount> = o.color_rows().collect();
    if rows.is_empty() {
        return;
    }
    const NAME: f64 = 48.0;
    const CELL: f64 = 14.0;
    const SIZE: f64 = 9.5;
    let w = f.page.width_mm;
    let per_part = (((w - 2.0 * MARGIN - NAME) / CELL).floor() as usize - 1).max(1);
    let sizes: Vec<&str> = o.sizes.iter().map(|s| s.size.trim()).collect();
    let right = |p: &mut Page, x: f64, y: f64, bold: bool, t: &str| {
        let t = cut(t, SIZE, CELL - 1.5);
        p.text(x - text_width_mm(&t, SIZE), y, SIZE, bold, t);
    };
    let parts: Vec<&[&str]> = if sizes.is_empty() {
        vec![&[]]
    } else {
        sizes.chunks(per_part).collect()
    };
    let n = parts.len();
    for (part, names) in parts.into_iter().enumerate() {
        let first = part * per_part;
        let last = part + 1 == n;
        let x_total = MARGIN + NAME + CELL * (names.len() + 1) as f64;
        let edge = if last { x_total } else { x_total - CELL };
        // The title and the first row stay together.
        f.room(5.5 + 6.0 + 5.0);
        if part == 0 {
            let y = f.line(5.5);
            f.page.text(MARGIN, y, 10.0, true, text::tr("Colors and sizes"));
        }
        let names_row = |f: &mut Flow| {
            let y = f.line(6.0);
            f.page.gray_text(MARGIN, y, 9.0, text::tr("Garment color"));
            for (k, s) in names.iter().enumerate() {
                right(&mut f.page, MARGIN + NAME + CELL * (k + 1) as f64, y, true, s);
            }
            if last {
                right(&mut f.page, x_total, y, true, text::tr("Total"));
            }
            f.page
                .line(Point::new(MARGIN, y + 1.6), Point::new(edge, y + 1.6), 0.2, RULE);
        };
        names_row(f);
        for row in &rows {
            if f.left() < 0.0 {
                // The sizes stand over the rows of each page.
                f.room(0.0);
                names_row(f);
            }
            let y = f.line(5.0);
            f.page
                .text(MARGIN, y, SIZE, false, cut(row.color.trim(), SIZE, NAME - 2.0));
            for k in 0..names.len() {
                let count = row.counts.get(first + k).copied().unwrap_or(0);
                if count > 0 {
                    let x = MARGIN + NAME + CELL * (k + 1) as f64;
                    right(&mut f.page, x, y, false, &count.to_string());
                }
            }
            if last {
                right(&mut f.page, x_total, y, true, &row.total().to_string());
            }
        }
        let y = f.line(7.5);
        f.page
            .line(Point::new(MARGIN, y - 3.8), Point::new(edge, y - 3.8), 0.2, RULE);
        f.page.text(MARGIN, y, SIZE, true, text::tr("Total"));
        let sum = |k: usize| -> u64 {
            rows.iter()
                .map(|r| u64::from(r.counts.get(first + k).copied().unwrap_or(0)))
                .sum()
        };
        for k in 0..names.len() {
            let x = MARGIN + NAME + CELL * (k + 1) as f64;
            right(&mut f.page, x, y, true, &sum(k).to_string());
        }
        if last {
            let all: u64 = rows.iter().map(|r| r.total()).sum();
            right(&mut f.page, x_total, y, true, &all.to_string());
        }
    }
    f.y += 2.0;
}

/// The rhinestones of the design: each kind of stone and its number.
fn stone_list(f: &mut Flow, counts: &[(String, Rgb, usize)]) {
    if counts.is_empty() {
        return;
    }
    let total: usize = counts.iter().map(|c| c.2).sum();
    f.room(5.5);
    let y = f.line(5.5);
    f.page.text(
        MARGIN,
        y,
        10.0,
        true,
        text::fill("Rhinestones ({}, not sewn: use the template)", &[&total]),
    );
    for (label, color, n) in counts {
        let y = f.line(4.8);
        f.page.ops.push(Op::Rect {
            rect: BBox::new(Point::new(MARGIN, y - 3.4), Point::new(MARGIN + 4.0, y + 0.6)),
            fill: Some(*color),
            stroke: Some((0.15, BLACK)),
        });
        f.page.text(MARGIN + 7.0, y, 9.5, false, format!("{label}: {n}"));
    }
    f.y += 3.0;
}

/// The cords to lay: each kind with its color, its width and its length.
fn cord_list(f: &mut Flow, cords: &[SheetCord]) {
    if cords.is_empty() {
        return;
    }
    f.room(5.5);
    let y = f.line(5.5);
    f.page.text(
        MARGIN,
        y,
        10.0,
        true,
        text::tr("Cords (not sewn: lay them at the stops)"),
    );
    for c in cords {
        let y = f.line(4.8);
        f.page.ops.push(Op::Rect {
            rect: BBox::new(Point::new(MARGIN, y - 3.4), Point::new(MARGIN + 4.0, y + 0.6)),
            fill: Some(c.cord.color),
            stroke: Some((0.15, BLACK)),
        });
        let Rgb(r, g, b) = c.cord.color;
        let mut line = text::fill(
            "{} wide, color #{}: {} long, pieces: {}",
            &[
                &units::current().fmt_trim(c.cord.width_mm, 1),
                &format!("{r:02X}{g:02X}{b:02X}"),
                &units::current().fmt_trim(c.length_mm, 0),
                &c.lines,
            ],
        );
        if !c.cord.name.is_empty() {
            line = format!("{}, {line}", c.cord.name);
        }
        if let Some(n) = c.hooping {
            line = format!("{}: {line}", text::fill("Hooping {}", &[&n]));
        }
        f.page.text(
            MARGIN + 7.0,
            y,
            9.5,
            false,
            crate::page::cut(&line, 9.5, f.page.width_mm - 2.0 * MARGIN - 7.0),
        );
    }
    f.y += 3.0;
}

/// The production worksheet: one page, and more pages if the color table
/// is long.
pub fn production(d: &SheetData, paper: Paper) -> Vec<Page> {
    let shown = crate::report::shown(d);
    let d: &SheetData = &shown;
    let thread_use = d.report.settings.shows(crate::report::Section::ThreadUse);
    let mut pages = Vec::new();
    let mut p = Page::new(paper);
    let w = p.width_mm;
    let code = d.barcode.as_ref().and_then(|(kind, text)| {
        let width = crate::barcode::width_mm(*kind, text, 70.0).filter(|w| *w <= MAX_BARCODE_MM)?;
        Some((*kind, text, width))
    });
    let room = w - 2.0 * MARGIN - code.as_ref().map_or(0.0, |c| c.2 + 3.0);
    let top = first_header(&mut p, d, text::tr("Production worksheet"), room);
    if let Some((kind, text, _)) = code {
        crate::barcode::draw(&mut p, kind, text, w - MARGIN, top - HEADER_MM, 9.0, 70.0);
    }
    // The picture is smaller under a company, so the page holds as much.
    let pic_h = 110.0 - (top - HEADER_MM - MARGIN);
    let pic = BBox::new(Point::new(MARGIN, top), Point::new(MARGIN + 100.0, top + pic_h));
    picture(&mut p, d, pic, false);

    let mut info: Vec<(&str, String)> = Vec::new();
    if let Some(s) = d.status {
        info.push((text::tr("Status"), text::tr(s.label()).to_string()));
    }
    info.extend(d.order_rows(None));
    info.extend([
        (
            text::tr("Size"),
            d.size
                .map(|(a, b)| units::current().fmt_size(a, b, 1))
                .unwrap_or_else(|| "—".into()),
        ),
        (text::tr("Stitches"), d.stitches.to_string()),
        (text::tr("Colors"), d.colors.len().to_string()),
        (text::tr("Color changes"), d.colors.len().saturating_sub(1).to_string()),
        (text::tr("Trims"), d.trims.to_string()),
    ]);
    if d.stops > 0 {
        info.push((text::tr("Stops"), d.stops.to_string()));
    }
    info.push((
        text::tr("Sew time"),
        d.minutes
            .map(|m| text::fill("about {}", &[&(time_text(m))]))
            .unwrap_or_else(|| "—".into()),
    ));
    info.push((text::tr("Machine"), d.machine.clone().unwrap_or_else(|| "—".into())));
    info.push((
        text::tr("Hoop"),
        d.hoop.clone().unwrap_or_else(|| text::tr("Open field").into()),
    ));
    if let Some(l) = &d.hoop_layout {
        info.push((text::tr("Hooping"), l.hoop_text()));
        info.push((text::tr("Orientation"), l.design_text()));
    }
    if let Some(c) = &d.colorway {
        info.push((text::tr("Colorway"), c.clone()));
    }
    for (k, v) in [
        (text::tr("Fabric"), &d.fabric),
        (text::tr("Backing"), &d.backing),
        (text::tr("Topping"), &d.topping),
    ] {
        if let Some(v) = v.as_ref().filter(|v| !v.trim().is_empty()) {
            info.push((k, v.clone()));
        }
    }
    let x = MARGIN + 107.0;
    let mut y = {
        let files = d.files.len() as f64;
        rows(
            &mut p,
            x,
            top + 4.0,
            &info,
            if files > 0.0 { 5.0 + 4.5 * files } else { 0.0 },
        )
    };
    if !d.files.is_empty() {
        p.gray_text(x, y, 9.0, text::tr("Files"));
        y += 5.0;
        for f in &d.files {
            p.text(x, y, 8.5, false, f.clone());
            y += 4.5;
        }
    }
    if let Some(l) = &d.hoop_layout {
        if y + 1.0 + hoop_diagram_height(l) <= p.height_mm - MARGIN {
            y = hoop_diagram(&mut p, l, x, y + 1.0);
        } else {
            // A long order leaves no room there: it goes under the picture.
            y = y.max(hoop_diagram(&mut p, l, MARGIN, top + pic_h + 8.0));
        }
    }

    // Colors in sew order. A multi-needle machine gets a needle column.
    let with_needles = d.colors.iter().any(|c| c.needle.is_some());
    let shift = if with_needles { 13.0 } else { 0.0 };
    let col = [
        MARGIN,
        MARGIN + 9.0 + shift,
        MARGIN + 22.0 + shift,
        MARGIN + 86.0 + shift * 0.6,
        MARGIN + 132.0 + shift * 0.4,
        MARGIN + 158.0 + shift * 0.2,
    ];
    let name_chars = if with_needles { 28 } else { 34 };
    let needle_x = MARGIN + 9.0;
    let table_head = |p: &mut Page, y: f64| {
        let last = if thread_use { text::tr("Top thread") } else { "" };
        for (x, t) in col.iter().zip([
            "#",
            text::tr("Color"),
            text::tr("Thread"),
            text::tr("Brand and code"),
            text::tr("Stitches"),
            last,
        ]) {
            p.text(*x, y, 9.0, true, t);
        }
        if with_needles {
            p.text(needle_x, y, 9.0, true, text::tr("Needle"));
        }
        p.line(Point::new(MARGIN, y + 1.8), Point::new(w - MARGIN, y + 1.8), 0.2, RULE);
        y + 7.0
    };
    // Below the picture, and below the info and files if they are longer.
    let bottom = p.height_mm - MARGIN - 8.0;
    let under = (top + pic_h + 16.0).max(y + 6.0);
    let mut y = if under + 7.0 > bottom {
        // A long order has all of the first page.
        pages.push(std::mem::replace(&mut p, Page::new(paper)));
        let t = header(&mut p, d, text::tr("Production worksheet (continued)"));
        table_head(&mut p, t + 4.0)
    } else {
        table_head(&mut p, under)
    };
    for (i, c) in d.colors.iter().enumerate() {
        let part_h = if c.part.is_empty() { 0.0 } else { 4.2 };
        if y + part_h > bottom {
            pages.push(std::mem::replace(&mut p, Page::new(paper)));
            let t = header(&mut p, d, text::tr("Production worksheet (continued)"));
            y = table_head(&mut p, t + 4.0);
        }
        p.text(col[0], y, 9.5, false, (i + 1).to_string());
        if let Some(n) = c.needle {
            // A thread change: the operator changes the thread on the needle.
            let t = if c.thread_change {
                format!("{n} *")
            } else {
                n.to_string()
            };
            p.text(needle_x + 2.0, y, 9.5, c.thread_change, t);
        }
        p.ops.push(Op::Rect {
            rect: BBox::new(Point::new(col[1], y - 3.6), Point::new(col[1] + 9.0, y + 1.0)),
            fill: Some(c.color),
            stroke: Some((0.15, BLACK)),
        });
        let name: String = c.name.chars().take(name_chars).collect();
        let name = crate::page::cut(&name, 9.5, col[3] - col[2] - 1.0);
        p.text(col[2], y, 9.5, false, name);
        let brand = brand_and_code(c.brand.as_deref(), c.code.as_deref(), 9.5, col[4] - col[3] - 1.5);
        p.text(col[3], y, 9.5, false, brand);
        p.text(col[4], y, 9.5, false, c.stitches.to_string());
        if thread_use {
            p.text(col[5], y, 9.5, false, emb_model::thread_use::length_text(c.thread_mm));
        }
        if !c.part.is_empty() {
            // The part of the design that it sews, in its own line.
            let part = crate::page::cut(&c.part, 8.5, w - MARGIN - col[2]);
            p.gray_text(col[2], y + 4.0, 8.5, part);
            y += part_h;
        }
        y += 6.5;
    }
    if !d.colors.is_empty() && thread_use {
        let len = emb_model::thread_use::length_text;
        let text = text::fill(
            "Thread (an estimate): top thread {}, bobbin thread {}",
            &[&(len(d.top_mm)), &(len(d.bobbin_mm))],
        );
        p.text(col[2], y, 9.0, false, text);
        y += 6.0;
    }
    let mut y = y + 4.0;
    let notes_text = d.notes_text();
    let notes_h = if notes_text.trim().is_empty() { 0.0 } else { 20.0 };
    let stops_h = if d.stop_notes.is_empty() {
        0.0
    } else {
        8.5 + 4.8 * d.stop_notes.len() as f64
    } + if d.to_buy.is_empty() {
        0.0
    } else {
        8.5 + 4.8 * d.to_buy.len() as f64
    };
    let needles_h = needle_list_height(d);
    let stones_h = needles_h
        + if d.cords.is_empty() {
            0.0
        } else {
            8.5 + 4.8 * d.cords.len() as f64
        }
        + if d.stone_counts.is_empty() {
            0.0
        } else {
            8.5 + 4.8 * d.stone_counts.len() as f64
        }
        + if d.process_steps.is_empty() {
            0.0
        } else {
            8.5 + 9.6 * d.process_steps.len() as f64
        };
    if stops_h + stones_h + notes_h > 0.0 && y + stops_h + stones_h + notes_h > p.height_mm - MARGIN {
        pages.push(std::mem::replace(&mut p, Page::new(paper)));
        y = header(&mut p, d, text::tr("Production worksheet (continued)")) + 4.0;
    }
    let head = |p: &mut Page| header(p, d, text::tr("Production worksheet (continued)")) + 4.0;
    let mut f = Flow::new(pages, p, y, MARGIN, paper, &head);
    order_table(&mut f, d);
    needle_list(&mut f, d);
    stop_list(&mut f, &d.stop_notes);
    piece_list(&mut f, &d.fabric_pieces);
    buy_list(&mut f, &d.to_buy);
    cord_list(&mut f, &d.cords);
    stone_list(&mut f, &d.stone_counts);
    step_list(&mut f, &d.process_steps);
    notes(&mut f, &notes_text, 95);
    let mut pages = f.done();
    number_pages(&mut pages);
    pages
}

/// "Page 1 of 2" at the foot of each page, if there is more than one.
pub(crate) fn number_pages(pages: &mut [Page]) {
    let n = pages.len();
    if n > 1 {
        for (i, pg) in pages.iter_mut().enumerate() {
            let h = pg.height_mm;
            pg.gray_text(
                MARGIN,
                h - MARGIN + 6.0,
                8.0,
                text::fill("Page {} of {}", &[&(i + 1), &n]),
            );
        }
    }
}

/// The terms of the shop, over the lines to sign.
fn terms(f: &mut Flow, d: &SheetData) {
    let t = d.report.settings.terms.trim();
    if t.is_empty() {
        return;
    }
    f.y += 3.0;
    f.room(5.0 + 3.8);
    let y = f.line(4.6);
    f.page.text(MARGIN, y, 9.0, true, text::tr("Terms"));
    let width = f.page.width_mm - 2.0 * MARGIN;
    let chars = (width / crate::page::text_width_mm("x", 8.0)).floor() as usize;
    for line in wrap(t, chars) {
        let y = f.line(3.8);
        f.page.gray_text(MARGIN, y, 8.0, line);
    }
}

/// The approval sheet: one page.
pub fn approval(d: &SheetData, paper: Paper) -> Vec<Page> {
    let shown = crate::report::shown(d);
    let d: &SheetData = &shown;
    let mut p = Page::new(paper);
    let w = p.width_mm;
    let top = first_header(&mut p, d, text::tr("Design approval"), w - 2.0 * MARGIN);
    let under = HEADER_MM + MARGIN + 140.0;
    let pic = BBox::new(Point::new(MARGIN, top), Point::new(w - MARGIN, under));
    let mut y = picture(&mut p, d, pic, true) + 10.0;
    p.text(MARGIN, y, 10.0, true, text::tr("Colors"));
    y += 6.0;
    // All of it stays over the lines to sign, and goes on the next page.
    let head = |p: &mut Page| header(p, d, text::tr("Design approval (continued)")) + 4.0;
    let mut f = Flow::new(Vec::new(), p, y, MARGIN + 14.0, paper, &head);
    let col_w = (w - 2.0 * MARGIN) / 2.0;
    for (i, c) in d.colors.iter().enumerate() {
        // Two colors on each line.
        let yy = if i % 2 == 0 { f.line(6.0) } else { f.y - 6.0 };
        let x = MARGIN + col_w * (i % 2) as f64;
        f.page.ops.push(Op::Rect {
            rect: BBox::new(Point::new(x, yy - 3.6), Point::new(x + 9.0, yy + 1.0)),
            fill: Some(c.color),
            stroke: Some((0.15, BLACK)),
        });
        let mut t = format!("{}. {}", i + 1, c.name);
        if let Some(code) = &c.code {
            t.push_str(&format!(" ({code})"));
        }
        let t: String = t.chars().take(44).collect();
        // The name of the part in what is left of the column.
        let room = col_w - 14.0;
        let part = match room - crate::page::text_width_mm(&t, 9.5) {
            left if !c.part.is_empty() && left > 12.0 => crate::page::cut(&format!(" · {}", c.part), 9.5, left),
            _ => String::new(),
        };
        f.page.text(
            x + 12.0,
            yy,
            9.5,
            false,
            crate::page::cut(&format!("{t}{part}"), 9.5, room),
        );
    }
    f.y += 6.0;
    if let Some(fabric) = &d.fabric {
        let y = f.line(9.0);
        f.page.text(MARGIN, y, 10.0, true, text::tr("Fabric"));
        f.page.text(MARGIN + 22.0, y, 10.0, false, fabric.clone());
    }
    let mut order = d.order_rows(None);
    if let Some(price) = &d.price {
        order.push((text::tr("Price"), price.clone()));
    }
    if !order.is_empty() {
        f.room(6.0 * order.len() as f64);
        f.y = rows(&mut f.page, MARGIN, f.y, &order, 0.0) + 3.0;
    }
    order_table(&mut f, d);
    notes(&mut f, &d.notes_text(), 95);
    terms(&mut f, d);
    let mut pages = f.done();
    let p = pages.last_mut().expect("one page at least");

    // Lines to sign at the bottom.
    let h = p.height_mm;
    let sy = h - MARGIN - 6.0;
    p.line(Point::new(MARGIN, sy), Point::new(MARGIN + 95.0, sy), 0.3, BLACK);
    p.line(
        Point::new(w - MARGIN - 60.0, sy),
        Point::new(w - MARGIN, sy),
        0.3,
        BLACK,
    );
    p.gray_text(MARGIN, sy + 4.5, 9.0, text::tr("Approved by"));
    p.gray_text(w - MARGIN - 60.0, sy + 4.5, 9.0, text::tr("Date"));
    pages
}

/// The page of the approval sheet with the design on the product (P16
/// Milestone 4): the pictures (a side of the product each, with its
/// caption) one under the other, at one scale, as large as the page lets
/// them be.
pub fn product_page(
    d: &SheetData,
    pictures: &[(std::sync::Arc<crate::raster::Picture>, String)],
    paper: Paper,
) -> Page {
    const CAPTION: f64 = 9.0;
    let mut p = Page::new(paper);
    let (w, h) = (p.width_mm, p.height_mm);
    let top = header(&mut p, d, text::tr("Design on the product"));
    let area = BBox::new(Point::new(MARGIN, top), Point::new(w - MARGIN, h - MARGIN));
    let size = |pic: &crate::raster::Picture| (f64::from(pic.width.max(1)), f64::from(pic.height.max(1)));
    let widest = pictures.iter().map(|(pic, _)| size(pic).0).fold(1.0, f64::max);
    let tall: f64 = pictures.iter().map(|(pic, _)| size(pic).1).sum();
    let room = area.height() - CAPTION * pictures.len() as f64;
    let scale = (area.width() / widest).min(room / tall.max(1.0));
    let mut y = area.min.y;
    for (picture, caption) in pictures {
        let (pw, ph) = size(picture);
        let min = Point::new(area.center().x - pw * scale / 2.0, y);
        let rect = BBox::new(min, min + Point::new(pw * scale, ph * scale));
        p.ops.push(Op::Image {
            rect,
            picture: picture.clone(),
        });
        p.gray_text(rect.min.x, rect.max.y + 5.0, 10.0, caption.clone());
        y = rect.max.y + CAPTION;
    }
    p
}

/// The quote sheet: a page with the picture, the lines of the quote
/// `q` (money with the currency text `currency`) and lines to sign.
pub fn quote_sheet(d: &SheetData, q: &emb_model::quote::Quote, currency: &str, paper: Paper) -> Vec<Page> {
    use crate::page::text_width_mm;
    use emb_model::quote::money_text;
    let shown = crate::report::shown(d);
    let d: &SheetData = &shown;
    let mut p = Page::new(paper);
    let w = p.width_mm;
    let top = first_header(&mut p, d, text::tr("Quote"), w - 2.0 * MARGIN);
    let under = HEADER_MM + MARGIN + 90.0;
    let pic = BBox::new(Point::new(MARGIN, top), Point::new(w - MARGIN, under));
    let mut y = picture(&mut p, d, pic, true) + 10.0;
    let threads = d.colors.len();
    p.gray_text(
        MARGIN,
        y,
        9.5,
        text::fill(
            "{} stitches · {} colors · {}",
            &[&d.stitches, &threads, &(size_text(d.size))],
        ),
    );
    y += 8.0;
    let order: Vec<(&str, String)> = d.order_rows(Some("Quantity"));
    if !order.is_empty() {
        y = rows(&mut p, MARGIN, y, &order, 0.0) + 2.0;
    }
    // The prices stay together, over the lines to sign.
    let prices = 22.0 + 6.0 * q.lines.len().max(1) as f64;
    let mut before = Vec::new();
    if y + prices > p.height_mm - MARGIN - 6.0 {
        before.push(std::mem::replace(&mut p, Page::new(paper)));
        y = header(&mut p, d, text::tr("Quote (continued)")) + 4.0;
    }
    // Columns: the line, the quantity, the price of each, the amount (the
    // numbers right-aligned).
    let (x_qty, x_each, x_amount) = (w - MARGIN - 75.0, w - MARGIN - 35.0, w - MARGIN);
    let right = |p: &mut Page, x: f64, y: f64, bold: bool, t: String| {
        let tw = text_width_mm(&t, 10.0);
        p.text(x - tw, y, 10.0, bold, t);
    };
    p.text(MARGIN, y, 10.0, true, text::tr("Price"));
    right(&mut p, x_qty, y, true, text::tr("Quantity").into());
    right(&mut p, x_each, y, true, text::tr("Each").into());
    right(&mut p, x_amount, y, true, text::tr("Total").into());
    y += 2.0;
    p.line(Point::new(MARGIN, y), Point::new(w - MARGIN, y), 0.2, RULE);
    y += 6.0;
    for l in &q.lines {
        p.text(MARGIN, y, 10.0, false, text::tr(l.kind.label()));
        if l.kind.per_piece() {
            right(&mut p, x_qty, y, false, l.quantity.to_string());
            right(&mut p, x_each, y, false, money_text(currency, l.each));
        }
        right(&mut p, x_amount, y, false, money_text(currency, l.amount));
        y += 6.0;
    }
    if q.lines.is_empty() {
        p.gray_text(MARGIN, y, 10.0, text::tr("No prices are set."));
        y += 6.0;
    }
    y -= 4.0;
    p.line(Point::new(MARGIN, y), Point::new(w - MARGIN, y), 0.3, BLACK);
    y += 7.0;
    p.text(MARGIN, y, 12.0, true, text::tr("Total"));
    let total = money_text(currency, q.total);
    p.text(x_amount - text_width_mm(&total, 12.0), y, 12.0, true, total);
    y += 6.0;
    p.gray_text(
        MARGIN,
        y,
        9.5,
        text::fill(
            "{} pieces · {} for each piece",
            &[&q.quantity, &(money_text(currency, q.each))],
        ),
    );
    y += 10.0;
    let head = |p: &mut Page| header(p, d, text::tr("Quote (continued)")) + 4.0;
    let mut f = Flow::new(before, p, y, MARGIN + 14.0, paper, &head);
    order_table(&mut f, d);
    notes(&mut f, &d.notes_text(), 95);
    terms(&mut f, d);
    let mut pages = f.done();
    let p = pages.last_mut().expect("one page at least");

    let h = p.height_mm;
    let sy = h - MARGIN - 6.0;
    p.line(Point::new(MARGIN, sy), Point::new(MARGIN + 95.0, sy), 0.3, BLACK);
    p.line(
        Point::new(w - MARGIN - 60.0, sy),
        Point::new(w - MARGIN, sy),
        0.3,
        BLACK,
    );
    p.gray_text(MARGIN, sy + 4.5, 9.0, text::tr("Accepted by"));
    p.gray_text(w - MARGIN - 60.0, sy + 4.5, 9.0, text::tr("Date"));
    pages
}

/// The design properties as CSV: a header line and one line per design.
pub fn csv_header() -> &'static str {
    "name,width_mm,height_mm,stitches,colors,color_changes,trims,stops,sew_minutes,machine,hoop,threads,fabric,order,customer,garment,quantity,placement,due"
}

/// One CSV line for the design (fields with commas or quotes are quoted).
pub fn csv_line(d: &SheetData) -> String {
    let q = quoted;
    let (w, h) = d.size.unwrap_or((0.0, 0.0));
    let threads = d
        .colors
        .iter()
        .map(|c| match &c.code {
            Some(code) => format!("{} {code}", c.name),
            None => c.name.clone(),
        })
        .collect::<Vec<_>>()
        .join("; ");
    [
        q(&d.name),
        format!("{w:.1}"),
        format!("{h:.1}"),
        d.stitches.to_string(),
        d.colors.len().to_string(),
        d.colors.len().saturating_sub(1).to_string(),
        d.trims.to_string(),
        d.stops.to_string(),
        d.minutes.map(|m| format!("{m:.1}")).unwrap_or_default(),
        q(d.machine.as_deref().unwrap_or("")),
        q(d.hoop.as_deref().unwrap_or("")),
        q(&threads),
        q(d.fabric.as_deref().unwrap_or("")),
        q(d.order.as_ref().map_or("", |o| o.number.trim())),
        q(d.order.as_ref().map_or("", |o| o.customer.trim())),
        q(&d.order.as_ref().map(|o| o.garment_text()).unwrap_or_default()),
        d.order
            .as_ref()
            .map(|o| o.total_quantity().to_string())
            .unwrap_or_default(),
        q(d.order.as_ref().map_or("", |o| o.placement.trim())),
        q(d.order.as_ref().map_or("", |o| o.due.trim())),
    ]
    .join(",")
}

/// A design in the CSV of the design properties.
#[derive(Debug, Clone, PartialEq)]
pub struct CsvRow {
    line: String,
    /// The columns of P28, for a design that has one of their values.
    more: Option<String>,
}

/// The columns that come after the ones of [`csv_header`] if a design of
/// the file has a value for them (ADR 0270). A file with no such value is
/// the same as before.
const CSV_MORE: &str = "contact,sales_person,reference,ordered,color_sizes,status,tags";

pub fn csv_row(d: &SheetData) -> CsvRow {
    let o = d.order.clone().unwrap_or_default();
    let table = o
        .color_rows()
        .map(|c| {
            let counts = (c.counts.iter().enumerate())
                .filter(|(_, n)| **n > 0)
                .map(|(k, n)| match o.sizes.get(k) {
                    Some(s) => format!("{} {n}", s.size.trim()),
                    None => n.to_string(),
                })
                .collect::<Vec<_>>();
            format!("{}: {}", c.color.trim(), counts.join(", "))
        })
        .collect::<Vec<_>>()
        .join("; ");
    let cells = [
        o.contact.trim(),
        o.sales_person.trim(),
        o.reference.trim(),
        o.ordered.trim(),
        &table,
        d.status.map_or("", |s| s.label()),
        &d.tags.join("; "),
    ]
    .map(quoted);
    CsvRow {
        line: csv_line(d),
        more: cells.iter().any(|c| !c.is_empty()).then(|| cells.join(",")),
    }
}

/// The CSV file of the design properties.
pub fn csv_file(rows: &[CsvRow]) -> String {
    let more = rows.iter().any(|r| r.more.is_some());
    let mut out = String::from(csv_header());
    if more {
        out.push(',');
        out.push_str(CSV_MORE);
    }
    out.push('\n');
    for r in rows {
        out.push_str(&r.line);
        if more {
            out.push(',');
            match &r.more {
                Some(m) => out.push_str(m),
                None => out.extend(std::iter::repeat_n(',', CSV_MORE.matches(',').count())),
            }
        }
        out.push('\n');
    }
    out
}

/// A cell of a CSV file, in quotes where it must be.
fn quoted(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SegmentKind;

    fn data(colors: usize) -> SheetData {
        SheetData {
            name: "Patch".into(),
            notes: "Use a medium tear-away stabilizer. Hoop the cap front tight.".into(),
            date: "2026-10-21".into(),
            machine: Some("Topaz 20".into()),
            hoop: Some("Crown 260 × 200".into()),
            files: vec!["patch.vp3".into(), "patch.embproj".into()],
            size: Some((72.0, 50.0)),
            stitches: 4586,
            trims: 3,
            minutes: Some(5.7),
            colors: (0..colors)
                .map(|i| SheetColor {
                    name: format!("Color {i}"),
                    brand: Some("Brother PEC".into()),
                    code: Some(i.to_string()),
                    color: Rgb(200, 30, (i * 10) as u8),
                    stitches: 100 + i,
                    length_mm: 1234.0,
                    thread_mm: 2400.0,
                    needle: None,
                    thread_change: false,
                    part: String::new(),
                })
                .collect(),
            segments: vec![Segment {
                a: Point::new(-36.0, -25.0),
                b: Point::new(36.0, 25.0),
                color: Rgb(200, 0, 0),
                kind: SegmentKind::Stitch,
                ..Default::default()
            }],
            ..SheetData::default()
        }
    }

    fn texts(p: &Page) -> Vec<String> {
        p.ops
            .iter()
            .filter_map(|o| match o {
                Op::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn quote_sheet_has_the_lines_and_the_total() {
        use emb_model::quote::{Order, Piece, PriceList, quote};
        let list = PriceList {
            per_1000: 1.5,
            setup: 20.0,
            ..PriceList::default()
        };
        let q = quote(
            &list,
            Piece {
                stitches: 4586,
                colors: 3,
            },
            &Order {
                quantity: 12,
                ..Order::default()
            },
        );
        let page = quote_sheet(&data(3), &q, "$", Paper::Letter).remove(0);
        let t = texts(&page);
        for want in [
            "Quote · 2026-10-21",
            "Embroidery",
            "Setup",
            "Total",
            "$6.88",
            "$82.56",
            "$102.56",
        ] {
            assert!(t.iter().any(|x| x == want), "{want} not in {t:?}");
        }
        assert!(t.iter().any(|x| x == "12 pieces · $8.55 for each piece"), "{t:?}");
        let empty = quote_sheet(
            &data(1),
            &quote(&PriceList::default(), Piece::default(), &Order::default()),
            "",
            Paper::A4,
        )
        .remove(0);
        assert!(texts(&empty).iter().any(|x| x == "No prices are set."));
    }

    /// The names of the color blocks, the status and the table of colors
    /// and sizes (P28 Milestone 1), with short and with long texts.
    #[test]
    fn the_sheets_show_the_parts_the_status_and_the_table() {
        use emb_model::order::{ColorCount, DesignStatus, OrderInfo, SizeCount};
        let sheet = |long: bool| {
            let say = |t: &str| if long { t.repeat(12) } else { t.to_string() };
            let mut d = data(if long { 40 } else { 3 });
            d.status = Some(DesignStatus::InReview);
            d.colors[0].part = say("leaves");
            d.colors[1].part = say("花びら");
            let mut o = OrderInfo {
                number: say("A-1042"),
                customer: say("リバーサイド"),
                contact: say("Ann Lee "),
                sales_person: say("Bo"),
                reference: say("PO77"),
                ordered: "2026-10-01".into(),
                garment: "Polo".into(),
                notes: say("Rush. "),
                ..OrderInfo::default()
            };
            for k in 0..if long { 30 } else { 2 } {
                o.sizes.push(SizeCount {
                    size: format!("S{k}"),
                    count: 0,
                });
            }
            for k in 0..if long { 50 } else { 2 } {
                o.colors.push(ColorCount {
                    color: say(["Navy ", "赤"][k % 2]),
                    counts: vec![7 + k as u32; 40],
                });
            }
            d.order = Some(o.cleaned());
            d
        };
        for paper in Paper::ALL {
            for long in [false, true] {
                let d = sheet(long);
                let q = emb_model::quote::quote(&Default::default(), Default::default(), &Default::default());
                for (k, pages) in [
                    production(&d, paper),
                    approval(&d, paper),
                    quote_sheet(&d, &q, "$", paper),
                ]
                .into_iter()
                .enumerate()
                {
                    let mut all = Vec::new();
                    for p in &pages {
                        for o in &p.ops {
                            if let Op::Text { at, text, size_pt, .. } = o {
                                let right = at.x + crate::page::text_width_mm(text, *size_pt);
                                assert!(at.y > 0.0 && at.y < p.height_mm - 5.0, "{paper:?} {k}: {text}");
                                assert!(right <= p.width_mm - 5.0, "{paper:?} {k}: {text} to {right}");
                                all.push(text.clone());
                            }
                        }
                    }
                    if long {
                        continue;
                    }
                    let mut want = vec!["Colors and sizes", "Navy", "赤", "30", "Ann Lee", "PO77", "2026-10-01"];
                    if k < 2 {
                        want.extend(["leaves", "花びら"]);
                    }
                    if k == 0 {
                        want.push("In review");
                    }
                    for w in want {
                        assert!(all.iter().any(|t| t.contains(w)), "{k}: {w} not in {all:?}");
                    }
                }
            }
        }
        let text = csv_file(&[csv_row(&sheet(false)), csv_row(&data(1))]);
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[0].ends_with("due,contact,sales_person,reference,ordered,color_sizes,status,tags"));
        assert!(
            lines[1].contains("\"Navy: S0 7, S1 7; 赤: S0 8, S1 8\",In review,"),
            "{}",
            lines[1]
        );
        assert_eq!(lines[2].matches(',').count(), lines[0].matches(',').count());
        // No such value: the file of before.
        assert_eq!(
            csv_file(&[csv_row(&data(1))]),
            format!("{}\n{}\n", csv_header(), csv_line(&data(1)))
        );
    }

    /// The report settings (P28 Milestone 2): the start values change no
    /// sheet; the company, the terms and the sections do.
    #[test]
    fn the_report_settings_change_the_sheets() {
        use crate::report::Section;
        let mut d = data(4);
        d.top_mm = 5000.0;
        d.files = vec!["rose.dst".into()];
        d.to_buy = vec!["Red: 1 spool".into()];
        d.price = Some("$ 12".into());
        d.status = Some(emb_model::order::DesignStatus::Approved);
        d.order = Some(emb_model::order::OrderInfo {
            number: "A-1".into(),
            notes: "Rush.".into(),
            ..Default::default()
        });
        d.barcode = Some((crate::barcode::BarcodeKind::Code128, "A-1".into()));
        let q = emb_model::quote::quote(&Default::default(), Default::default(), &Default::default());
        let all = |d: &SheetData, paper| [production(d, paper), approval(d, paper), quote_sheet(d, &q, "$", paper)];
        let texts = |p: &[Page]| -> Vec<String> {
            p.iter()
                .flat_map(|p| &p.ops)
                .filter_map(|o| match o {
                    Op::Text { text, .. } => Some(text.clone()),
                    _ => None,
                })
                .collect()
        };
        let mut with = d.clone();
        with.report.settings.company = "Stitch Works".into();
        with.report.settings.address = "Main Street 1\n12345 Town\n\nwww.example.org".into();
        with.report.settings.terms = "Pay in 14 days. ".repeat(20);
        for paper in Paper::ALL {
            for (k, (plain, with)) in all(&d, paper).iter().zip(all(&with, paper)).enumerate() {
                let (a, b) = (texts(plain), texts(&with));
                assert!(!a.iter().any(|t| t == "Stitch Works" || t == "Terms"), "{k}");
                assert!(
                    b.iter().any(|t| t == "Stitch Works") && b.iter().any(|t| t == "www.example.org"),
                    "{k}"
                );
                assert_eq!(b.iter().any(|t| t == "Terms"), k > 0, "{k}");
                // Terms this long can take one more page.
                assert!((plain.len()..=plain.len() + 1).contains(&with.len()), "{k}");
                for p in &with {
                    for o in &p.ops {
                        if let Op::Text { at, text, .. } = o {
                            assert!(at.y > 5.0 && at.y < p.height_mm - 8.0, "{k}: {text}");
                        }
                    }
                }
            }
        }
        // Each section goes from the sheets that have it.
        for (s, word) in [
            (Section::Status, "Approved"),
            (Section::Order, "Order number"),
            (Section::Files, "rose.dst"),
            (Section::ThreadUse, "Top thread"),
            (Section::ThreadsToBuy, "Red: 1 spool"),
            (Section::Notes, "Order: Rush."),
            (Section::Price, "$ 12"),
        ] {
            let mut less = d.clone();
            less.report.settings.set(s, false);
            let has = |d: &SheetData| all(d, Paper::A4).iter().any(|p| texts(p).iter().any(|t| t == word));
            assert!(has(&d) && !has(&less), "{word}");
            less.report.settings.set(s, true);
            assert_eq!(less.report.settings, Default::default());
        }
        // The text of the barcode.
        let mut r = crate::report::Report::default();
        assert_eq!(r.barcode_text(&d, "rose"), "A-1");
        r.settings.barcode_text = "{order}/{file}-{due}{x}".into();
        assert_eq!(r.barcode_text(&d, "ro{due}se"), "A-1/ro{due}se-{x}");
        r.settings.barcode_text = "{due}".into();
        assert_eq!(r.barcode_text(&d, "rose"), "A-1", "an empty text: as before");
        // A barcode that is too long does not print over the name.
        d.barcode = Some((crate::barcode::BarcodeKind::Code128, "x".repeat(90)));
        let bars = production(&d, Paper::A4)[0]
            .ops
            .iter()
            .filter(|o| matches!(o, Op::Rect { stroke: None, .. }))
            .count();
        assert_eq!(bars, 0);
    }

    /// The code of a thread stays whole in its column (the operator needs
    /// it); a long brand gets shorter. A long label of a translation moves
    /// the values to the right (P19 Part 2, Milestone 5).
    #[test]
    fn the_code_of_a_thread_stays_whole_and_labels_fit() {
        assert_eq!(
            brand_and_code(Some("Madeira Polyneon"), Some("1967"), 9.5, 43.0),
            "Madeira Polyneon 1967"
        );
        let t = brand_and_code(Some("Madeira Polyneon"), Some("1967"), 9.5, 30.0);
        assert!(t.ends_with("… 1967"), "{t}");
        assert!(crate::page::text_width_mm(&t, 9.5) <= 30.0, "{t}");
        assert_eq!(brand_and_code(None, Some("1967"), 9.5, 5.0), "1967");
        let mut p = Page::new(Paper::A4);
        let label = "Tiempo de bordado de la máquina";
        rows(&mut p, MARGIN, 50.0, &[(label, "unos 9:18".into())], 0.0);
        let at = |t: &str| {
            p.ops
                .iter()
                .find_map(|o| match o {
                    Op::Text { at, text, .. } if text == t => Some(at.x),
                    _ => None,
                })
                .unwrap()
        };
        assert!(at("unos 9:18") > MARGIN + crate::page::text_width_mm(label, 9.0));
    }

    #[test]
    fn production_sheet() {
        let pages = production(&data(3), Paper::Letter);
        assert_eq!(pages.len(), 1);
        let t = texts(&pages[0]);
        for want in [
            "Patch",
            "4586",
            "about 5:42",
            "Topaz 20",
            "patch.vp3",
            "Color 2",
            "Brother PEC 2",
            "2.4 m",
            "Notes",
        ] {
            assert!(t.iter().any(|x| x.contains(want)), "{want} in {t:?}");
        }
        // Everything is on the page.
        for o in &pages[0].ops {
            if let Op::Text { at, .. } = o {
                assert!(at.x >= 0.0 && at.x < pages[0].width_mm && at.y > 0.0 && at.y < pages[0].height_mm);
            }
        }
        assert!(pages[0].ops.iter().any(|o| matches!(o, Op::Stitches { .. })));
    }

    /// The cords are a list of their own: they add no color (P31).
    #[test]
    fn the_worksheet_lists_the_cords() {
        use emb_model::{Cord, ObjectKind, RunningParams};
        let mut d = emb_model::Design::new("Cords");
        let t = d.add_thread("Red", Rgb(200, 0, 0));
        for (y, name) in [(0.0, "gold"), (20.0, "gold"), (40.0, "")] {
            let params = RunningParams {
                cording: true,
                cord: Box::new(Cord {
                    width_mm: 3.0,
                    name: name.into(),
                    ..Default::default()
                }),
                ..Default::default()
            };
            let path = emb_geom::Path::new()
                .move_to(Point::new(0.0, y))
                .line_to(Point::new(50.0, y));
            d.add_object(t, ObjectKind::Running { path, params });
        }
        let mut s = data(2);
        let colors = s.colors.len();
        s.set_not_thread(&d);
        assert_eq!((s.cords.len(), s.colors.len()), (2, colors));
        assert_eq!((s.cords[0].lines, s.cords[0].length_mm), (2, 100.0));
        assert_eq!(s.fabric_areas.len(), 3);
        let pages = production(&s, Paper::A4);
        let texts: Vec<String> = pages.iter().flat_map(texts).collect();
        let want = "gold, 3 mm wide, color #B88648: 100 mm long, pieces: 2";
        assert!(texts.iter().any(|t| *t == want), "{texts:?}");
    }

    /// The worksheet in inches: the lengths in inches, the size in both
    /// units, the thread in inches or yards (ADR 0187).
    #[test]
    fn the_worksheet_in_inches() {
        let mut d = data(2);
        d.hoop_layout = Some(HoopLayout {
            width_mm: 260.0,
            height_mm: 200.0,
            design: BBox::new(Point::new(-26.0, -45.0), Point::new(46.0, 5.0)),
            rotation_deg: 0,
            hoop_angle_deg: 0.0,
        });
        units::set_current(units::Units::Inch);
        let pages = production(&d, Paper::Letter);
        let approval = approval(&d, Paper::Letter).remove(0);
        units::set_current(units::Units::Mm);
        let t = texts(&pages[0]).join(" ");
        for want in [
            "Landscape: 10.24 in from left to right, 7.87 in from the back to the front",
            "0.39 in right and 0.79 in up",
            "2.835 × 1.969 in",
            "2.6 yd",
        ] {
            assert!(t.contains(want), "{want} in {t}");
        }
        assert!(!t.contains(" mm "), "{t}");
        let t = texts(&approval).join(" ");
        assert!(t.contains("2.83 × 1.97 in (72.0 × 50.0 mm)"), "{t}");
    }

    #[test]
    fn hoop_orientation_is_on_the_worksheet() {
        let mut d = data(2);
        d.hoop_layout = Some(HoopLayout {
            width_mm: 260.0,
            height_mm: 200.0,
            design: BBox::new(Point::new(-26.0, -45.0), Point::new(46.0, 5.0)),
            rotation_deg: 90,
            hoop_angle_deg: 0.0,
        });
        let pages = production(&d, Paper::A4);
        let t = texts(&pages[0]).join(" ");
        for want in [
            "Landscape: 260 mm from left to right, 200 mm from the back to the front",
            "Turned 90° clockwise",
            "right side of the hoop",
            "10 mm right and 20 mm up",
            "Back of machine",
        ] {
            assert!(t.contains(want), "{want} in {t}");
        }
        // The hoop outline: 46 mm wide, 35.4 mm high.
        let hoop = |o: &Op| match o {
            Op::Rect { rect, fill: None, .. } => {
                (rect.width() - 46.0).abs() < 1e-9 && (rect.height() - 200.0 * 46.0 / 260.0).abs() < 1e-9
            }
            _ => false,
        };
        assert!(pages[0].ops.iter().any(hoop));
        let upright = HoopLayout {
            rotation_deg: 0,
            design: BBox::new(Point::new(-10.0, -10.0), Point::new(10.0, 10.0)),
            ..d.hoop_layout.unwrap()
        };
        assert!(upright.design_text().starts_with("Upright"));
        assert!(upright.design_text().ends_with("at the hoop center."));
        // A turned hoop puts the design on a slant the other way.
        let slant = HoopLayout {
            hoop_angle_deg: 15.0,
            ..upright
        };
        assert!(
            slant
                .design_text()
                .ends_with("turned 15.0° counterclockwise in the hoop.")
        );
        assert!(
            (slant.up().x + emb_geom::math::sin_cos_deg(15.0).0).abs() < 1e-9,
            "{:?}",
            slant.up()
        );
        // A turned hooping (−90°) is a quarter turn, not a slant.
        let turned = HoopLayout {
            hoop_angle_deg: -90.0,
            ..upright
        };
        assert!(
            turned.design_text().starts_with("Turned 90° clockwise"),
            "{}",
            turned.design_text()
        );
        assert!(!turned.design_text().contains("slant"));
        assert!(turned.up().distance(Point::new(1.0, 0.0)) < 1e-9);
    }

    #[test]
    fn the_worksheet_lists_and_shows_the_rhinestones() {
        let d = SheetData {
            stones: [0.0, 30.0]
                .map(|x| SheetStone {
                    center: Point::new(x, 0.0),
                    radius: 1.4,
                    color: Rgb(200, 0, 0),
                    outline: None,
                    half: None,
                })
                .to_vec(),
            stone_counts: vec![("SS10 Red".into(), Rgb(200, 0, 0), 2)],
            ..data(2)
        };
        let pages = production(&d, Paper::Letter);
        let texts: Vec<&str> = pages
            .iter()
            .flat_map(|p| &p.ops)
            .filter_map(|o| match o {
                Op::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert!(
            texts.contains(&"Rhinestones (2, not sewn: use the template)"),
            "{texts:?}"
        );
        assert!(texts.contains(&"SS10 Red: 2"));
        let disks = pages[0]
            .ops
            .iter()
            .filter(|o| matches!(o, Op::Area { fill, .. } if *fill == Rgb(200, 0, 0)))
            .count();
        assert_eq!(disks, 2);
    }

    #[test]
    fn the_picture_shows_the_stones() {
        use emb_model::bling::{Bling, BlingLayout, Stone};
        let mut d = emb_model::Design::new("t");
        let th = d.add_thread("Stones", Rgb(0, 0, 0));
        d.add_object(
            th,
            emb_model::ObjectKind::Bling(Box::new(Bling::new(
                Stone::default(),
                BlingLayout::Stones {
                    points: vec![Point::new(0.0, 0.0), Point::new(20.0, 0.0)],
                },
            ))),
        );
        let areas = picture_areas(&d);
        assert_eq!(areas.len(), 2);
        // With no stitches, the picture is the box of the stones.
        let pic = crate::raster::picture(&[], &areas, 10.0, 0.4, 2.0, None);
        assert_eq!(pic.width, ((22.8 + 4.8) * 10.0_f64).ceil() as u32);
    }

    #[test]
    fn the_order_of_work_follows_the_marks() {
        use emb_model::bling::{Bling, BlingLayout, Stone};
        let mut d = emb_model::Design::new("t");
        let th = d.add_thread("Navy", Rgb(0, 0, 90));
        assert!(process_steps(&d, "t").is_empty(), "no stones, no steps");
        d.add_object(
            th,
            emb_model::ObjectKind::Running {
                path: emb_geom::Path::new()
                    .move_to(Point::new(-20.0, 0.0))
                    .line_to(Point::new(20.0, 0.0)),
                params: Default::default(),
            },
        );
        d.add_object(
            th,
            emb_model::ObjectKind::Bling(Box::new(Bling::new(
                Stone::default(),
                BlingLayout::Stones {
                    points: vec![Point::new(0.0, 10.0)],
                },
            ))),
        );
        let without = process_steps(&d, "logo");
        assert_eq!(without.len(), 4);
        assert!(without[1].contains("logo template.svg") && without[2].contains("Template marks"));
        d.add_template_marks();
        let with = process_steps(&d, "logo");
        assert_eq!(with.len(), 6);
        assert!(with[0].contains("four crosses") && with[5].contains("Pull out"));
        let pages = production(
            &SheetData {
                process_steps: with,
                ..data(2)
            },
            Paper::Letter,
        );
        let has = |t: &str| {
            pages
                .iter()
                .flat_map(|p| &p.ops)
                .any(|o| matches!(o, Op::Text { text, .. } if text == t))
        };
        assert!(has("Order of work"));
    }

    #[test]
    fn fabric_rows_push_the_color_table_down() {
        let base = production(&data(3), Paper::Letter);
        let d = SheetData {
            fabric: Some("Towel (terry)".into()),
            backing: Some("Tear-away, medium (cut-away for thin towels)".into()),
            topping: Some("Water-soluble film (necessary)".into()),
            colorway: Some("Navy".into()),
            files: (0..6).map(|i| format!("patch-{i}.vp3")).collect(),
            ..data(3)
        };
        let pages = production(&d, Paper::Letter);
        let t = texts(&pages[0]);
        for want in ["Towel (terry)", "Water-soluble film", "Backing"] {
            assert!(t.iter().any(|x| x.contains(want)), "{want} in {t:?}");
        }
        let head_y = |p: &Page| {
            p.ops
                .iter()
                .find_map(|o| match o {
                    Op::Text { at, text, .. } if text == "Brand and code" => Some(at.y),
                    _ => None,
                })
                .unwrap()
        };
        let last_file_y = pages[0]
            .ops
            .iter()
            .filter_map(|o| match o {
                Op::Text { at, text, .. } if text.starts_with("patch-") => Some(at.y),
                _ => None,
            })
            .fold(0.0, f64::max);
        assert!(head_y(&pages[0]) > last_file_y, "the table is below the files");
        assert!(head_y(&pages[0]) >= head_y(&base[0]));
        assert!(texts(&approval(&d, Paper::A4)[0]).iter().any(|x| x == "Towel (terry)"));
        assert!(csv_line(&d).ends_with(",Towel (terry),,,,,,"));
    }

    #[test]
    fn stops_are_listed() {
        let d = SheetData {
            stop_notes: vec![
                "After color 1, #1 Patch: Put the appliqué fabric on".into(),
                "After color 1, #1 Patch: Cut away the appliqué fabric outside the tack-down".into(),
            ],
            ..data(2)
        };
        let pages = production(&d, Paper::Letter);
        assert_eq!(pages.len(), 1);
        let t = texts(&pages[0]);
        assert!(t.iter().any(|x| x == "Stops"));
        assert!(t.iter().any(|x| x.starts_with("2. After color 1")));
        // Many colors and stops: the stops go to the next page.
        let long = SheetData {
            stop_notes: d.stop_notes.clone(),
            ..data(26)
        };
        let pages = production(&long, Paper::Letter);
        assert!(texts(pages.last().unwrap()).iter().any(|x| x == "Stops"));
        for pg in &pages {
            for o in &pg.ops {
                if let Op::Text { at, .. } = o {
                    assert!(at.y < pg.height_mm - MARGIN + 7.0, "{at:?}");
                }
            }
        }
    }

    #[test]
    fn needles_are_listed() {
        // Three colors on two needles: color 3 changes the thread on needle 1.
        let plan = emb_model::NeedlePlan {
            count: 2,
            blocks: vec![1, 2, 1],
            changes: vec![2],
            start: vec![Some(0), Some(1)],
            loads: vec![2],
            stops: vec![1],
        };
        let mut d = data(3);
        d.set_needles(&plan);
        assert_eq!(d.stops, 1, "a thread change is a stop");
        assert_eq!(d.colors[2].needle, Some(1));
        assert!(d.colors[2].thread_change);
        assert_eq!(d.needles.len(), 2);
        assert!(!d.needles[0].put_on && d.needles[1].put_on);
        let pages = production(&d, Paper::Letter);
        assert_eq!(pages.len(), 1);
        let t = texts(&pages[0]);
        for want in [
            "Needle",
            "1 *",
            "Needles at the start",
            "Color 1 (Brother PEC 1) (put on)",
            "Needle sequence: 1, 2, 2 (stop), 1",
            "Color 3: the machine stops. Put Color 2 (Brother PEC 2) on needle 1.",
        ] {
            assert!(t.iter().any(|x| x == want), "{want} in {t:?}");
        }
        // With no needle plan the table has no needle column.
        assert!(
            !texts(&production(&data(3), Paper::Letter)[0])
                .iter()
                .any(|x| x == "Needle")
        );
    }

    #[test]
    fn many_colors_continue_on_more_pages() {
        let pages = production(&data(40), Paper::A4);
        assert!(pages.len() >= 2);
        let last = texts(pages.last().unwrap());
        assert!(last.iter().any(|x| x.starts_with("Page ")));
        assert!(last.iter().any(|x| x == "Color 39"));
    }

    #[test]
    fn data_from_stitches() {
        use emb_model::{StitchDesign, StitchKind, StitchRecord};
        let r = |x: f64, k| StitchRecord::new(Point::new(x, 0.0), k);
        let s = StitchDesign {
            threads: vec![],
            records: vec![
                r(0.0, StitchKind::Jump),
                r(0.0, StitchKind::Stitch),
                r(3.0, StitchKind::Stitch),
                r(3.0, StitchKind::Trim),
                r(3.0, StitchKind::ColorChange),
                r(10.0, StitchKind::Jump),
                r(10.0, StitchKind::Stitch),
                r(14.0, StitchKind::Stitch),
                r(14.0, StitchKind::End),
            ],
        };
        let d = SheetData::from_stitches("x", &s);
        assert_eq!(d.stitches, 4);
        assert_eq!(d.trims, 1);
        assert_eq!(d.colors.len(), 2);
        assert_eq!((d.colors[0].length_mm, d.colors[1].length_mm), (3.0, 4.0));
        assert_eq!(d.colors[1].name, "Thread 2");
        assert_eq!(d.size, Some((14.0, 0.0)));
    }

    #[test]
    fn approval_sheet_and_csv() {
        let p = approval(&data(3), Paper::A4).remove(0);
        let t = texts(&p);
        assert!(t.iter().any(|x| x == "Approved by"));
        assert!(t.iter().any(|x| x.contains("72.0 × 50.0 mm")));
        let line = csv_line(&SheetData {
            name: "A, \"B\"".into(),
            ..data(2)
        });
        assert!(
            line.starts_with("\"A, \"\"B\"\"\",72.0,50.0,4586,2,1,3,0,5.7,"),
            "{line}"
        );
        assert_eq!(
            csv_header().split(',').count(),
            line.split(',').count() - 1,
            "the name has one comma"
        );
    }

    fn with_order() -> SheetData {
        SheetData {
            order: Some(emb_model::order::OrderInfo {
                customer: "Riverside FC".into(),
                number: "A-1042".into(),
                garment: "Polo shirt".into(),
                quantity: 30,
                placement: "Left chest".into(),
                due: "2026-11-02".into(),
                notes: "Logo on the left side only.".into(),
                ..Default::default()
            }),
            price: Some("$12.13 for each piece, $363.90 for 30 pieces".into()),
            ..data(2)
        }
    }

    #[test]
    fn the_sheets_show_the_order() {
        let d = with_order();
        let work: Vec<String> = production(&d, Paper::A4).iter().flat_map(texts).collect();
        for want in [
            "A-1042",
            "Riverside FC",
            "Polo shirt",
            "Left chest",
            "2026-11-02",
            "Order: Logo on the left side only.",
        ] {
            assert!(work.iter().any(|x| x == want), "worksheet: {want} not in {work:?}");
        }
        let with_buy = SheetData {
            to_buy: vec!["Red (Madeira 1747): 2 spools, not in stock".into()],
            ..d.clone()
        };
        let work: Vec<String> = production(&with_buy, Paper::A4).iter().flat_map(texts).collect();
        assert!(work.iter().any(|x| x == "Threads to buy"));
        assert!(work.iter().any(|x| x == "Red (Madeira 1747): 2 spools, not in stock"));
        let appr = texts(&approval(&d, Paper::A4)[0]);
        for want in [
            "A-1042",
            "Price",
            "$12.13 for each piece, $363.90 for 30 pieces",
            "Approved by",
        ] {
            assert!(appr.iter().any(|x| x == want), "approval: {want} not in {appr:?}");
        }
        assert_eq!(d.barcode_text("rose-patch"), "A-1042");
        assert_eq!(data(1).barcode_text("rose-patch"), "rose-patch");
        assert_eq!(data(1).notes_text(), data(1).notes);
        let line = csv_line(&d);
        assert!(
            line.ends_with(",A-1042,Riverside FC,Polo shirt,30,Left chest,2026-11-02"),
            "{line}"
        );
        assert_eq!(csv_header().split(',').count(), line.split(',').count());
        // No order: empty fields.
        assert!(csv_line(&data(1)).ends_with(",,,,,,"));
    }

    #[test]
    fn the_worksheet_has_a_barcode_of_the_file_name() {
        let mut d = data(2);
        d.barcode = Some((crate::barcode::BarcodeKind::Code128, "rose-patch".into()));
        let pages = production(&d, Paper::Letter);
        let bars = pages[0]
            .ops
            .iter()
            .filter(|o| {
                matches!(
                    o,
                    Op::Rect {
                        fill: Some(Rgb(0, 0, 0)),
                        stroke: None,
                        ..
                    }
                )
            })
            .count();
        assert!(bars > 20, "{bars}");
        assert!(texts(&pages[0]).iter().any(|t| t == "rose-patch"));
        let none = production(&data(2), Paper::Letter);
        assert!(!texts(&none[0]).iter().any(|t| t == "rose-patch"));
    }

    #[test]
    fn long_notes_stay_on_the_pages() {
        let d = SheetData {
            name: "A".into(),
            notes: (1..=60).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n"),
            ..Default::default()
        };
        for p in production(&d, Paper::A4) {
            for op in &p.ops {
                if let Op::Text { at, text, .. } = op {
                    assert!(at.y <= p.height_mm, "{text:?} at {} mm", at.y);
                }
            }
        }
    }

    #[test]
    fn many_colors_and_notes_stay_over_the_lines_to_sign() {
        let mut d = data(60);
        d.notes = (1..=60).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n");
        let pages = approval(&d, Paper::Letter);
        assert!(pages.len() > 1);
        let all: Vec<String> = pages.iter().flat_map(texts).collect();
        for want in ["60. Color 59", "line 60", "Approved by"] {
            assert!(all.iter().any(|t| t.starts_with(want)), "{want}");
        }
        let last = pages.last().unwrap();
        let sign = last
            .ops
            .iter()
            .find_map(|o| match o {
                Op::Text { at, text, .. } if text == "Approved by" => Some(at.y),
                _ => None,
            })
            .unwrap();
        for p in &pages {
            for op in &p.ops {
                if let Op::Text { at, text, .. } = op {
                    let signs = text == "Approved by" || text == "Date";
                    assert!(signs || at.y < sign - 6.0, "{text:?} at {} mm", at.y);
                }
            }
        }
    }

    #[test]
    fn csv_columns_have_no_spaces() {
        assert!(csv_header().split(',').all(|c| c == c.trim()));
    }
}
