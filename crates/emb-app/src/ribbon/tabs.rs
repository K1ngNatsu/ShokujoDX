//! The panels of each tab (and of simple mode), and the list of all
//! commands with their tab.

use super::*;

// ---- Layout of the tabs ----

/// One part of a panel.
pub(super) enum Item {
    /// A large button: icon above the name.
    Large(Cmd),
    /// Up to three small buttons, one above the other.
    Small(&'static [Cmd]),
    /// Controls that are not plain buttons, and the commands that they
    /// show (for the help and the tests).
    Custom(fn(&mut egui::Ui, &mut AppState, &SelInfo), &'static [Cmd]),
}

pub(super) struct Panel {
    pub(super) title: &'static str,
    /// The panel has the work that most users come to this tab for: in a
    /// narrow window it gets small and folds after the others (ADR 0253).
    pub(super) main: bool,
    pub(super) items: &'static [Item],
}

pub(super) use Item::{Custom, Large, Small};

pub(super) const fn t(tool: Tool) -> Cmd {
    Cmd::Tool(tool)
}

pub(super) const fn f(flag: Flag) -> Cmd {
    Cmd::Toggle(flag)
}

pub(super) const DIGITIZE: &[Panel] = &[
    Panel {
        title: "Select",
        main: true,
        items: &[
            Large(t(Tool::Select)),
            Large(t(Tool::Reshape)),
            Small(&[t(Tool::Lasso), t(Tool::PolySelect), t(Tool::LineSelect)]),
        ],
    },
    Panel {
        title: "Lines",
        main: true,
        items: &[
            Large(t(Tool::Line)),
            Small(&[t(Tool::Manual), t(Tool::Freehand), t(Tool::SmartDraw)]),
        ],
    },
    Panel {
        title: "Fills",
        main: true,
        items: &[
            Large(t(Tool::Shape)),
            Small(&[t(Tool::ComplexFill), t(Tool::FreeShape), t(Tool::Turning)]),
            Small(&[t(Tool::SmartFill)]),
        ],
    },
    Panel {
        title: "Columns",
        main: true,
        items: &[
            Large(t(Tool::Column)),
            Small(&[t(Tool::ColumnB), t(Tool::ColumnC), t(Tool::Ring)]),
        ],
    },
    Panel {
        title: "Basic Shapes",
        main: false,
        items: &[
            // The long names in one column: the panel is narrow.
            Small(&[t(Tool::Rectangle), t(Tool::RoundRect), t(Tool::LibraryShape)]),
            Small(&[t(Tool::Ellipse), t(Tool::Star)]),
        ],
    },
    Panel {
        title: "Sketch",
        main: false,
        items: &[Large(Cmd::StartSketch)],
    },
    Panel {
        title: "Decorate",
        main: false,
        items: &[
            Large(Cmd::Borders),
            Small(&[Cmd::Buttonholes, Cmd::Blends, t(Tool::Sections)]),
        ],
    },
    Panel {
        title: "Appliqué",
        main: false,
        items: &[
            Large(t(Tool::Applique)),
            Small(&[Cmd::ConvertToApplique, Cmd::AppliqueFromSelection, Cmd::CombineApplique]),
            Small(&[t(Tool::FabricFill), Cmd::MergePieces, Cmd::BackToOriginal]),
            Small(&[Cmd::FabricPictures, Cmd::CutterFile, Cmd::PatternSheet]),
        ],
    },
];

/// Lettering and personalization.
pub(super) const LETTERING: &[Panel] = &[
    Panel {
        title: "Lettering",
        main: true,
        items: &[
            Large(t(Tool::Lettering)),
            Small(&[Cmd::Fonts, Cmd::Alphabets, Cmd::LetteringOnLine]),
            Small(&[Cmd::FontTestSheet, Cmd::LetteringFromShapes, Cmd::MakeLettersAgain]),
            Small(&[Cmd::BadgeLettering, Cmd::Kerning, Cmd::Characters]),
        ],
    },
    Panel {
        title: "Personalize",
        main: false,
        items: &[
            Large(Cmd::Monogram),
            Small(&[Cmd::TeamNames, Cmd::KeyboardDesigns]),
            Large(Cmd::Kiosk),
        ],
    },
];

/// Specialty decoration (P9, P11): cross stitch, rhinestones, cutwork,
/// quilting, puff and laydown. Each has its own panel.
pub(super) const SPECIALTY: &[Panel] = &[
    Panel {
        title: "Cross Stitch",
        main: false,
        items: &[
            Large(t(Tool::CrossStitch)),
            Small(&[t(Tool::CrossErase), t(Tool::Backstitch), Cmd::ConvertToCross]),
            Small(&[t(Tool::CrossShape), t(Tool::CrossFlood), t(Tool::CrossText)]),
            Small(&[t(Tool::CrossBlock)]),
            Large(Cmd::PictureToCross),
            Large(Cmd::CrossChart),
        ],
    },
    Panel {
        title: "Rhinestones",
        main: false,
        items: &[
            Large(t(Tool::StoneRun)),
            Small(&[t(Tool::Stone), t(Tool::StoneFill), t(Tool::EditStones)]),
            Small(&[Cmd::ToStonesRun, Cmd::ToStonesCenter, Cmd::ToStonesFill]),
            Small(&[Cmd::ToSingleStones, f(Flag::Stones)]),
            Large(Cmd::StoneLettering),
            Large(Cmd::StoneTemplate),
            Small(&[Cmd::TemplateMarks]),
        ],
    },
    Panel {
        title: "Cutwork",
        main: false,
        items: &[Large(Cmd::Cutwork)],
    },
    Panel {
        title: "Quilting",
        main: false,
        items: &[Large(Cmd::Quilting)],
    },
    Panel {
        title: "Puff and Laydown",
        main: false,
        items: &[Large(Cmd::Puff), Large(Cmd::Laydown)],
    },
];

/// Pictures and vector artwork (P6): import, picture tools, trace, draw,
/// convert, shaping, borders and offsets, and export. The copies of the
/// selection (arrangements) are on the Arrange tab, quilting is on the
/// Specialty tab (ADR 0055).
pub(super) const fn sk(t: crate::sketch::SketchTool) -> Cmd {
    Cmd::Sketch(SketchCmd::Tool(t))
}

pub(super) const fn kc(k: crate::sketch::Kind) -> Cmd {
    Cmd::Sketch(SketchCmd::Tool(crate::sketch::SketchTool::Constrain(k)))
}

/// The constraint commands of the Sketch tab, as a grid of icons (as the
/// other program shows them; the names are in the tooltips).
pub(super) const SKETCH_CONSTRAINTS: [Cmd; 13] = {
    use crate::sketch::Kind as K;
    [
        kc(K::Coincident),
        kc(K::Collinear),
        kc(K::Concentric),
        kc(K::Fix),
        kc(K::Parallel),
        kc(K::Perpendicular),
        kc(K::Horizontal),
        kc(K::Vertical),
        kc(K::Tangent),
        kc(K::Equal),
        kc(K::Midpoint),
        kc(K::OnCurve),
        kc(K::Symmetric),
    ]
};

/// The grid of the constraint commands: three rows of icons.
pub(super) fn constraint_icons(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo) {
    for row in SKETCH_CONSTRAINTS.chunks(5) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for cmd in row {
                icon_cmd(ui, st, s, *cmd);
            }
        });
    }
}

