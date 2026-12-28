//! Design data model for the embroidery digitizer.
//!
//! - [`Design`]: the objects, threads, hoop and rotation of one design.
//! - [`Document`]: a design plus its undo and redo history. All edits go through it.
//! - [`StitchDesign`]: a flat stitch list, the data that machine formats read and write.
//! - [`ThreadChart`]: thread color charts; [`Colorway`]: color versions of a design.
//! - [`HoopCatalog`], [`MachineCatalog`] and [`FabricCatalog`]: presets from
//!   `data/hoops.toml`, `data/machines.toml` and `data/fabrics.toml`.
//! - [`Style`] and [`CurrentProperties`]: stitch settings to apply to objects;
//!   [`template`]: designs that new designs start from.
//! - [`Lettering`]: text as letters made of satin and fill parts.
//! - [`project`]: the native project file format.
#![forbid(unsafe_code)]

use emb_geom::text;

pub mod applique;
pub mod applique_from;
pub mod applique_pieces;
pub mod arrange;
pub mod backdrop;
pub mod baseline;
pub mod blend;
pub mod bling;
pub mod branch;
pub mod buttonhole;
pub mod chart;
pub mod colorway;
mod copies;
pub mod cord;
pub mod cross;
pub mod cross_tools;
pub mod cutwork;
pub mod decor;
pub mod design;
pub mod edit;
pub mod editing;
pub mod envelope;
pub mod fabric;
pub mod fabric_picture;
pub mod family;
pub mod file_settings;
pub mod function;
pub mod garment_size;
pub mod gradient;
pub mod history;
pub mod hoop;
pub mod hooping;
mod hooping_cut;
mod hooping_order;
pub mod import;
mod keep_order;
pub mod keyboard;
pub mod knockout;
pub mod lace;
pub mod layout;
pub mod letter_colors;
pub mod letter_layout;
pub mod lettering;
pub mod link;
mod loose;
pub mod machine;
pub mod mitre;
pub mod monogram;
pub mod motif;
pub mod motif_fill;
pub mod needles;
mod new_settings;
pub mod object;
pub mod order;
pub mod pixel_font;
pub mod product;
pub mod project;
pub mod quicker;
pub mod quilt;
pub mod quote;
pub mod repeat;
pub mod sequence;
pub mod shape_library;
pub mod shaping;
pub mod sketch;
pub mod sketch_link;
pub mod split;
pub mod stitch;
pub mod stitch_points;
pub mod stitch_type;
pub mod stock;
pub mod stone_font;
pub mod stone_shape;
pub mod style;
pub mod tartan;
pub mod teamnames;
pub mod template;
pub mod thread;
pub mod thread_use;
pub mod trace;
pub mod vector;

