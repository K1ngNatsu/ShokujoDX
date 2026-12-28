//! Random commands on blends, against simple rules: the layers of a blend
//! have one place and share all rows, no other object changes, and each
//! command is one undo step. (From the independent review of P31.)

use std::collections::{BTreeMap, BTreeSet};

use emb_geom::{BBox, Path, Point, Transform};
use emb_model::object::Accordion;
use emb_model::*;

use crate::test_util::Harness;

/// Random numbers that are the same on each system.
struct R(u64);
impl R {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn below(&mut self, n: usize) -> usize {
        self.next() as usize % n.max(1)
    }
    fn one_in(&mut self, n: usize) -> bool {
        self.below(n) == 0
    }
}

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn poly(path: &Path) -> f64 {
    path.flatten(0.05)
        .iter()
        .map(|l| {
            let v = &l.points;
            (0..v.len())
                .map(|i| {
                    let (a, b) = (v[i], v[(i + 1) % v.len()]);
                    a.x * b.y - b.x * a.y
                })
                .sum::<f64>()
                .abs()
                / 2.0
        })
        .sum()
}

fn area(k: &ObjectKind) -> f64 {
    match k {
        ObjectKind::Fill { outer, holes, .. } => poly(outer) - holes.iter().map(poly).sum::<f64>(),
        ObjectKind::Satin { geometry, .. } => {
            let mut a: Vec<Point> = geometry
                .rail_a
                .flatten(0.05)
                .into_iter()
                .flat_map(|l| l.points)
                .collect();
            a.extend(
                geometry
                    .rail_b
                    .flatten(0.05)
                    .into_iter()
                    .flat_map(|l| l.points)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev(),
            );
            (0..a.len())
                .map(|i| {
                    let (q, b) = (a[i], a[(i + 1) % a.len()]);
                    q.x * b.y - b.x * q.y
                })
                .sum::<f64>()
                .abs()
                / 2.0
        }
        _ => 0.0,
    }
}

/// The rows of an object, as in the file.
fn share(k: &ObjectKind) -> Option<serde_json::Value> {
    serde_json::to_value(k)
        .unwrap()
        .get("params")?
        .get("share")
        .filter(|v| !v.is_null())
        .cloned()
}

/// All that an object has.
fn sig(o: &DesignObject, group: bool) -> String {
    format!(
        "{} t{} b{:?} g{:?} l{} {:?} {:?}",
        serde_json::to_string(&o.kind).unwrap(),
        o.thread.0,
        o.blend,
        o.group.filter(|_| group),
        o.locked,
        o.functions,
        o.stitch_functions.len()
    )
}

fn all(d: &Design, group: bool) -> BTreeMap<ObjectId, String> {
    d.objects().iter().map(|o| (o.id, sig(o, group))).collect()
}

/// The units: a blend, or an object alone.
fn units(d: &Design) -> Vec<Vec<ObjectId>> {
    let mut m: BTreeMap<(u32, u64), Vec<ObjectId>> = BTreeMap::new();
    for o in d.objects() {
        let k = d.blend_of_object(o.id).map_or((0, o.id.0), |b| (b, 0));
        m.entry(k).or_default().push(o.id);
    }
    m.into_values().collect()
}

fn total(d: &Design) -> f64 {
    units(d).iter().map(|u| area(&d.object(u[0]).unwrap().kind)).sum()
}

/// The box of an object, in steps of 0.05 mm.
fn bb(o: &DesignObject) -> [i64; 4] {
    let b = o.control_bbox().unwrap();
    [b.min.x, b.min.y, b.max.x, b.max.y].map(|v| (v * 20.0).round() as i64)
}

/// The objects that have a part of the rows and are in no blend.
fn orphans(d: &Design) -> usize {
    d.objects()
        .iter()
        .filter(|o| share(&o.kind).is_some() && d.blend_of_object(o.id).is_none())
        .count()
}