/// A command as an icon only (the name is the tooltip and the screen
/// reader name).
pub(super) fn icon_cmd(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo, cmd: Cmd) {
    let (icon, label, _) = cmd.meta();
    let enabled = st.can(cmd, s);
    let on = st.is_on(cmd);
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(SMALL_H), sense(enabled));
    let resp = crate::a11y::named_toggle(resp, label, on);
    note_focus(ui, &resp);
    note_rect(label, rect);
    note_command(cmd, rect);
    frame(ui, rect, &resp, on, enabled);
    let (fg, bg) = colors(ui, enabled);
    icons::paint(ui.painter(), rect.shrink(3.0), icon, fg, bg);
    let ctx = ui.ctx().clone();
    let resp = tooltip(resp, &ctx, cmd, st.why_not(cmd, s));
    if resp.hovered() {
        st.hover_cmd = Some(cmd);
    }
    if resp.clicked() {
        st.run(cmd, &ctx);
        if cmd.opens_window() {
            close_folded(&ctx);
        }
    }
}

/// The drop-down buttons of the Sketch tab: the line, circle, arc and
/// rectangle tools, each with its kinds (v0.3 plan, Stage 4).
pub(super) const SKETCH_LINES: [Cmd; 2] = {
    use crate::sketch::SketchTool as T;
    [sk(T::Line), sk(T::Spline)]
};
pub(super) const SKETCH_CIRCLES: [Cmd; 2] = {
    use crate::sketch::SketchTool as T;
    [sk(T::Circle), sk(T::TangentCircle)]
};
pub(super) const SKETCH_ARCS: [Cmd; 3] = {
    use crate::sketch::SketchTool as T;
    [sk(T::Arc3), sk(T::ArcCenter), sk(T::ArcTangent)]
};
pub(super) const SKETCH_RECTANGLES: [Cmd; 6] = {
    use crate::sketch::SketchTool as T;
    [
        sk(T::Rectangle),
        sk(T::Rect3),
        sk(T::RectCenter),
        sk(T::RectCenter3),
        sk(T::Slot),
        sk(T::Polygon),
    ]
};

