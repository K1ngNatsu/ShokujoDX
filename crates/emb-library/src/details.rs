//! The details of a design in the library (P28 Milestone 4, ADR 0273): the
//! customer, the order, the dates, the status and the tags. A project file
//! has them in itself; for a machine file they are in the file
//! `details.json` of the library.

use std::collections::BTreeMap;
use std::path::Path;

use emb_model::Design;
use emb_model::order::{DesignStatus, OrderInfo};
use serde::{Deserialize, Serialize};

use crate::Index;

/// What the library knows of the work on a design.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Details {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub customer: String,
    /// The order number.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub number: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub reference: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub contact: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub sales_person: String,
    /// The order date and the due date as `YYYY-MM-DD`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub ordered: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub due: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub garment: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<DesignStatus>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}

impl Details {
    pub fn of(d: &Design) -> Details {
        let o = d.order.clone().unwrap_or_default();
        Details {
            customer: o.customer,
            number: o.number,
            reference: o.reference,
            contact: o.contact,
            sales_person: o.sales_person,
            ordered: o.ordered,
            due: o.due,
            garment: o.garment,
            status: d.status,
            tags: d.tags.clone(),
        }
        .cleaned()
    }

    /// Puts the details into a design. The other values of its order stay.
    pub fn apply(&self, d: &mut Design) {
        let old = d.order.take().unwrap_or_default();
        let o = OrderInfo {
            customer: self.customer.clone(),
            number: self.number.clone(),
            reference: self.reference.clone(),
            contact: self.contact.clone(),
            sales_person: self.sales_person.clone(),
            ordered: self.ordered.clone(),
            due: self.due.clone(),
            garment: self.garment.clone(),
            ..old
        };
        d.order = (!o.is_empty()).then_some(o);
        d.status = self.status;
        d.tags.clone_from(&self.tags);
    }

    /// The details with no spaces round the values.
    pub fn cleaned(mut self) -> Details {
        for v in [
            &mut self.customer,
            &mut self.number,
            &mut self.reference,
            &mut self.contact,
            &mut self.sales_person,
            &mut self.ordered,
            &mut self.due,
            &mut self.garment,
        ] {
            if v.trim().len() != v.len() {
                *v = v.trim().to_string();
            }
        }
        self
    }

    pub fn is_empty(&self) -> bool {
        *self == Details::default()
    }
}

/// The details of the machine files, by the path of the file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DetailsStore {
    pub files: BTreeMap<String, Details>,
}

/// `true` if the details of the file are in the file itself.
pub fn in_the_file(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(emb_model::project::FILE_EXTENSION))
}

impl DetailsStore {
    /// Reads the store. A file that is not there is an empty store; a
    /// damaged file is an error, so the caller does not write over it.
    pub fn load(path: &Path) -> Result<DetailsStore, String> {
        match emb_geom::fs::read(path) {
            Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(DetailsStore::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            emb_geom::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        emb_geom::file::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn get(&self, path: &Path) -> Option<&Details> {
        self.files.get(path.to_string_lossy().as_ref())
    }

    pub fn set(&mut self, path: &Path, d: Details) {
        let key = path.to_string_lossy().into_owned();
        if d.is_empty() {
            self.files.remove(&key);
        } else {
            self.files.insert(key, d);
        }
    }
}

impl Index {
    /// Gives the machine files of the index their details of `store`.
    pub fn take_details(&mut self, store: &DetailsStore) {
        for e in &mut self.entries {
            if !in_the_file(&e.path) {
                e.details = store.get(&e.path).cloned().unwrap_or_default();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::tests::tmp;

    fn details() -> Details {
        Details {
            customer: "Riverside".into(),
            number: "A-1042".into(),
            due: "2026-11-02".into(),
            status: Some(DesignStatus::InReview),
            tags: vec!["club".into()],
            ..Details::default()
        }
    }

    #[test]
    fn details_go_into_a_design_and_its_order_stays() {
        let mut d = Design::new("Rose");
        details().apply(&mut d);
        assert_eq!(Details::of(&d), details());
        d.order.as_mut().unwrap().quantity = 24;
        let other = Details {
            customer: "Lakeside".into(),
            ..Details::default()
        };
        other.apply(&mut d);
        let o = d.order.as_ref().unwrap();
        assert_eq!(
            (o.customer.as_str(), o.quantity, o.number.as_str()),
            ("Lakeside", 24, "")
        );
        assert!(d.status.is_none() && d.tags.is_empty());
        // Nothing left: the design has no order.
        let mut d = Design::new("Rose");
        Details::default().apply(&mut d);
        assert!(d.order.is_none());
    }

    #[test]
    fn the_store_keeps_a_damaged_file() {
        let root = tmp("details");
        let file = root.join("details.json");
        let mut s = DetailsStore::load(&file).unwrap();
        s.set(Path::new("a/rose.dst"), details());
        s.save(&file).unwrap();
        let mut s = DetailsStore::load(&file).unwrap();
        assert_eq!(s.get(Path::new("a/rose.dst")), Some(&details()));
        s.set(Path::new("a/rose.dst"), Details::default());
        assert!(s.files.is_empty());
        std::fs::write(&file, "{ bad").unwrap();
        assert!(DetailsStore::load(&file).is_err());
        std::fs::remove_dir_all(&root).ok();
    }
}