/// The middle of the area of an object. (The two halves of a rectangle that is
/// cut from corner to corner have one box, and two middles.)
fn middle(k: &ObjectKind) -> Point {
    let lines = match k {
        ObjectKind::Fill { outer, .. } => outer.flatten(0.05),
        ObjectKind::Satin { geometry, .. } => {
            let mut a = geometry.rail_a.flatten(0.05);
            let mut b = geometry.rail_b.flatten(0.05);
            if let (Some(a), Some(b)) = (a.first_mut(), b.first_mut()) {
                b.points.reverse();
                a.points.append(&mut b.points);
            }
            a
        }
        _ => return Point::new(0.0, 0.0),
    };
    let (mut sum, mut at) = (0.0, Point::new(0.0, 0.0));
    for l in &lines {
        for (i, a) in l.points.iter().enumerate() {
            let b = l.points[(i + 1) % l.points.len()];
            let c = a.x * b.y - b.x * a.y;
            sum += c;
            at += (*a + b) * (c / 3.0);
        }
    }
    if sum.abs() < 1e-9 { at } else { at * (1.0 / sum) }
}

/// How many pairs of the units `u` have one shape at one place.
fn doubles(d: &Design, u: &[Vec<ObjectId>]) -> usize {
    let of = |u: &Vec<ObjectId>| {
        let o = d.object(u[0]).unwrap();
        (bb(o), middle(&o.kind), area(&o.kind))
    };
    let all: Vec<_> = u.iter().map(of).collect();
    let same = |a: &([i64; 4], Point, f64), b: &([i64; 4], Point, f64)| {
        (0..4).all(|i| (a.0[i] - b.0[i]).abs() <= 1) && a.1.distance(b.1) < 0.1 && (a.2 - b.2).abs() <= 0.01 * a.2
    };
    let pairs = |i: usize| all[..i].iter().filter(|b| same(&all[i], b)).count();
    (0..all.len()).map(pairs).sum()
}

/// The layers of each blend have one place, one type, and all rows one time.
fn sound(d: &Design) -> Result<(), String> {
    for u in units(d).iter().filter(|u| u.len() > 1) {
        let o: Vec<_> = u.iter().map(|i| d.object(*i).unwrap()).collect();
        if o.iter().any(|x| {
            let (a, b) = (bb(x), bb(o[0]));
            (0..4).any(|i| (a[i] - b[i]).abs() > 3)
        }) {
            return Err(format!("the layers of {u:?} have different places"));
        }
        if o.iter()
            .any(|x| type_of(&x.kind) != type_of(&o[0].kind) || !x.kind.takes_blend())
        {
            return Err(format!("the layers of {u:?} have different types"));
        }
        let v: Vec<_> = o
            .iter()
            .map(|x| share(&x.kind))
            .collect::<Option<Vec<_>>>()
            .ok_or(format!("a layer of {u:?} has no share"))?;
        let num = |s: &serde_json::Value, n: &str, k: usize| s[n][k].as_f64().unwrap();
        for k in 0..5 {
            let mut iv: Vec<(f64, f64)> = v
                .iter()
                .map(|s| (num(s, "from", k), num(s, "to", k)))
                .filter(|i| i.1 - i.0 > 0.01)
                .collect();
            iv.sort_by(|a, b| a.0.total_cmp(&b.0));
            let sum: f64 = iv.iter().map(|i| i.1 - i.0).sum();
            if (sum - 100.0).abs() > 0.5 || iv.windows(2).any(|w| (w[0].1 - w[1].0).abs() > 0.3) {
                return Err(format!("rows of {u:?} at {k}: {iv:?}"));
            }
        }
    }
    Ok(())
}

fn type_of(k: &ObjectKind) -> &'static str {
    match k {
        ObjectKind::Fill { params, .. } => params.pattern.name(),
        ObjectKind::Satin { params, .. } => params.pattern.name(),
        k => k.type_name(),
    }
}

/// The object number `i` of a design.
fn shapes(r: &mut R, i: usize) -> ObjectKind {
    let c = p(i as f64 * 70.0, 0.0);
    if r.one_in(3) {
        return ObjectKind::Satin {
            geometry: SatinGeometry::from_centerline(
                &Path::new().move_to(c - p(20.0, 3.0)).line_to(c + p(20.0, 5.0)),
                7.0,
            ),
            params: Default::default(),
        };
    }
    let t = [
        FillPattern::Tatami,
        FillPattern::Tatami,
        FillPattern::Spiral,
        FillPattern::Contour,
        FillPattern::Offset,
        FillPattern::Columns {
            column: ColumnPattern::Satin,
        },
    ][r.below(6)]
    .clone();
    let mut q = FillParams {
        angle_deg: r.below(180) as f64,
        ..Default::default()
    }
    .with_pattern(t);
    if r.one_in(4) {
        q.set_accordion(Some(Accordion {
            points: vec![(0.0, 1.0), (1.0, 3.0)],
        }));
    }
    ObjectKind::Fill {
        outer: Path::rect(BBox::from_center_size(c, 40.0, 30.0)),
        holes: vec![],
        params: q,
    }
}