fn drop_lines(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo) {
    split_large(ui, st, s, "lines", &SKETCH_LINES);
}

fn drop_circles(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo) {
    split_large(ui, st, s, "circles", &SKETCH_CIRCLES);
}

fn drop_arcs(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo) {
    split_large(ui, st, s, "arcs", &SKETCH_ARCS);
}

fn drop_rectangles(ui: &mut egui::Ui, st: &mut AppState, s: &SelInfo) {
    split_large(ui, st, s, "rectangles", &SKETCH_RECTANGLES);
}

/// The Sketch tab (sketch mode, P14 Milestone 2). The groups are as in the
/// reference CAD program (v0.3 plan, Stage 4): Create with drop-down
/// buttons, Modify, Pattern, Constrain, Format, and Finish at the end.
pub(super) const SKETCH: &[Panel] = {
    use crate::sketch::SketchTool as T;
    &[
        Panel {
            title: "Sketch",
            main: false,
            items: &[Large(sk(T::Select)), Large(sk(T::Regions))],
        },
        Panel {
            title: "Create",
            main: true,
            items: &[
                Custom(drop_lines, &SKETCH_LINES),
                Custom(drop_circles, &SKETCH_CIRCLES),
                Custom(drop_arcs, &SKETCH_ARCS),
                Custom(drop_rectangles, &SKETCH_RECTANGLES),
                Small(&[sk(T::Fillet), sk(T::Chamfer), sk(T::Point)]),
            ],
        },
        Panel {
            title: "Modify",
            main: false,
            items: &[
                Small(&[sk(T::Move), sk(T::Copy), sk(T::Rotate)]),
                Small(&[sk(T::Trim), sk(T::Extend), sk(T::Split)]),
                Small(&[sk(T::Scale), sk(T::Stretch), sk(T::Offset)]),
            ],
        },
        Panel {
            title: "Pattern",
            main: false,
            items: &[Small(&[sk(T::RectPattern), sk(T::CircularPattern), sk(T::Mirror)])],
        },
        Panel {
            title: "Constrain",
            main: true,
            items: &[
                Large(sk(T::Dimension)),
                Custom(constraint_icons, &SKETCH_CONSTRAINTS),
                Small(&[
                    Cmd::Sketch(SketchCmd::AutoDimension),
                    Cmd::Sketch(SketchCmd::Parameters),
                    Cmd::Sketch(SketchCmd::Keys),
                ]),
                Small(&[Cmd::Sketch(SketchCmd::Relax), Cmd::Sketch(SketchCmd::RelaxMode)]),
            ],
        },
        Panel {
            title: "Format",
            main: false,
            items: &[Small(&[
                Cmd::Sketch(SketchCmd::Construction),
                Cmd::Sketch(SketchCmd::Centerline),
                Cmd::Sketch(SketchCmd::CenterPoint),
            ])],
        },
        Panel {
            title: "Exit",
            main: true,
            items: &[Large(Cmd::Sketch(SketchCmd::Finish))],
        },
    ]
};

