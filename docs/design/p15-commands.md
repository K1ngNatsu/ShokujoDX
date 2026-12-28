# The commands of the web version

Date: 2026-12-28. `tools/web-commands.mjs` runs each command of the program in
Chromium with a design of 40 objects that are all selected, and writes the
table: 432 commands, 286 work, 11 ask for a file, 5 give a download, 2 are
for the desktop only, 128 are off with this design (they need an object of
another kind), none fails.

A page does not show the commands that are for the desktop only (`Cmd::here`).
"Works" says that the command ran and the page went on; it does not say that
a person looked at each result.

| Command | Id | In the browser |
| --- | --- | --- |
| A Lace Ornament | `HelpTopic("tutorial-lace")` | Works |
| A Monogram on a Towel | `HelpTopic("tutorial-towel")` | Works |
| A Name on an Arc | `HelpTopic("tutorial-lettering")` | Works |
| A Patch from a Picture | `HelpTopic("tutorial-patch")` | Works |
| About | `About` | Works |
| Across | `Space(true)` | Works |
| Add Hole | `Tool(AddHole)` | Works |
| Add Hooping | `AddHooping` | Off with the test design |
| All Tutorials | `HelpTopic("tutorials")` | Works |
| Alphabets | `Alphabets` | Works |
| Always Trim | `Func(TrimAlways)` | Works |
| An Appliqué | `HelpTopic("tutorial-applique")` | Works |
| Angle | `Tool(StitchAngle)` | Works |
| Appliqué | `Tool(Applique)` | Works |
| Appliqué Fabric | `Toggle(AppliqueFabric)` | Works |
| Appliqué from Selection | `AppliqueFromSelection` | Works |
| Apply Current | `ApplyCurrent` | Works |
| Arrangements | `Arrangements` | Works |
| Artwork | `Toggle(Artwork)` | Works |
| At Stitch Cursor | `SelectAtCursor` | Off with the test design |
| Auto Hoop | `AutoHoop` | Works |
| Auto Layout | `AutoLayout` | Works |
| Automatic Dimensions | `Sketch(AutoDimension)` | Off with the test design |
| Back Minus Front | `Shape(BackMinusFront)` | Works |
| Back One | `BackOne` | Works |
| Back One Color | `BackColor` | Works |
| Back to Original | `BackToOriginal` | Off with the test design |
| Backdrop Picture | `LoadPicture` | Works: asks for a file (upload) |
| Backstitch | `Tool(Backstitch)` | Works |
| Badge Lettering | `BadgeLettering` | Works |
| Bands | `ColumnBands` | Works |
| Batch Output | `BatchOutput` | Works: asks for a file (upload) |
| Before and After | `Toggle(BeforeAfter)` | Works |
| Bend Rows | `FlorentineGuide` | Off with the test design |
| Blends | `Blends` | Works |
| Border | `Borders` | Works |
| Bottom | `Align(Bottom)` | Works |
| Branching | `Branching` | Works |
| Break Apart | `BreakApart` | Works |
| Buttonholes | `Buttonholes` | Works |
| By Click Order | `ClickOrder` | Works |
| Cap Order | `CapOrder` | Works |
| Center | `Align(CenterX)` | Works |
| Center Arc | `Sketch(Tool(ArcCenter))` | Off with the test design |
| Center Line | `ClickAs(CenterLine)` | Off with the test design |
| Center Line to Stones | `ToStonesCenter` | Works |
| Center Point | `Sketch(CenterPoint)` | Off with the test design |
| Center Rectangle | `Sketch(Tool(RectCenter))` | Off with the test design |
| Center at Stitch | `CenterAtCursor` | Off with the test design |
| Center in Hoop | `CenterInHoop` | Works |
| Centerline | `Sketch(Centerline)` | Off with the test design |
| Chamfer | `Sketch(Tool(Chamfer))` | Off with the test design |
| Change Color Here | `AtStitch(Color)` | Off with the test design |
| Change Shortcuts | `ChangeShortcuts` | Works |
| Characters | `Characters` | Works |
| Chart | `CrossChart` | Off with the test design |
| Check for Updates | `CheckUpdates` | Works |
| Circle | `Sketch(Tool(Circle))` | Off with the test design |
| Circular Pattern | `Sketch(Tool(CircularPattern))` | Off with the test design |
| Clean Up | `CleanUp` | Works |
| Click Fill | `ClickAs(Fill)` | Off with the test design |
| Click Outline | `ClickAs(Outline)` | Off with the test design |
| Click Satin | `ClickAs(Satin)` | Off with the test design |
| Click to Stitch | `Tool(ClickStitch)` | Off with the test design |
| Clipart | `ClipartPanel` | Works |
| Close | `Close` | Works |
| Close All | `CloseAll` | Works |
| Close Gaps | `CloseGaps` | Off with the test design |
| Close Shape | `CloseShape(false)` | Off with the test design |
| Close with Curve | `CloseShape(true)` | Off with the test design |
| Closest Join | `ClosestJoin` | Works |
| Coincident | `Sketch(Tool(Constrain(Coincident)))` | Off with the test design |
| Collinear | `Sketch(Tool(Constrain(Collinear)))` | Off with the test design |
| Column | `Tool(Column)` | Works |
| Column Pairs | `Tool(ColumnB)` | Works |
| Combine | `Shape(Combine)` | Off with the test design |
| Combine Appliqué | `CombineApplique` | Off with the test design |
| Compare 3D | `Compare3d` | Works |
| Compare Machines | `CompareMachines` | Works |
| Concentric | `Sketch(Tool(Constrain(Concentric)))` | Off with the test design |
| Construction | `Sketch(Construction)` | Off with the test design |
| Construction Line | `Tool(ConstructionLine)` | Works |
| Construction Point | `Tool(ConstructionPoint)` | Works |
| Continue Line | `ContinueLine` | Off with the test design |
| Copy | `Copy` | Works |
| Copy | `Sketch(Tool(Copy))` | Off with the test design |
| Copy Again | `CopyAgain` | Works |
| Copy Properties | `CopyProperties` | Works |
| Copy with Drag | `Toggle(CopyDrag)` | Works |
| Corner Radius | `CornerRadius` | Works |
| Crop Box | `Tool(CropRect)` | Off with the test design |
| Crop Oval | `Tool(CropEllipse)` | Off with the test design |
| Crop Shape | `Tool(CropPolygon)` | Off with the test design |
| Cross Stitch | `Tool(CrossStitch)` | Works |
| Crosshair | `Toggle(Crosshair)` | Works |
| Cut | `Cut` | Works |
| Cutter File | `CutterFile` | Off with the test design |
| Cutwork | `Cutwork` | Works |
| Cycle Colors | `CycleColors` | Works |
| Dark Mode | `Toggle(DarkMode)` | Works |
| Data in This Browser | `BrowserData` | Works |
| Delete | `Delete` | Works |
| Delete | `DeleteHooping` | Off with the test design |
| Delete Colorway | `DeleteColorway` | Off with the test design |
| Density Map | `Toggle(Density)` | Works |
| Design Library | `Library` | Works |
| Dim Vectors | `Toggle(DimVectors)` | Works |
| Dimension | `Sketch(Tool(Dimension))` | Off with the test design |
| Direction Line | `Tool(DirectionLine)` | Works |
| Divide | `Shape(Divide)` | Works |
| Down | `Space(false)` | Works |
| Draw Artwork | `Toggle(DrawVectors)` | Works |
| Duplicate | `Duplicate` | Works |
| Edit in Another Program | `EditPictureOutside` | Off with the test design |
| Ellipse | `Tool(Ellipse)` | Works |
| Empty Jumps | `AtStitch(EmptyJumps)` | Off with the test design |
| Empty Stitches | `AtStitch(EmptyStitches)` | Off with the test design |
| Envelope | `Envelope` | Works |
| Equal | `Sketch(Tool(Constrain(Equal)))` | Off with the test design |
| Erase Cells | `Tool(CrossErase)` | Works |
| Exclude | `Shape(Exclude)` | Works |
| Export | `Export` | Works |
| Export Outlines | `ExportOutlines` | Works: gives a download |
| Export SVG | `ExportSvg` | Works: gives a download |
| Export for Ink/Stitch | `ExportInkstitch` | Works: gives a download |
| Extend | `Sketch(Tool(Extend))` | Off with the test design |
| Fabric | `Fabric` | Works |
| Fabric Pictures | `FabricPictures` | Works |
| Fabric Shows Through | `Toggle(ShowThrough)` | Works |
| Families | `Families` | Works |
| Fewer Color Changes | `OptimizeColors` | Works |
| Fill Between Lines | `FlowFill` | Off with the test design |
| Fill Holes | `FillHoles` | Off with the test design |
| Fill Shape | `Tool(Shape)` | Works |
| Fill with Fabric | `Tool(FabricFill)` | Works |
| Fill with Holes | `Tool(ComplexFill)` | Works |
| Fill with Stones | `ToStonesFill` | Works |
| Fill, No Holes | `ClickAs(FillNoHoles)` | Off with the test design |
| Fillet | `Sketch(Tool(Fillet))` | Off with the test design |
| Find a Command | `FindCommand` | Works |
| Finish Sketch | `Sketch(Finish)` | Off with the test design |
| Fix | `Sketch(Tool(Constrain(Fix)))` | Off with the test design |
| Fix Stitches | `FixStitches` | Off with the test design |
| Fixed-Width Column | `Tool(ColumnC)` | Works |
| Flatten | `Shape(Flatten)` | Works |
| Follow Lines | `GuideLines` | Off with the test design |
| Font Test Sheet | `FontTestSheet` | Works |
| Fonts | `Fonts` | Works |
| Forward One | `ForwardOne` | Works |
| Forward One Color | `ForwardColor` | Works |
| Free Shape | `Tool(FreeShape)` | Works |
| Freehand | `Tool(Freehand)` | Works |
| Front Minus Back | `Shape(FrontMinusBack)` | Works |
| Gradient | `Gradient` | Works |
| Grid | `Toggle(Grid)` | Works |
| Group | `Group` | Works |
| Group by Color | `GroupByColor` | Works |
| Help | `HelpContents` | Works |
| Hide Others | `HideOthers` | Works |
| Hide Selected | `HideSelected` | Works |
| High Thread | `Toggle(HighThread)` | Works |
| Hole from Outline | `HoleFromOutline` | Works |
| Hoop Options | `HoopOptions` | Works |
| Hoop Template | `HoopTemplate` | Works: gives a download |
| Hooping Mode | `Toggle(HoopingMode)` | Works |
| Horizontal | `Sketch(Tool(Constrain(Horizontal)))` | Off with the test design |
| Import | `Import` | Works: asks for a file (upload) |
| Import Artwork | `ImportSvg` | Works: asks for a file (upload) |
| Import Chart | `ImportChart` | Works: asks for a file (upload) |
| Import as Lines | `ImportSvgLines` | Works: asks for a file (upload) |
| Import as Vectors | `ImportSvgVectors` | Works: asks for a file (upload) |
| Insert Stitches | `InsertMachineFile` | Works: asks for a file (upload) |
| Intersect | `Shape(Intersect)` | Works |
| Join | `Join` | Works |
| Join While Drawing | `Toggle(JoinDrawn)` | Works |
| Jumps | `Toggle(Jumps)` | Works |
| Kerning | `Kerning` | Works |
| Keyboard Designs | `KeyboardDesigns` | Works |
| Keyboard Shortcuts | `KeyboardShortcuts` | Works |
| Knife | `Tool(Knife)` | Works |
| Lasso | `Tool(Lasso)` | Works |
| Laydown | `Laydown` | Works |
| Left | `Align(Left)` | Works |
| Lettering | `Tool(Lettering)` | Works |
| Lettering Kiosk | `Kiosk` | Works |
| Lettering from Shapes | `LetteringFromShapes` | Works |
| Lettering on Line | `LetteringOnLine` | Off with the test design |
| Line | `Tool(Line)` | Works |
| Line | `Sketch(Tool(Line))` | Off with the test design |
| Line Select | `Tool(LineSelect)` | Works |
| Lock | `Lock` | Works |
| Machine Settings | `SewTimes` | Works |
| Magnifier | `Toggle(Magnifier)` | Works |
| Make Current | `MakeCurrent` | Works |
| Make Letters Again | `MakeLettersAgain` | Off with the test design |
| Make Repeats | `MakeRepeats` | Off with the test design |
| Match to Chart | `MatchChart` | Works |
| Measure | `Tool(Measure)` | Works |
| Merge Fabric Pieces | `MergePieces` | Off with the test design |
| Middle | `Align(CenterY)` | Works |
| Midpoint | `Sketch(Tool(Constrain(Midpoint)))` | Off with the test design |
| Mirror | `Sketch(Tool(Mirror))` | Off with the test design |
| Mirror Below | `MirrorMerge(false, true)` | Works |
| Mirror Both | `MirrorMerge(true, true)` | Works |
| Mirror Left-Right | `MirrorH` | Works |
| Mirror Line | `Tool(MirrorLine)` | Works |
| Mirror Right | `MirrorMerge(true, false)` | Works |
| Mirror Up-Down | `MirrorV` | Works |
| Monogram | `Monogram` | Works |
| Motifs | `Motifs` | Works |
| Move | `Sketch(Tool(Move))` | Off with the test design |
| My Assets | `Assets` | Works |
| My Hoops | `MyHoops` | Works |
| My Machines | `MyMachines` | Works |
| My Patterns | `MyPatterns` | Works |
| Needle In | `AtStitch(NeedleIn)` | Off with the test design |
| Needle Out | `AtStitch(NeedleOut)` | Off with the test design |
| Needle Points | `Toggle(NeedlePoints)` | Works |
| Needles | `Needles` | Works |
| Never Trim | `Func(TrimNever)` | Works |
| New | `New` | Works |
| New Colorway | `NewColorway` | Works |
| New View | `NewView` | Works |
| New from Template | `NewFromTemplate` | Works |
| Next | `SelectNext` | Works |
| Offset | `Sketch(Tool(Offset))` | Off with the test design |
| Offsets | `Offsets` | Works |
| On Curve | `Sketch(Tool(Constrain(OnCurve)))` | Off with the test design |
| Only These Colors | `ShowSelectedColors` | Works |
| Open | `Open` | Works: asks for a file (upload) |
| Options | `Options` | Works |
| Order Details | `OrderDetails` | Works |
| Other Design | `OtherDesign` | Off with the test design |
| Outline to Stones | `ToStonesRun` | Works |
| Output Design | `OutputDesign` | Works |
| Output Hoopings | `OutputHoopings` | Off with the test design |
| Output Now | `OutputNow` | Works |
| Overview | `Toggle(Overview)` | Works |
| Parallel | `Sketch(Tool(Constrain(Parallel)))` | Off with the test design |
| Parameters | `Sketch(Parameters)` | Off with the test design |
| Parametric Sketch | `StartSketch` | Works |
| Paste | `Paste` | Off with the test design |
| Paste After Selected | `PasteAfter` | Works |
| Paste Picture | `PastePicture` | Works |
| Paste Special | `PasteSpecial` | Works |
| Pattern Layout | `Tool(PatternLayout)` | Off with the test design |
| Pattern Sheet | `PatternSheet` | Off with the test design |
| Perpendicular | `Sketch(Tool(Constrain(Perpendicular)))` | Off with the test design |
| Picture Tools | `PictureTools` | Off with the test design |
| Picture on Product | `SaveDecoration` | Off with the test design |
| Picture to Cross Stitch | `PictureToCross` | Works: asks for a file (upload) |
| Picture to Design | `PictureWizard` | Works: asks for a file (upload) |
| Place Motif | `Tool(PlaceMotif)` | Works |
| Point | `Sketch(Tool(Point))` | Off with the test design |
| Poly Select | `Tool(PolySelect)` | Works |
| Polygon | `Sketch(Tool(Polygon))` | Off with the test design |
| Preview Hoopings | `PreviewHoopings` | Off with the test design |
| Previous | `SelectPrev` | Works |
| Previous View | `PreviousView` | Works |
| Print Preview | `PrintPreview` | Works |
| Product | `ProductWindow` | Works |
| Production Output | `HelpTopic("tutorial-output")` | Works |
| Puff | `Puff` | Works |
| Questions and Problems | `HelpTopic("troubleshooting")` | Works |
| Quick Simplify | `QuickSimplify` | Works |
| Quicker to Sew | `QuickerToSew` | Works |
| Quilting | `Quilting` | Works |
| Quote | `Quote` | Works |
| Recognize Objects | `RecognizeObjects` | Off with the test design |
| Recognize Outlines | `RecognizeOutlines` | Off with the test design |
| Rectangle | `Tool(Rectangle)` | Works |
| Rectangle | `Sketch(Tool(Rectangle))` | Off with the test design |
| Rectangular Pattern | `Sketch(Tool(RectPattern))` | Off with the test design |
| Redo | `Redo` | Off with the test design |
| Redwork | `Redwork` | Off with the test design |
| Ref Line | `Tool(RefLine)` | Works |
| Ref Points | `Tool(RefPoints)` | Works |
| Reflect | `Reflect` | Works |
| Regions | `Sketch(Tool(Regions))` | Off with the test design |
| Relax | `Sketch(Relax)` | Off with the test design |
| Relax Mode | `Sketch(RelaxMode)` | Off with the test design |
| Remove Functions Here | `AtStitch(Clear)` | Off with the test design |
| Remove Guides | `RemoveGuides` | Off with the test design |
| Remove Holes | `RemoveHoles` | Off with the test design |
| Remove Hoopings | `ClearHoopings` | Off with the test design |
| Remove Overlaps | `RemoveOverlaps` | Works |
| Remove Split Lines | `DeleteSplit` | Off with the test design |
| Remove Unused | `RemoveUnused` | Works |
| Repeat | `RepeatLast` | Works |
| Repeats | `RepeatsWindow` | Works |
| Report Settings | `ReportSettings` | Works |
| Reset the Panels | `ResetPanels` | Works |
| Reshape | `Tool(Reshape)` | Works |
| Reverse Direction | `Reverse` | Works |
| Rhinestones | `Toggle(Stones)` | Works |
| Right | `Align(Right)` | Works |
| Ring | `Tool(Ring)` | Works |
| Ripple Guide | `RippleGuide` | Off with the test design |
| Rotate | `Sketch(Tool(Rotate))` | Off with the test design |
| Rotate 180° | `Rotate180` | Works |
| Rotate 90° Left | `RotateCcw` | Works |
| Rotate 90° Right | `RotateCw` | Works |
| Rotate Design | `RotateDesign` | Works |
| Round Rect | `Tool(RoundRect)` | Works |
| Ruler Zero at Hoop Center | `ResetRulerZero` | Off with the test design |
| Ruler Zero at Selection | `RulerZeroAtSelection` | Works |
| Rulers | `Toggle(Rulers)` | Works |
| Same Height | `SameSize(false, true)` | Works |
| Same Size | `SameSize(true, true)` | Works |
| Same Width | `SameSize(true, false)` | Works |
| Save | `Save` | Works: gives a download |
| Save As | `SaveAs` | Works |
| Save Picture | `SavePicture` | Works |
| Save as Clipart | `SaveClipart` | Works |
| Save as Template | `SaveAsTemplate` | Works |
| Scale | `Sketch(Tool(Scale))` | Off with the test design |
| Scripts | `Scripts` | Works |
| Scroll at Edge | `Toggle(EdgeScroll)` | Works |
| Section Line | `Tool(Sections)` | Works |
| Select | `Tool(Select)` | Works |
| Select | `Sketch(Tool(Select))` | Off with the test design |
| Select All | `SelectAll` | Works |
| Send by Email | `SendByEmail` | Works |
| Send to Another Stick | `SendToUsbChoose` | Desktop only: says so |
| Send to USB | `SendToUsb` | Desktop only: says so |
| Sew Objects Here | `AtStitch(Object)` | Off with the test design |
| Shape Library | `Tool(LibraryShape)` | Works |
| Shortest Order | `OptimizeOrder` | Works |
| Show All | `ShowAll` | Works |
| Show Hoop | `Toggle(Hoop)` | Works |
| Show Product | `Toggle(Product)` | Works |
| Show Repeats | `Toggle(Repeats)` | Works |
| Simple Mode | `Toggle(SimpleMode)` | Works |
| Simplify | `Simplify` | Works |
| Single Stitches | `Tool(Manual)` | Works |
| Sketch Keys | `Sketch(Keys)` | Off with the test design |
| Slot | `Sketch(Tool(Slot))` | Off with the test design |
| Smart Drawing | `Tool(SmartDraw)` | Works |
| Smart Fill | `Tool(SmartFill)` | Works |
| Snap in X Only | `Toggle(SnapX)` | Works |
| Snap in Y Only | `Toggle(SnapY)` | Works |
| Snap to Grid | `Toggle(SnapGrid)` | Works |
| Snap to Guides | `Toggle(SnapGuides)` | Works |
| Snap to Objects | `Toggle(SnapObjects)` | Works |
| Spline | `Sketch(Tool(Spline))` | Off with the test design |
| Split | `Sketch(Tool(Split))` | Off with the test design |
| Split Line | `DrawSplit` | Off with the test design |
| Split Lines | `SplitLines` | Off with the test design |
| Split Thread | `SplitThread` | Works |
| Split View | `Toggle(SplitView)` | Works |
| Split at Needle | `SplitAtNeedle` | Off with the test design |
| Star | `Tool(Star)` | Works |
| Start Page | `StartPage` | Works |
| Stitch Count | `StitchCount` | Off with the test design |
| Stitch Cursor | `Toggle(StitchCursor)` | Works |
| Stitch List | `StitchListPanel` | Works |
| Stitch Parts | `Toggle(Parts)` | Works |
| Stitch Player | `Toggle(Player)` | Works |
| Stitches | `Toggle(Stitches)` | Works |
| Stone | `Tool(Stone)` | Works |
| Stone Fill | `Tool(StoneFill)` | Works |
| Stone Run | `Tool(StoneRun)` | Works |
| Stop After | `Func(Stop)` | Works |
| Stop Here | `AtStitch(Stop)` | Off with the test design |
| Stretch | `Sketch(Tool(Stretch))` | Off with the test design |
| Styles | `StylesPanel` | Works |
| Swap Sides | `SwapSides` | Works |
| Symmetric | `Sketch(Tool(Constrain(Symmetric)))` | Off with the test design |
| Tangent | `Sketch(Tool(Constrain(Tangent)))` | Off with the test design |
| Tangent Arc | `Sketch(Tool(ArcTangent))` | Off with the test design |
| Tangent Circle | `Sketch(Tool(TangentCircle))` | Off with the test design |
| Tartan | `Tartan` | Works |
| Team Names | `TeamNames` | Works |
| Template | `StoneTemplate` | Off with the test design |
| Template Marks | `TemplateMarks` | Off with the test design |
| Test Swatches | `TestSwatches` | Works |
| Thread Charts | `ThreadCharts` | Works |
| Thread Look | `Toggle(ThreadLook)` | Works |
| Thread Stock | `ThreadStock` | Works |
| Threads | `ThreadsPanel` | Works |
| Three-Point Arc | `Sketch(Tool(Arc3))` | Off with the test design |
| Three-Point Center Rectangle | `Sketch(Tool(RectCenter3))` | Off with the test design |
| Three-Point Rectangle | `Sketch(Tool(Rect3))` | Off with the test design |
| Tie-In | `Func(TieIn)` | Works |
| Tie-Off | `Func(TieOff)` | Works |
| Tilt View | `Toggle(Tilt)` | Works |
| Tilt Window | `TiltWindow` | Works |
| To Appliqué | `ConvertToApplique` | Works |
| To Center Line | `ToCenterLine` | Works |
| To Cross Stitch | `ConvertToCross` | Works |
| To End | `ToEnd` | Works |
| To Fill | `Convert(Fill)` | Works |
| To Outline | `Convert(Outline)` | Works |
| To Satin | `Convert(Satin)` | Works |
| To Single Stones | `ToSingleStones` | Off with the test design |
| To Start | `ToStart` | Works |
| To Vector | `ToVector` | Works |
| To the Machine | `HelpTopic("tutorial-to-machine")` | Works |
| Top | `Align(Top)` | Works |
| Trace Picture | `TracePicture` | Off with the test design |
| Travel That Shows | `Toggle(TravelShows)` | Works |
| Trim | `Sketch(Tool(Trim))` | Off with the test design |
| Trim Here | `AtStitch(Trim)` | Off with the test design |
| Trim Segment | `Tool(TrimSegment)` | Works |
| Trims and Colors | `Toggle(Functions)` | Works |
| Turn Hoop Left | `TurnHoopLeft` | Works |
| Turn Hoop Right | `TurnHoopRight` | Works |
| Turn Hooping | `TurnHooping` | Off with the test design |
| Turn Product | `TurnProduct` | Off with the test design |
| Turning | `Tool(Turning)` | Works |
| Turntable | `Turntable` | Off with the test design |
| Two Hoopings | `HelpTopic("tutorial-hooping")` | Works |
| Undo | `Undo` | Off with the test design |
| Ungroup | `Ungroup` | Works |
| Unlink | `Unlink` | Off with the test design |
| Unlock All | `UnlockAll` | Off with the test design |
| Vector to Sketch | `VectorToSketch` | Off with the test design |
| Vectors | `Toggle(Vectors)` | Works |
| Vertical | `Sketch(Tool(Constrain(Vertical)))` | Off with the test design |
| Weld | `Shape(Weld)` | Works |
| What Is New | `HelpTopic("whats-new")` | Works |
| Your First Design | `HelpTopic("tutorial-first-design")` | Works |
| Zoom | `Tool(Zoom)` | Works |
| Zoom 100 % | `Zoom100` | Works |
| Zoom Extents | `ZoomExtents` | Works |
| Zoom In | `ZoomIn` | Works |
| Zoom In 2× | `ZoomTwice(true)` | Works |
| Zoom Out | `ZoomOut` | Works |
| Zoom Out 2× | `ZoomTwice(false)` | Works |
| Zoom to Design | `ZoomDesign` | Works |
| Zoom to Hoop | `ZoomHoop` | Works |
| Zoom to Selection | `ZoomSelection` | Works |
