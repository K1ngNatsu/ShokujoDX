//! An object outside a design (P32): a part of an ornament in the spec of a
//! monogram. The thread numbers in it are those of the design that it comes
//! from, so it keeps the color of each of them, and it gets threads of the
//! design that it goes in.

use emb_geom::{Point, Transform};
use serde::{Deserialize, Serialize};

use crate::{Design, DesignObject, FabricPicture, Functions, ObjectId, Rgb, StitchFunction, ThreadId};

/// What an object outside a design has besides its shape and its color.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Loose {
    /// The colors of the threads that the letters and the functions name.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub threads: Vec<(ThreadId, Rgb)>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<Point>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<Point>,
    #[serde(skip_serializing_if = "Functions::is_default")]
    pub functions: Functions,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stitch_functions: Vec<StitchFunction>,
    /// The pictures of its fabrics. They are not in the file here: the owner
    /// of the objects has each of them one time (`Ornament::fabrics`).
    #[serde(skip)]
    pub fabrics: Vec<FabricPicture>,
}

impl Loose {
    /// That of the object `o` of `d`. A function that sews another object
    /// inside it stays out: that object is not here.
    pub fn of(d: &Design, o: &DesignObject) -> Loose {
        Loose {
            threads: (o.threads().into_iter())
                .filter_map(|t| Some((t, d.thread(t)?.color)))
                .collect(),
            start: o.start,
            end: o.end,
            functions: o.functions,
            stitch_functions: (o.stitch_functions.iter())
                .filter(|f| f.inserted().is_none())
                .cloned()
                .collect(),
            fabrics: d.fabric_pictures_of([o]),
        }
    }

    pub fn transform(&mut self, t: &Transform) {
        self.start = self.start.map(|p| t.apply(p));
        self.end = self.end.map(|p| t.apply(p));
        for f in &mut self.stitch_functions {
            f.place.at = t.apply(f.place.at);
        }
    }

    /// Gives all this to the object `id` of `d`, which has its own thread. A
    /// thread with no color here becomes the thread of the object.
    pub fn put(&self, d: &mut Design, id: ObjectId) {
        let threads: Vec<(ThreadId, ThreadId)> = (self.threads.iter())
            .map(|(from, color)| (*from, d.thread_for_color(*color)))
            .collect();
        let Some(o) = d.object_mut(id) else { return };
        let own = o.thread;
        o.start = self.start;
        o.end = self.end;
        o.functions = self.functions;
        o.stitch_functions.clone_from(&self.stitch_functions);
        // The first one is the thread of the object.
        for t in o.threads_mut().skip(1) {
            *t = threads.iter().find(|(from, _)| from == t).map_or(own, |(_, to)| *to);
        }
        // A number of a fabric with no picture here goes.
        let mut one = [o.clone()];
        d.take_fabrics(&mut one, &self.fabrics);
        let [new] = one;
        if let Some(o) = d.object_mut(id) {
            o.kind = new.kind;
        }
    }

    /// `true` if the points and the lists can be those of an object (a file
    /// can have any).
    pub fn is_right(&self) -> bool {
        self.threads.len() <= 1000
            && self.stitch_functions.len() <= StitchFunction::MAX
            && [self.start, self.end]
                .into_iter()
                .flatten()
                .all(|p| p.x.abs() <= crate::project::MAX_COORD_MM && p.y.abs() <= crate::project::MAX_COORD_MM)
            && (self.stitch_functions.iter()).all(|f| crate::project::place_is_right(&f.place))
    }
}