pub(super) const ARTWORK: &[Panel] = &[
    Panel {
        title: "Import",
        main: true,
        items: &[Large(Cmd::Import), Large(Cmd::PictureWizard)],
    },
    Panel {
        title: "Picture",
        main: false,
        items: &[
            Large(Cmd::PictureTools),
            Small(&[t(Tool::CropRect), t(Tool::CropEllipse), t(Tool::CropPolygon)]),
            Small(&[Cmd::LoadPicture, Cmd::PastePicture, Cmd::EditPictureOutside]),
        ],
    },
    Panel {
        title: "Trace",
        main: true,
        items: &[
            Large(Cmd::TracePicture),
            Large(t(Tool::ClickStitch)),
            Small(&[
                Cmd::ClickAs(emb_art::click::ClickStitch::Fill),
                Cmd::ClickAs(emb_art::click::ClickStitch::FillNoHoles),
                Cmd::ClickAs(emb_art::click::ClickStitch::Satin),
            ]),
            Small(&[
                Cmd::ClickAs(emb_art::click::ClickStitch::CenterLine),
                Cmd::ClickAs(emb_art::click::ClickStitch::Outline),
            ]),
        ],
    },
    Panel {
        title: "Draw",
        main: false,
        items: &[
            Large(f(Flag::DrawVectors)),
            Small(&[t(Tool::Shape), t(Tool::Line), t(Tool::Freehand)]),
            Small(&[t(Tool::Rectangle), t(Tool::Ellipse), t(Tool::Star)]),
            Small(&[f(Flag::Vectors), f(Flag::DimVectors)]),
        ],
    },
    Panel {
        title: "Convert",
        main: true,
        items: &[
            Large(Cmd::Convert(emb_model::ConvertTo::Fill)),
            Small(&[
                Cmd::Convert(emb_model::ConvertTo::Satin),
                Cmd::Convert(emb_model::ConvertTo::Outline),
                Cmd::ToVector,
            ]),
            Small(&[Cmd::RecognizeObjects, Cmd::RecognizeOutlines, Cmd::VectorToSketch]),
            Small(&[Cmd::LetteringFromShapes, Cmd::ToCenterLine]),
        ],
    },
    Panel {
        title: "Combine Shapes",
        main: false,
        items: &[
            Large(Cmd::Shape(emb_model::ShapeOp::Weld)),
            Small(&[
                Cmd::Shape(emb_model::ShapeOp::Intersect),
                Cmd::Shape(emb_model::ShapeOp::Exclude),
                Cmd::Shape(emb_model::ShapeOp::Combine),
            ]),
            Small(&[
                Cmd::Shape(emb_model::ShapeOp::FrontMinusBack),
                Cmd::Shape(emb_model::ShapeOp::BackMinusFront),
            ]),
            Small(&[
                Cmd::Shape(emb_model::ShapeOp::Flatten),
                Cmd::Shape(emb_model::ShapeOp::Divide),
                Cmd::RemoveOverlaps,
            ]),
            Small(&[Cmd::Unlink]),
            Custom(shaping_options, &[]),
        ],
    },
    Panel {
        title: "Borders and Offsets",
        main: false,
        items: &[Large(Cmd::Borders), Large(Cmd::Offsets)],
    },
];

/// The stitch types, the direction of the stitches and the machine
/// functions (ADR 0253; before, they were on the Edit tab).
pub(super) const STITCHES: &[Panel] = &[
    Panel {
        title: "Stitch Types",
        main: true,
        items: &[
            Custom(stitch_types, &[]),
            Small(&[
                Cmd::Convert(emb_model::ConvertTo::Fill),
                Cmd::Convert(emb_model::ConvertTo::Satin),
                Cmd::Convert(emb_model::ConvertTo::Outline),
            ]),
        ],
    },
    Panel {
        title: "Direction",
        main: true,
        items: &[
            Large(t(Tool::StitchAngle)),
            Small(&[t(Tool::DirectionLine), Cmd::GuideLines, Cmd::FlorentineGuide]),
            Small(&[Cmd::SplitLines, Cmd::RippleGuide, t(Tool::PatternLayout)]),
            Small(&[Cmd::FlowFill]),
        ],
    },
    Panel {
        title: "Patterns and Colors",
        main: false,
        items: &[
            Large(Cmd::Motifs),
            Large(Cmd::Tartan),
            Large(Cmd::Gradient),
            Small(&[Cmd::ColumnBands, Cmd::Families, Cmd::MyPatterns]),
            Small(&[t(Tool::PlaceMotif)]),
        ],
    },
    Panel {
        title: "Machine Functions",
        main: false,
        items: &[
            Small(&[
                Cmd::Func(Func::Stop),
                Cmd::Func(Func::TrimAlways),
                Cmd::Func(Func::TrimNever),
            ]),
            Small(&[Cmd::Func(Func::TieIn), Cmd::Func(Func::TieOff)]),
        ],
    },
    Panel {
        title: "At the Stitch Cursor",
        main: false,
        items: &[
            Small(&[
                Cmd::AtStitch(AtStitch::Stop),
                Cmd::AtStitch(AtStitch::Trim),
                Cmd::AtStitch(AtStitch::Color),
            ]),
            Small(&[
                Cmd::AtStitch(AtStitch::EmptyStitches),
                Cmd::AtStitch(AtStitch::EmptyJumps),
                Cmd::AtStitch(AtStitch::Clear),
            ]),
            Small(&[
                Cmd::AtStitch(AtStitch::NeedleOut),
                Cmd::AtStitch(AtStitch::NeedleIn),
                Cmd::AtStitch(AtStitch::Object),
            ]),
        ],
    },
    Panel {
        title: "Clean Stitches",
        main: false,
        items: &[Large(Cmd::FixStitches), Large(Cmd::StitchCount)],
    },
];