#[test]
fn random_blend_commands() {
    run(0..60);
}

#[test]
#[ignore = "a long run"]
fn random_blend_commands_long() {
    run(0..3000);
}

fn run(seeds: std::ops::Range<u64>) {
    let mut faults: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let mut count: BTreeMap<&str, usize> = BTreeMap::new();
    for seed in seeds {
        let mut r = R(seed * 7919 + 13);
        for _ in 0..5 {
            r.next();
        }
        let mut h = Harness::empty();
        h.st.shaping.overlap_mm = 0.0;
        h.st.shaping.linked = false;
        h.st.doc.edit("Add", |d| {
            let t = d
                .threads
                .first()
                .map(|t| t.id)
                .unwrap_or_else(|| d.add_thread("a", Rgb(200, 0, 0)));
            for i in 0..4 {
                let k = shapes(&mut r, i);
                d.add_object(t, k);
            }
        });
        let mut copies = 0;
        let mut trail: Vec<String> = vec![];
        for _ in 0..25 {
            let before = h.st.doc.design().clone();
            let (old, a0, or0, db0) = (
                all(&before, true),
                total(&before),
                orphans(&before),
                doubles(&before, &units(&before)),
            );
            let u = units(&before);
            if u.is_empty() {
                break;
            }
            let steps = h.st.doc.undo_len();
            let mut some: Vec<Vec<ObjectId>> = (0..1 + r.below(3)).map(|_| u[r.below(u.len())].clone()).collect();
            some.sort();
            some.dedup();
            let full: Vec<ObjectId> = some.concat();
            let one = some[0].clone();
            let lone = one[r.below(one.len())];
            let mut touched: BTreeSet<ObjectId> = full.iter().copied().collect();
            let mut bad: Vec<String> = vec![];
            let mut keeps_area = true;
            let mut groups = true;
            let mut dup = false;
            h.st.selection.set_all(full.clone());
            let op = [
                "group",
                "ungroup",
                "duplicate",
                "use",
                "use",
                "add",
                "remove",
                "make100",
                "swap",
                "knife",
                "knife",
                "undo",
                "file",
                "other design",
                "type",
                "type of one layer",
                "type of one layer",
                "delete",
                "paste",
                "overlaps",
                "group+one",
                "two colors",
                "split",
                "satin",
                "weld",
                "linked",
            ][r.below(26)];
            *count.entry(op).or_default() += 1;
            trail.push(format!(
                "{op} {:?}",
                if [
                    "use",
                    "knife",
                    "add",
                    "remove",
                    "make100",
                    "swap",
                    "type",
                    "type of one layer",
                    "delete",
                    "overlaps",
                    "two colors"
                ]
                .contains(&op)
                {
                    &one
                } else {
                    &full
                }
            ));
            let blended = one.len() > 1;
            match op {
                "group" => {
                    groups = false;
                    h.st.group_selection();
                    touched.clear();
                }
                "group+one" => {
                    groups = false;
                    let g: Vec<ObjectId> = vec![lone, u[r.below(u.len())][0]];
                    h.st.selection.set_all(g);
                    h.st.group_selection();
                    touched.clear();
                }
                "ungroup" => {
                    groups = false;
                    h.st.ungroup_selection();
                    touched.clear();
                }
                "duplicate" | "paste" => {
                    dup = true;
                    if before.objects().len() > 70 {
                        continue;
                    }
                    copies += 1;
                    let t = Transform::translate(0.0, 57.0 * f64::from(copies));
                    touched.clear();
                    let n = if op == "paste" {
                        let o: Vec<DesignObject> = full.iter().map(|i| before.object(*i).unwrap().clone()).collect();
                        h.st.doc.edit("p", |d| {
                            let n = d.paste_objects(&o, &before.threads);
                            d.transform_objects(&n, &t);
                            n
                        })
                    } else {
                        h.st.doc.edit("d", |d| d.copies_of(&full, &[t]).pop().unwrap())
                    };
                    let d = h.st.doc.design();
                    if n.len() != full.len() || units(d).len() != u.len() + some.len() {
                        bad.push("units of the copy".into());
                    }
                    keeps_area = false;
                }
                "use" | "two colors" => {
                    h.st.selection.set(lone);
                    touched = one.iter().copied().collect();
                    let b = blend::blends()[r.below(32)].clone();
                    let two = op == "two colors";
                    let th = before.threads[0].id;
                    let ok = if two {
                        h.st.make_blend(th)
                    } else {
                        h.st.use_blend(
                            &b,
                            if r.one_in(2) {
                                BlendThreads::OfTheBlend
                            } else {
                                BlendThreads::OfTheDesign
                            },
                        )
                    };
                    let want = if two { 2 } else { b.layers.len() };
                    if !ok {
                        if one.iter().all(|i| before.object(*i).unwrap().kind.takes_blend()) {
                            bad.push(format!("refused: {}", h.st.message));
                        }
                    } else {
                        let d = h.st.doc.design();
                        let sel: Vec<_> = h.st.selection.ids().to_vec();
                        if sel.len() != want || d.blend_of_object(sel[0]).is_none() {
                            bad.push(format!("{} layers, not {want}", sel.len()));
                        }
                        if d.objects().len() != before.objects().len() - one.len() + want {
                            bad.push("number of objects".into());
                        }
                        if units(d).len() != u.len() {
                            bad.push("units".into());
                        }
                    }
                }
                "add" if blended && one.len() < 8 => {
                    touched = one.iter().copied().collect();
                    h.st.selection.set(lone);
                    h.st.add_blend_layer();
                    if units(h.st.doc.design()).len() != u.len()
                        || h.st.doc.design().objects().len() != before.objects().len() + 1
                    {
                        bad.push("add".into());
                    }
                }
                "remove" if one.len() > 2 => {
                    touched = one.iter().copied().collect();
                    h.st.selection.set(lone);
                    let l = h.st.selected_blend().unwrap().1;
                    let i = r.below(l.len());
                    h.st.doc.edit("r", |d| d.remove_blend_layer(&l, i));
                    if units(h.st.doc.design()).len() != u.len() {
                        bad.push("units".into());
                    }
                }
                "make100" if blended => {
                    touched = one.iter().copied().collect();
                    h.st.selection.set(lone);
                    let l = h.st.selected_blend().unwrap().1;
                    let v: Vec<[f64; 5]> = l.iter().map(|_| std::array::from_fn(|_| r.below(101) as f64)).collect();
                    h.st.doc.edit("m", |d| d.set_blend(&l, &blend::share_out(&v)));
                }
                "swap" if blended => {
                    touched = one.iter().copied().collect();
                    h.st.selection.set(lone);
                    let l = h.st.selected_blend().unwrap().1;
                    let i = r.below(l.len() - 1);
                    h.st.doc.edit("s", |d| d.swap_blend_layers(&l, i));
                }
                "knife" | "split" => {
                    touched = one.iter().copied().collect();
                    let b = before.object(lone).unwrap().control_bbox().unwrap();
                    if b.width().min(b.height()) < 4.0 {
                        continue;
                    }
                    h.st.selection.set(lone);
                    let c = b.center() + p(r.below(5) as f64 - 2.0, 0.0);
                    let v = [p(0.0, 1.0), p(1.0, 0.0), p(1.0, 2.0)][r.below(3)];
                    h.st.knife(c - v, c + v);
                    let d = h.st.doc.design();
                    let new: Vec<_> = units(d).into_iter().filter(|x| !old.contains_key(&x[0])).collect();
                    if new.iter().any(|x| x.len() != one.len()) {
                        bad.push(format!(
                            "pieces have {:?} layers of {}",
                            new.iter().map(Vec::len).collect::<Vec<_>>(),
                            one.len()
                        ));
                    }
                }
                "undo" => {
                    let n = 1 + r.below(4);
                    let now = all(&before, true);
                    let mut k = 0;
                    for _ in 0..n {
                        if h.st.doc.undo_len() > 1 {
                            h.st.undo();
                            k += 1;
                        }
                    }
                    if let Err(e) = sound(h.st.doc.design()) {
                        bad.push(e);
                    }
                    for _ in 0..k {
                        h.st.redo();
                    }
                    if all(h.st.doc.design(), true) != now {
                        bad.push("undo and redo".into());
                    }
                    touched.clear();
                }
                "file" => {
                    let t = project::to_string(&before);
                    let d = project::from_str(&t).unwrap();
                    if all(&d, true) != old {
                        bad.push("the file changes the design".into());
                    }
                    if project::to_string(&d) != t {
                        bad.push("the second file is different".into());
                    }
                    h.st.doc = Document::new(d);
                    touched.clear();
                }
                "other design" => {
                    let mut b = Design::new("b");
                    if r.one_in(2) {
                        let t = b.add_thread("q", Rgb(9, 9, 9));
                        let k = b.add_object(t, shapes(&mut R(seed), 9));
                        b.apply_blend(k, &blend::blends()[0], BlendThreads::OfTheBlend);
                    }
                    let t = Transform::translate(5.0, 900.0);
                    let n = b.copies_from(&before, &full, &t);
                    if let Err(e) = sound(&b) {
                        bad.push(format!("there: {e}"));
                    }
                    if orphans(&b) > or0 {
                        bad.push("orphans there".into());
                    }
                    h.st.doc.edit("move", |d| {
                        for i in &full {
                            d.remove_object(*i);
                        }
                        d.copies_from(&b, &n, &Transform::translate(-5.0, -900.0))
                    });
                    if units(h.st.doc.design()).len() != u.len() {
                        bad.push("units".into());
                    }
                }
                "type" | "type of one layer" => {
                    touched = one.iter().copied().collect();
                    let to = if op == "type" { one.clone() } else { vec![lone] };
                    h.st.selection.set_all(to.clone());
                    if matches!(before.object(lone).unwrap().kind, ObjectKind::Satin { .. }) {
                        let c = ColumnPattern::ALL[r.below(ColumnPattern::ALL.len())];
                        crate::stitch_types::set_column(&mut h.st, &to, c);
                    } else {
                        let a = FillPattern::all();
                        let c = a[r.below(a.len())].clone();
                        trail.push(c.name().into());
                        crate::stitch_types::set_fill(&mut h.st, &to, c);
                    }
                    let can = one
                        .iter()
                        .filter_map(|i| h.st.doc.design().object(*i))
                        .all(|o| o.kind.takes_blend());
                    let left = one.iter().filter(|i| h.st.doc.design().object(**i).is_some()).count();
                    if blended && left != if can { one.len() } else { 1 } {
                        bad.push(format!("type: {left} layers of {} (can {can})", one.len()));
                    }
                    if blended && !can && share(&h.st.doc.design().object(one[0]).unwrap().kind).is_some() {
                        bad.push("a joined blend has a share".into());
                    }
                }
                "delete" => {
                    if u.len() < 3 {
                        continue;
                    }
                    touched = one.iter().copied().collect();
                    h.st.doc.edit("x", |d| {
                        for i in &one {
                            d.remove_object(*i);
                        }
                    });
                    keeps_area = false;
                }
                "overlaps" => {
                    let b = before.object(lone).unwrap().control_bbox().unwrap();
                    if b.width() < 8.0 || b.height() < 5.0 {
                        continue;
                    }
                    let c = ObjectKind::Fill {
                        outer: Path::rect(BBox::from_center_size(b.center(), b.width() * 0.25, b.height() * 3.0)),
                        holes: vec![],
                        params: Default::default(),
                    };
                    let hit: BTreeSet<ObjectId> = before
                        .objects()
                        .iter()
                        .filter(|o| {
                            let q = o.control_bbox().unwrap();
                            let w = b.width() * 0.125;
                            q.max.x > b.center().x - w - 0.2
                                && q.min.x < b.center().x + w + 0.2
                                && q.max.y > b.center().y - 1.5 * b.height() - 0.2
                                && q.min.y < b.center().y + 1.5 * b.height() + 0.2
                        })
                        .map(|o| o.id)
                        .collect();
                    touched = hit;
                    h.st.doc.edit("o", |d| {
                        let t = d.threads[0].id;
                        let k = d.add_object(t, c);
                        d.remove_overlaps(&[k], 0.0, false).ok();
                        d.remove_object(k);
                    });
                    keeps_area = false;
                }
                "satin" => {
                    touched = one.iter().copied().collect();
                    h.st.selection.set_all(one.clone());
                    h.st.convert_vectors(ConvertTo::Satin);
                    h.st.poll_convert_job(true);
                    keeps_area = false;
                    let d = h.st.doc.design();
                    let new: Vec<usize> = units(d)
                        .into_iter()
                        .filter(|x| !old.contains_key(&x[0]))
                        .map(|x| x.len())
                        .collect();
                    if blended && new.iter().any(|n| *n != one.len() && *n != 1) {
                        bad.push(format!("satin layers {new:?} of {}", one.len()));
                    }
                }
                "weld" => {
                    if some.len() < 2 {
                        continue;
                    }
                    let op = [ShapeOp::Weld, ShapeOp::Flatten, ShapeOp::Divide, ShapeOp::Exclude][r.below(4)];
                    h.st.shape_selection(op);
                    keeps_area = false;
                }
                "linked" => {
                    let b = before.object(lone).unwrap().control_bbox().unwrap();
                    if b.width() < 8.0 || b.height() < 5.0 {
                        continue;
                    }
                    let c = ObjectKind::Fill {
                        outer: Path::rect(BBox::from_center_size(b.center(), b.width() * 0.25, b.height() * 0.5)),
                        holes: vec![],
                        params: Default::default(),
                    };
                    let mut e = before.clone();
                    let t = e.threads[0].id;
                    let k = e.add_object(t, c);
                    if e.remove_overlaps(&[k], 0.0, true).is_ok() {
                        if let Err(x) = sound(&e) {
                            bad.push(format!("linked: {x}"));
                        }
                        for v in [p(1.5, 0.0), p(-3.0, 1.0), p(500.0, 500.0)] {
                            e.transform_objects(&[k], &Transform::translate(v.x, v.y));
                            let mut doc = Document::new(e.clone());
                            doc.edit("t", |d| d.transform_objects(&[k], &Transform::translate(0.0, 0.1)));
                            e = doc.design().clone();
                            if let Err(x) = sound(&e) {
                                bad.push(format!("linked, moved: {x}"));
                            }
                        }
                        if units(&e).len() != u.len() + 1 {
                            bad.push(format!("linked: units {} -> {}", u.len() + 1, units(&e).len()));
                        }
                    }
                    touched.clear();
                }
                _ => continue,
            }
            let d = h.st.doc.design();
            let new = all(d, groups);
            for (id, s) in all(&before, groups).iter().filter(|(i, _)| !touched.contains(i)) {
                if new.get(id) != Some(s) {
                    bad.push(format!("another object changed: there {}", new.contains_key(id)));
                    break;
                }
            }
            if let Err(e) = sound(d) {
                bad.push(e);
            }
            if orphans(d) > or0 {
                bad.push(format!("orphans {or0} -> {}", orphans(d)));
            }
            // (A piece of an object with two parts can lie on another object
            // that was there: only the new pieces count.)
            let mut now = units(d);
            if matches!(op, "knife" | "split") {
                now.retain(|x| !old.contains_key(&x[0]));
            }
            if !dup && op != "overlaps" && doubles(d, &now) > db0 {
                let l: Vec<_> = now
                    .iter()
                    .map(|u| {
                        let o = d.object(u[0]).unwrap();
                        (
                            bb(o),
                            u.clone(),
                            o.kind.type_name(),
                            area(&o.kind).round(),
                            old.contains_key(&u[0]),
                        )
                    })
                    .collect();
                let same: Vec<_> = l
                    .iter()
                    .filter(|a| l.iter().filter(|b| b.0 == a.0).count() > 1)
                    .collect();
                bad.push(format!("two units at one place {same:?}"));
            }
            if keeps_area && (total(d) - a0).abs() > 0.02 * a0 {
                bad.push(format!("area {a0:.0} -> {:.0}", total(d)));
            }
            // One undo step, there and back.
            if op != "undo" && op != "file" {
                let made = h.st.doc.undo_len() - steps;
                if made > 1 {
                    bad.push(format!("{made} undo steps"));
                }
                if made == 1 {
                    let after = all(h.st.doc.design(), true);
                    h.st.undo();
                    if all(h.st.doc.design(), true) != old {
                        bad.push("undo".into());
                    }
                    h.st.redo();
                    if all(h.st.doc.design(), true) != after {
                        bad.push("redo".into());
                    }
                }
            }
            if !bad.is_empty() {
                let key = format!(
                    "{op}: {}",
                    bad[0]
                        .chars()
                        .filter(|c| !c.is_ascii_digit())
                        .take(60)
                        .collect::<String>()
                );
                let e = faults
                    .entry(key)
                    .or_insert((0, format!("seed {seed}: {trail:?}\n      {bad:?}")));
                e.0 += 1;
                break;
            }
        }
    }
    println!("commands: {count:?}");
    for (k, (n, t)) in &faults {
        println!("x{n} {k}\n   {t}");
    }
    assert!(faults.is_empty(), "{:?}", faults.keys());
}