pub use applique::{
    AppliqueParams, AppliquePiece, Cover, CutLine, DEFAULT_FABRIC_COLOR, EdgeStitch, TackDown, outline_edges,
};
pub use applique_from::{AppliqueError, AppliqueOrigin};
pub use arrange::{Arrangement, ArrayWays, BorderPlace, LineSides, OffsetMake, OffsetSpec, OffsetTogether, WreathWays};
pub use backdrop::Backdrop;
pub use baseline::Baseline;
pub use blend::{Blend, BlendLayer, BlendThreads, RowShare};
pub use bling::{Bling, BlingFill, BlingLayout, Stone};
pub use buttonhole::{ButtonholeRecord, ButtonholeShape, ButtonholeSpec};
pub use chart::{ChartThread, Lab, ThreadChart};
pub use colorway::{Colorway, ThreadLook};
pub use cord::{Cord, HandLook, PlacedCord};
pub use cross::{CrossOrder, CrossParams, CrossStitch};
pub use decor::{BlendRecord, Frame, FrameShape, FrameStitch};
pub use design::{
    Anchor, ConstructionMark, Design, Guide, GuideStyle, HoopPlacement, HoopSelection, MarkShape, Rotation, StartEnd,
};
pub use envelope::{Envelope, EnvelopeShape};
pub use fabric::{Fabric, FabricCatalog, FabricChange, UnderlayWeight, Weave};
pub use fabric_picture::{FabricFit, FabricPicture};
pub use file_settings::{FilePart, FileSettings};
pub use function::{FunctionKind, Inserted, SewUnit, StitchFunction, StitchPlace};
pub use garment_size::GarmentSize;
pub use history::{Document, MergeKey};
pub use hoop::{HoopCatalog, HoopPosition, HoopPreset, HoopShape};
pub use hooping::{Hooping, HoopingLayout, HoopingOut};
pub use import::{design_from_stitches, objects_from_stitches, records_of_stitch_objects, stitch_subpaths};
pub use keyboard::{KeyDesign, KeyObject, KeyboardCollection};
pub use layout::{Handles, LayoutPart, PatternLayout, SetHandle};
pub use letter_colors::{LetterPiece, PartThread};
pub use letter_layout::{
    Fit, FitWay, Flourish, FlourishPlace, FlourishShape, LineLook, LineOrder, ShapeStyle, SpacingStep,
};
pub use lettering::{
    CutArea, FontKind, FontRef, Justify, Knockout, Letter, LetterConnection, LetterEdit, LetterOrder, LetterShape,
    LetterStitch, Lettering, PartTuning, SHAPE_CHAR, ShapeLetter, ShapeLetters, TextDirection, Underline,
};
pub use link::{LinkOp, ShapeLink};
pub use loose::Loose;
pub use machine::{MachineCatalog, MachineProfile, SewTimes};
pub use monogram::{
    Border, BorderShape, BorderStitch, LetterLook, MonogramRecord, MonogramSpec, MonogramStyle, MonogramTemplate,
    MoreBorder, Ornament, OrnamentPart, OrnamentPlace, OrnamentShape, OrnamentSpot, OrnamentStitch, Ornaments,
};
pub use motif::{Motif, MotifRun};
pub use motif_fill::{MotifGrid, MotifMore, MotifSizes, Warp, WarpKind};
pub use needles::{NeedlePin, NeedlePlan, NeedleSetup};
pub use object::{
    Accordion, ColumnBand, ColumnPattern, Corner, CornerLimits, CrossStyle, DensityStep, DesignObject, DirectionLine,
    FillParams, FillPattern, Functions, LineBorder, MeanderTile, ObjectId, ObjectKind, Ripple, RowEnds, RowOffsets,
    RunPass, RunStyle, RunningParams, SatinGeometry, SatinParams, Sculpt, SculptPart, TieWhen, Ties, TrimMode,
    Underlay, UnderlayLayer,
};
pub use product::{
    PhotoMask, PhotoPlacement, Placement, ProductExtra, ProductKind, ProductPart, ProductPicture, ProductView, Shade,
    Side, Trim,
};
pub use repeat::RepeatSpec;
pub use sequence::Step;
pub use shaping::{ShapeError, ShapeOp, ShapeOptions};
pub use sketch_link::{LinkSource, SketchLink};
pub use split::{SplitPattern, Stamp, StampPlacement};
pub use stitch::{StitchDesign, StitchKind, StitchRecord};
pub use stone_shape::StoneShape;
pub use style::{CurrentProperties, Style};
pub use tartan::Sett;
pub use teamnames::{TeamColumn, TeamNames, TeamRow};
pub use thread::{Rgb, Thread, ThreadId, ThreadKind};
pub use trace::{BorderTrace, TraceOrder, TraceSpec, TraceStitch};
pub use vector::{ConvertTo, VectorStyle};

/// Errors from loading data files and project files.
#[derive(Debug, thiserror::Error)]
pub enum ModelError {
    #[error("{}", text::fill("cannot parse {}: {}", &[.what, .source]))]
    Toml {
        what: &'static str,
        #[source]
        source: toml::de::Error,
    },
    #[error("{}", text::fill("cannot parse project file: {}", &[.0]))]
    Json(#[from] serde_json::Error),
    #[error("{}", text::fill("invalid {}: {}", &[.what, .message]))]
    Invalid { what: &'static str, message: String },
    #[error("{}", text::fill("unsupported project file: {}", &[.0]))]
    UnsupportedProject(String),
    /// The design is one that the program cannot read again from a project
    /// file, so the file is not written (ADR 0139).
    #[error("{}", text::fill("a project file cannot keep this design: {}", &[.0]))]
    CannotKeep(String),
    #[error("{}", text::fill("cannot read {}: {}", &[.path, .source]))]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
}