pub(super) const EDIT: &[Panel] = &[
    Panel {
        title: "Clipboard",
        main: true,
        items: &[
            Large(Cmd::Paste),
            Small(&[Cmd::Cut, Cmd::Copy, Cmd::Duplicate]),
            Small(&[Cmd::PasteAfter, Cmd::PasteSpecial, Cmd::Delete]),
        ],
    },
    Panel {
        title: "Clipart",
        main: false,
        items: &[Large(Cmd::ClipartPanel), Small(&[Cmd::SaveClipart])],
    },
    Panel {
        title: "Select",
        main: true,
        items: &[
            Large(Cmd::SelectAll),
            Small(&[Cmd::SelectNext, Cmd::SelectPrev, Cmd::SelectAtCursor]),
            Custom(select_by, &[]),
        ],
    },
    Panel {
        title: "Split and Join",
        main: true,
        items: &[
            Large(t(Tool::Knife)),
            Small(&[Cmd::BreakApart, Cmd::Join, Cmd::SplitAtNeedle]),
            Small(&[Cmd::CloseGaps, t(Tool::TrimSegment)]),
        ],
    },
    Panel {
        title: "Holes and Outlines",
        main: false,
        items: &[
            Large(t(Tool::AddHole)),
            Small(&[Cmd::RemoveHoles, Cmd::FillHoles, Cmd::HoleFromOutline]),
            Small(&[Cmd::QuickSimplify, Cmd::Simplify, Cmd::CleanUp]),
            Small(&[Cmd::CornerRadius, Cmd::Envelope]),
        ],
    },
    Panel {
        title: "Repeat",
        main: false,
        items: &[Large(Cmd::CopyProperties), Large(Cmd::RepeatLast)],
    },
    Panel {
        title: "Lines and Columns",
        main: false,
        items: &[
            Small(&[Cmd::ContinueLine, Cmd::Redwork, Cmd::Branching]),
            Small(&[Cmd::CloseShape(false), Cmd::CloseShape(true), Cmd::Reverse]),
            Small(&[Cmd::SwapSides]),
        ],
    },
    Panel {
        title: "Scripts",
        main: false,
        items: &[Large(Cmd::Scripts)],
    },
];

pub(super) const ARRANGE: &[Panel] = &[
    Panel {
        title: "Transform",
        main: false,
        items: &[
            Small(&[Cmd::RotateCcw, Cmd::RotateCw, Cmd::Rotate180]),
            Small(&[Cmd::MirrorH, Cmd::MirrorV, Cmd::CenterInHoop]),
            Small(&[t(Tool::MirrorLine), t(Tool::RefPoints), t(Tool::RefLine)]),
            Custom(rotate_skew, &[]),
        ],
    },
    Panel {
        title: "Align",
        main: true,
        items: &[
            Small(&[
                Cmd::Align(Align::Left),
                Cmd::Align(Align::CenterX),
                Cmd::Align(Align::Right),
            ]),
            Small(&[
                Cmd::Align(Align::Top),
                Cmd::Align(Align::CenterY),
                Cmd::Align(Align::Bottom),
            ]),
        ],
    },
    Panel {
        title: "Space and Size",
        main: false,
        items: &[
            Small(&[Cmd::Space(true), Cmd::Space(false)]),
            Small(&[
                Cmd::SameSize(true, false),
                Cmd::SameSize(false, true),
                Cmd::SameSize(true, true),
            ]),
        ],
    },
    Panel {
        title: "Copies",
        main: false,
        items: &[
            Large(Cmd::Arrangements),
            Small(&[
                Cmd::MirrorMerge(true, false),
                Cmd::MirrorMerge(false, true),
                Cmd::MirrorMerge(true, true),
            ]),
            Small(&[Cmd::Reflect, Cmd::CopyAgain, f(Flag::CopyDrag)]),
        ],
    },
    Panel {
        title: "Group and Lock",
        main: false,
        items: &[Small(&[Cmd::Group, Cmd::Ungroup]), Small(&[Cmd::Lock, Cmd::UnlockAll])],
    },
    Panel {
        title: "Sew Order",
        main: true,
        items: &[
            Small(&[Cmd::ToStart, Cmd::BackOne, Cmd::ForwardOne]),
            Small(&[Cmd::ToEnd, Cmd::BackColor, Cmd::ForwardColor]),
            Small(&[Cmd::ClickOrder, Cmd::OptimizeColors, Cmd::GroupByColor]),
            Small(&[Cmd::OptimizeOrder, Cmd::CapOrder, Cmd::ClosestJoin]),
            Small(&[Cmd::QuickerToSew, f(Flag::JoinDrawn)]),
        ],
    },
];

pub(super) const COLOR: &[Panel] = &[
    Panel {
        title: "Threads",
        main: true,
        items: &[
            Large(Cmd::ThreadsPanel),
            Small(&[Cmd::RemoveUnused, Cmd::CycleColors, Cmd::SplitThread]),
        ],
    },
    Panel {
        title: "Thread Chart",
        main: true,
        items: &[
            Custom(chart_pick, &[]),
            Small(&[Cmd::MatchChart, Cmd::ThreadCharts, Cmd::ImportChart]),
        ],
    },
    Panel {
        title: "Colorways",
        main: false,
        items: &[
            Custom(colorway_pick, &[]),
            Small(&[Cmd::NewColorway, Cmd::DeleteColorway]),
        ],
    },
    Panel {
        title: "Fabric Color",
        main: false,
        items: &[Custom(background_pick, &[]), Large(Cmd::FabricPictures)],
    },
];

pub(super) const VIEW: &[Panel] = &[
    Panel {
        title: "Show",
        main: true,
        items: &[
            Custom(look_column, &[f(Flag::Artwork), f(Flag::Stitches), f(Flag::ThreadLook)]),
            Small(&[f(Flag::Jumps), f(Flag::NeedlePoints), f(Flag::Functions)]),
            Small(&[f(Flag::AppliqueFabric), f(Flag::Vectors), f(Flag::DimVectors)]),
            Small(&[f(Flag::Density), f(Flag::Parts)]),
        ],
    },
    // Also on the View tab: the user looks here first to change the
    // fabric under the design (owner request of 2026-12-10).
    Panel {
        title: "Fabric",
        main: false,
        items: &[Custom(fabric_column, &[Cmd::Fabric])],
    },
    Panel {
        title: "Check",
        main: false,
        items: &[
            Large(f(Flag::Tilt)),
            Small(&[Cmd::TiltWindow, f(Flag::Magnifier), Cmd::Compare3d]),
            Small(&[f(Flag::BeforeAfter), f(Flag::ShowThrough), f(Flag::HighThread)]),
            Small(&[f(Flag::TravelShows)]),
            Custom(light_column, &[]),
        ],
    },
    Panel {
        title: "Stitch Cursor",
        main: true,
        items: &[
            Large(f(Flag::Player)),
            Large(f(Flag::StitchCursor)),
            Large(Cmd::StitchListPanel),
            Custom(cursor_tools, &[Cmd::CenterAtCursor]),
        ],
    },
    Panel {
        title: "Filter",
        main: false,
        items: &[
            Small(&[Cmd::ShowSelectedColors, Cmd::HideOthers, Cmd::HideSelected]),
            Custom(show_colors, &[Cmd::ShowAll]),
        ],
    },
    Panel {
        title: "Zoom",
        main: true,
        items: &[
            Large(Cmd::ZoomExtents),
            Large(Cmd::ZoomDesign),
            Small(&[Cmd::ZoomIn, Cmd::ZoomOut, Cmd::Zoom100]),
            Small(&[Cmd::ZoomHoop, Cmd::ZoomSelection, t(Tool::Zoom)]),
            Custom(
                views_column,
                &[
                    f(Flag::Overview),
                    f(Flag::SplitView),
                    Cmd::NewView,
                    Cmd::OtherDesign,
                    Cmd::PreviousView,
                ],
            ),
            Custom(zoom_factor, &[Cmd::ZoomTwice(false), Cmd::ZoomTwice(true)]),
        ],
    },
    Panel {
        title: "Workspace",
        main: false,
        items: &[
            Small(&[f(Flag::Grid), f(Flag::Rulers), t(Tool::Measure)]),
            Small(&[t(Tool::ConstructionLine), t(Tool::ConstructionPoint)]),
            Small(&[f(Flag::SnapGrid), f(Flag::SnapGuides), f(Flag::SnapObjects)]),
            Custom(
                pointer_column,
                &[
                    f(Flag::Crosshair),
                    f(Flag::SnapX),
                    f(Flag::SnapY),
                    f(Flag::EdgeScroll),
                    Cmd::RulerZeroAtSelection,
                    Cmd::ResetRulerZero,
                ],
            ),
            Custom(
                workspace_more,
                &[Cmd::RemoveGuides, f(Flag::DarkMode), Cmd::ResetPanels],
            ),
            Large(Cmd::Options),
        ],
    },
];

/// The machine, the hoop, the hoopings of a large design, the fabric and
/// the repeats (ADR 0253).
pub(super) const HOOP: &[Panel] = &[
    Panel {
        title: "Machine and Hoop",
        main: true,
        items: &[
            Custom(machine_hoop, &[]),
            Small(&[Cmd::SewTimes, Cmd::Needles, Cmd::MyMachines]),
        ],
    },
    Panel {
        title: "Hoop",
        main: true,
        items: &[
            Large(Cmd::AutoHoop),
            Large(Cmd::RotateDesign),
            Small(&[Cmd::TurnHoopLeft, Cmd::TurnHoopRight, f(Flag::Hoop)]),
            Small(&[Cmd::MyHoops, Cmd::HoopOptions, Cmd::HoopTemplate]),
        ],
    },
    Panel {
        title: "Fabric and Styles",
        main: true,
        items: &[
            Large(Cmd::Fabric),
            Small(&[Cmd::MakeCurrent, Cmd::ApplyCurrent, Cmd::StylesPanel]),
            Custom(style_picker, &[]),
            Custom(favorites, &[]),
        ],
    },
    Panel {
        title: "Hooping",
        main: false,
        items: &[
            Large(f(Flag::HoopingMode)),
            Large(Cmd::AutoLayout),
            Small(&[Cmd::AddHooping, Cmd::TurnHooping, Cmd::DeleteHooping]),
            Small(&[Cmd::DrawSplit, Cmd::DeleteSplit, Cmd::ClearHoopings]),
            Large(Cmd::PreviewHoopings),
            Large(Cmd::OutputHoopings),
        ],
    },
    Panel {
        title: "Hooping Options",
        main: false,
        items: &[Custom(hooping_options, &[])],
    },
    Panel {
        title: "Repeats",
        main: false,
        items: &[Large(Cmd::RepeatsWindow), Small(&[f(Flag::Repeats), Cmd::MakeRepeats])],
    },
];

/// Everything that leaves the program: machine files, prints, orders and
/// the pictures of the product (ADR 0253).
pub(super) const OUTPUT: &[Panel] = &[
    Panel {
        title: "Machine File",
        main: true,
        items: &[
            Large(Cmd::Export),
            Large(Cmd::SendToUsb),
            Large(Cmd::OutputDesign),
            Small(&[Cmd::OutputNow, Cmd::BatchOutput]),
            Small(&[Cmd::SendToUsbChoose, Cmd::SendByEmail]),
        ],
    },
    Panel {
        title: "Print",
        main: true,
        items: &[
            Large(Cmd::PrintPreview),
            Large(Cmd::ReportSettings),
            Large(Cmd::TestSwatches),
        ],
    },
    Panel {
        title: "Other Files",
        main: false,
        items: &[
            Large(Cmd::SavePicture),
            Small(&[Cmd::ExportSvg, Cmd::ExportOutlines, Cmd::ExportInkstitch]),
        ],
    },
    Panel {
        title: "Orders",
        main: false,
        items: &[
            Large(Cmd::OrderDetails),
            Large(Cmd::Quote),
            Large(Cmd::ThreadStock),
            Large(Cmd::CompareMachines),
        ],
    },
    Panel {
        title: "Product",
        main: false,
        items: &[
            Large(Cmd::ProductWindow),
            Large(Cmd::Turntable),
            Small(&[f(Flag::Product), Cmd::TurnProduct, Cmd::SaveDecoration]),
        ],
    },
];

pub(super) fn hooping_options(ui: &mut egui::Ui, st: &mut AppState, _s: &SelInfo) {
    crate::hooping::options(ui, st);
}

// ---- Simple mode (P10 Milestone 5): the tools of the patch and lettering tasks, large. ----

pub(super) const S_DIGITIZE: &[Panel] = &[
    Panel {
        title: "Select",
        main: false,
        items: &[Large(t(Tool::Select)), Large(t(Tool::Reshape))],
    },
    Panel {
        title: "Draw",
        main: false,
        items: &[
            Large(t(Tool::Line)),
            Large(t(Tool::Shape)),
            Large(t(Tool::Column)),
            Large(t(Tool::Rectangle)),
            Large(t(Tool::Ellipse)),
            Large(t(Tool::Applique)),
        ],
    },
    Panel {
        title: "Picture",
        main: false,
        items: &[Large(Cmd::PictureWizard)],
    },
    Panel {
        title: "Color",
        main: true,
        items: &[Large(Cmd::ThreadsPanel)],
    },
];

pub(super) const S_LETTERING: &[Panel] = &[
    Panel {
        title: "Lettering",
        main: false,
        items: &[Large(t(Tool::Lettering)), Large(Cmd::Fonts)],
    },
    Panel {
        title: "Personalize",
        main: false,
        items: &[Large(Cmd::Monogram), Large(Cmd::TeamNames), Large(Cmd::Kiosk)],
    },
];

pub(super) const S_EDIT: &[Panel] = &[
    Panel {
        title: "Clipboard",
        main: false,
        items: &[
            Large(Cmd::Paste),
            Large(Cmd::Copy),
            Large(Cmd::Cut),
            Large(Cmd::Duplicate),
            Large(Cmd::Delete),
        ],
    },
    Panel {
        title: "Arrange",
        main: false,
        items: &[
            Large(Cmd::RotateCw),
            Large(Cmd::MirrorH),
            Large(Cmd::CenterInHoop),
            Large(Cmd::SelectAll),
        ],
    },
];

pub(super) const S_VIEW: &[Panel] = &[
    Panel {
        title: "Show",
        main: false,
        items: &[Large(f(Flag::ThreadLook)), Large(f(Flag::Player))],
    },
    Panel {
        title: "Zoom",
        main: false,
        items: &[
            Large(Cmd::ZoomExtents),
            Large(Cmd::ZoomDesign),
            Large(Cmd::ZoomHoop),
            Large(Cmd::ZoomIn),
            Large(Cmd::ZoomOut),
        ],
    },
    Panel {
        title: "Mode",
        main: false,
        items: &[Large(f(Flag::SimpleMode))],
    },
];

pub(super) const S_HOOP: &[Panel] = &[
    Panel {
        title: "Machine and Hoop",
        main: true,
        items: &[Custom(machine_hoop, &[]), Large(Cmd::AutoHoop)],
    },
    Panel {
        title: "Fabric",
        main: false,
        items: &[Large(Cmd::Fabric)],
    },
];

pub(super) const S_OUTPUT: &[Panel] = &[
    Panel {
        title: "Machine File",
        main: true,
        items: &[Large(Cmd::Export), Large(Cmd::SendToUsb), Large(Cmd::OutputDesign)],
    },
    Panel {
        title: "Print",
        main: false,
        items: &[Large(Cmd::PrintPreview)],
    },
];

pub(super) const HELP: &[Panel] = &[
    Panel {
        title: "Help",
        main: true,
        items: &[
            Large(Cmd::HelpContents),
            Large(Cmd::FindCommand),
            Large(Cmd::Samples),
            Large(Cmd::StartPage),
            Small(&[
                Cmd::KeyboardShortcuts,
                Cmd::ChangeShortcuts,
                Cmd::HelpTopic("troubleshooting"),
            ]),
            Large(Cmd::SewOutProblem),
            Small(&[Cmd::HelpTopic("whats-new"), Cmd::CheckUpdates, Cmd::About]),
        ],
    },
    Panel {
        title: "Mode",
        main: false,
        items: &[Large(f(Flag::SimpleMode))],
    },
    Panel {
        title: "Tutorials",
        main: true,
        items: &[
            Large(Cmd::HelpTopic(crate::help::TUTORIALS_ID)),
            Small(&[
                Cmd::HelpTopic("tutorial-first-design"),
                Cmd::HelpTopic("tutorial-to-machine"),
                Cmd::HelpTopic("tutorial-patch"),
            ]),
            Small(&[
                Cmd::HelpTopic("tutorial-lettering"),
                Cmd::HelpTopic("tutorial-applique"),
                Cmd::HelpTopic("tutorial-towel"),
            ]),
            Small(&[
                Cmd::HelpTopic("tutorial-hooping"),
                Cmd::HelpTopic("tutorial-lace"),
                Cmd::HelpTopic("tutorial-output"),
            ]),
        ],
    },
];

/// All commands of the full ribbon (also in simple mode), with their tab
/// and panel title, in ribbon order (a command can be in two panels).
pub fn all_commands() -> Vec<(Cmd, RibbonTab, &'static str)> {
    // The quick-access buttons next to the File button first.
    let mut out: Vec<(Cmd, RibbonTab, &'static str)> = QUICK
        .iter()
        .map(|c| (*c, RibbonTab::Digitize, tr("Quick access")))
        .collect();
    for tab in RibbonTab::ALL {
        for p in tab.panels() {
            for item in p.items {
                match item {
                    Large(c) => out.push((*c, tab, p.title)),
                    Small(cs) | Custom(_, cs) => out.extend(cs.iter().map(|c| (*c, tab, p.title))),
                }
            }
        }
    }
    out
}

/// The commands next to the File button.
pub(super) const QUICK: [Cmd; 5] = [Cmd::New, Cmd::Open, Cmd::Save, Cmd::Undo, Cmd::Redo];
