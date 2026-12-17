//! The Machine list (ADR 0239): the library has more than 100 machines
//! (ADR 0236), so one long list was hard to use. The list has a search
//! field; with no search text it shows the user's machines first (the
//! Generic machine, the machine of the first start, the machine of the
//! design, the machines that the user picked last and the user's own
//! machines), then all machines in a section for each brand. Each machine
//! shows its file formats, its largest hoop and its needles in its
//! tooltip. The first start chooses the brand first, then the model.

use eframe::egui;
use emb_model::{HoopCatalog, MachineCatalog, MachineProfile};

use crate::app::{AppState, GENERIC_MACHINE};
use crate::i18n::{fill, tr};
use crate::my_machines::{machine_label, machine_menu, order_key};
use crate::workspace::Settings;

/// The most machines in `Settings::recent_machines`.
pub const RECENT: usize = 6;

/// The user's machines, for the top of the Machine list: the Generic
/// machine, the machine of the first start, the machine of the design,
/// the machines that the user picked last, then the user's own machines.
/// Each machine is in it once.
pub fn your_machines(st: &AppState) -> Vec<&MachineProfile> {
    let mut ids: Vec<&str> = vec![GENERIC_MACHINE];
    ids.extend(st.settings.machine.as_deref());
    ids.extend(st.doc.design().machine.as_deref());
    ids.extend(st.settings.recent_machines.iter().map(String::as_str));
    ids.extend(st.user_machines.machines.iter().map(|m| m.id.as_str()));
    let mut seen: Vec<&str> = Vec::new();
    ids.into_iter()
        .filter(|id| {
            let new = !seen.contains(id);
            seen.push(id);
            new
        })
        .filter_map(|id| st.machines.get(id))
        .collect()
}

/// The machines of each brand, in the order of the machine lists: the
/// machines with no brand (the Generic machines) first, then the brands
/// by name.
pub fn brands(catalog: &MachineCatalog) -> Vec<(Option<String>, Vec<&MachineProfile>)> {
    let mut list = machine_menu(catalog);
    // `machine_menu` puts the Generic machine first; the others of a brand
    // follow by brand and name.
    list.sort_by_cached_key(|m| (m.brand.as_deref().map(order_key), m.id != GENERIC_MACHINE));
    // One section for each brand: "brother" of a machine of the user is
    // in the section "Brother" (the audit of 2026-12-17).
    let mut groups: Vec<(Option<String>, Vec<&MachineProfile>)> = Vec::new();
    for m in list {
        match groups.last_mut() {
            Some((b, ms)) if same_brand(b, &m.brand) => ms.push(m),
            _ => groups.push((m.brand.clone(), vec![m])),
        }
    }
    groups
}

/// The same brand, with no difference of capital letters.
fn same_brand(a: &Option<String>, b: &Option<String>) -> bool {
    a.as_deref().map(order_key) == b.as_deref().map(order_key)
}

/// The name of a brand in the lists; the machines with no brand are the
/// Generic machines and the user's machines with no brand.
pub fn brand_label(brand: Option<&str>) -> &str {
    brand.unwrap_or_else(|| tr("Generic and other machines"))
}

/// The brand of the machine `id`.
pub fn brand_of(catalog: &MachineCatalog, id: &str) -> Option<String> {
    catalog.get(id).and_then(|m| m.brand.clone())
}

/// Text in letters and digits only, in small letters ("PE-800" and "pe
/// 800" are "pe800"; letters of all scripts stay).
fn compact(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// The machines whose brand and name have each word of `text`, with no
/// difference between capital and small letters, spaces and hyphens, in
/// the order of the machine lists.
pub fn search<'a>(catalog: &'a MachineCatalog, text: &str) -> Vec<&'a MachineProfile> {
    let words: Vec<String> = text.split_whitespace().map(compact).filter(|w| !w.is_empty()).collect();
    let whole = compact(text);
    // A text with no letter or digit finds no machine (it is in each name).
    if whole.is_empty() {
        return Vec::new();
    }
    machine_menu(catalog)
        .into_iter()
        .filter(|m| {
            let hay = compact(&format!("{} {}", m.brand.as_deref().unwrap_or_default(), m.name));
            hay.contains(&whole) || words.iter().all(|w| hay.contains(w.as_str()))
        })
        .collect()
}

/// The file formats (the format of new files first), the largest hoop and
/// the needles of a machine: "Files: PES, DST · largest hoop 130 × 180 mm".
pub fn details(m: &MachineProfile, hoops: &HoopCatalog) -> String {
    let formats: Vec<String> = std::iter::once(&m.default_format)
        .chain(m.formats.iter().filter(|f| **f != m.default_format))
        .map(|f| f.to_uppercase())
        .collect();
    let mut parts = vec![fill("Files: {}", &[&formats.join(", ")])];
    let flat = |cap: bool| {
        m.hoops
            .iter()
            .filter_map(|id| hoops.get(id))
            .filter(move |h| h.cap == cap && h.positions.is_empty())
    };
    let largest = flat(false)
        .chain(flat(true))
        .max_by(|a, b| (a.width_mm * a.height_mm).total_cmp(&(b.width_mm * b.height_mm)));
    if let Some(h) = largest {
        parts.push(fill(
            "largest hoop {}",
            &[&crate::workspace::units().fmt_size_plain(h.width_mm, h.height_mm)],
        ));
    }
    if let Some(n) = m.needles.filter(|n| *n > 1) {
        parts.push(fill("{} needles", &[&n]));
    }
    parts.join(" · ")
}

/// Puts the machine `id` first in the machines that the user picked last.
pub fn remember(settings: &mut Settings, id: &str) {
    settings.recent_machines.retain(|m| m != id);
    settings.recent_machines.insert(0, id.to_string());
    settings.recent_machines.truncate(RECENT);
}

/// A copy of a machine for the user's own machines (My Machines): the
/// values of the machine, a new name and no id (the form gives it one).
/// The formats are those that the form shows (the formats that the
/// program writes); with none of them, DST.
pub fn copy_for_user(m: &MachineProfile) -> MachineProfile {
    let mut formats: Vec<String> = m
        .formats
        .iter()
        .filter(|f| crate::my_machines::FORMATS.contains(&f.as_str()))
        .cloned()
        .collect();
    if formats.is_empty() {
        formats.push("dst".into());
    }
    let default_format = if formats.contains(&m.default_format) {
        m.default_format.clone()
    } else {
        formats[0].clone()
    };
    MachineProfile {
        id: String::new(),
        name: fill("{} (mine)", &[&m.name]),
        formats,
        default_format,
        ..m.clone()
    }
}

/// The Machine list: a list box with a search field. `selected` is the
/// machine of the box; `placeholder` is the text of the closed box in
/// place of its name. Returns the response of the box and the machine
/// that the user clicked.
pub fn list(
    ui: &mut egui::Ui,
    st: &AppState,
    salt: &str,
    selected: Option<&str>,
    width: f32,
    placeholder: Option<&str>,
) -> (egui::Response, Option<String>) {
    let shown = selected.and_then(|id| st.machines.get(id));
    let text = placeholder.map_or_else(
        || shown.map_or_else(|| tr("None").to_string(), machine_label),
        str::to_string,
    );
    // Each list keeps its search text while it is open.
    let key = egui::Id::new(("machine_filter", salt));
    let kept: Option<String> = ui.data(|d| d.get_temp(key));
    // The search field takes the keys when the list opens, so a typed name
    // is not a key of a command (H mirrors the selection, the audit of
    // 2026-12-17).
    let opened = kept.is_none();
    let mut filter = kept.unwrap_or_default();
    let open_brand = shown.map(|m| m.brand.clone());
    let mut picked = None;
    let combo = egui::ComboBox::from_id_salt(("machine_list", salt))
        .selected_text(text.clone())
        .width(width)
        .truncate()
        .height(420.0)
        // A click in the search field or on a brand keeps the list open.
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show_ui(ui, |ui| {
            let search_field = ui.add(
                egui::TextEdit::singleline(&mut filter)
                    .hint_text(tr("Search"))
                    .desired_width(width - 16.0),
            );
            if opened {
                search_field.request_focus();
            }
            let row = |ui: &mut egui::Ui, m: &MachineProfile, text: String| {
                ui.selectable_label(selected == Some(m.id.as_str()), text)
                    .on_hover_text(details(m, &st.hoops))
                    .clicked()
            };
            egui::ScrollArea::vertical()
                .id_salt(("machine_rows", salt))
                .max_height(380.0)
                .show(ui, |ui| {
                    if filter.trim().is_empty() {
                        ui.weak(tr("Your machines"));
                        for m in your_machines(st) {
                            if row(ui, m, machine_label(m)) {
                                picked = Some(m.id.clone());
                            }
                        }
                        ui.separator();
                        ui.weak(tr("All machines"));
                        for (brand, ms) in brands(&st.machines) {
                            egui::CollapsingHeader::new(format!("{}  ({})", brand_label(brand.as_deref()), ms.len()))
                                .id_salt(("machine_brand", salt, brand.clone()))
                                .default_open(open_brand.as_ref().is_some_and(|b| same_brand(b, &brand)))
                                .show(ui, |ui| {
                                    for m in ms {
                                        if row(ui, m, m.name.clone()) {
                                            picked = Some(m.id.clone());
                                        }
                                    }
                                });
                        }
                    } else {
                        let found = search(&st.machines, &filter);
                        if found.is_empty() {
                            ui.weak(tr("No machine has these words."));
                        }
                        for m in found {
                            if row(ui, m, machine_label(m)) {
                                picked = Some(m.id.clone());
                            }
                        }
                    }
                });
            if picked.is_some() {
                ui.close();
            }
        });
    // A closed list starts with no search text the next time.
    if combo.inner.is_none() || picked.is_some() {
        ui.data_mut(|d| d.remove::<String>(key));
    } else {
        ui.data_mut(|d| d.insert_temp(key, filter));
    }
    let hover = match shown {
        Some(m) if placeholder.is_none() => format!("{text}\n{}", details(m, &st.hoops)),
        _ => text,
    };
    (combo.response.on_hover_text(hover), picked)
}

#[cfg(test)]
mod tests {
    use emb_model::{HoopCatalog, MachineCatalog};

    use super::*;

    fn state() -> AppState {
        AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new())
    }

    #[test]
    fn the_search_finds_a_machine_by_its_words() {
        let catalog = MachineCatalog::builtin();
        let names = |text: &str| -> Vec<String> { search(&catalog, text).iter().map(|m| m.name.clone()).collect() };
        // Each word, in any order, with no difference of case or hyphens.
        assert!(names("tajima multi").contains(&"Tajima multi-needle".to_string()));
        assert!(names("MULTI-NEEDLE tajima").contains(&"Tajima multi-needle".to_string()));
        assert!(
            names("brother pe 800").iter().any(|n| n.contains("PE800")),
            "{:?}",
            names("brother pe 800")
        );
        // The brand is a word of the search.
        let topaz = search(&catalog, "viking topaz");
        assert!(!topaz.is_empty());
        assert!(topaz.iter().all(|m| m.brand.as_deref() == Some("Husqvarna Viking")));
        assert!(search(&catalog, "no such machine").is_empty());
    }

    #[test]
    fn the_brands_have_all_machines_once_with_the_generic_machines_first() {
        let catalog = MachineCatalog::builtin();
        let groups = brands(&catalog);
        assert_eq!(groups[0].0, None, "the Generic machines first");
        assert_eq!(groups[0].1[0].id, GENERIC_MACHINE);
        let count: usize = groups.iter().map(|(_, ms)| ms.len()).sum();
        assert_eq!(count, catalog.machines.len());
        let names: Vec<&str> = groups.iter().filter_map(|(b, _)| b.as_deref()).collect();
        let mut unique = names.clone();
        unique.dedup();
        assert_eq!(names, unique, "each brand is one section");
        assert!(names.contains(&"Brother") && names.contains(&"Tajima"));
        assert!(groups.iter().all(|(b, ms)| ms.iter().all(|m| m.brand == *b)));
    }

    #[test]
    fn your_machines_are_the_generic_machine_the_kept_the_last_and_your_own() {
        let mut st = state();
        let ids = |st: &AppState| -> Vec<String> { your_machines(st).iter().map(|m| m.id.clone()).collect() };
        assert_eq!(ids(&st), vec![GENERIC_MACHINE.to_string()]);
        st.settings.machine = Some("husqvarna_topaz20".into());
        for id in ["husqvarna_topaz20", "tajima_tmex_c1201", "generic_pes"] {
            assert!(st.machines.get(id).is_some(), "{id}");
            remember(&mut st.settings, id);
        }
        let now = ids(&st);
        assert_eq!(now.len(), 4, "{now:?}");
        assert_eq!(now[0], GENERIC_MACHINE);
        assert_eq!(now[1], "husqvarna_topaz20", "the machine of the first start");
        assert_eq!(
            now.iter().filter(|id| *id == "husqvarna_topaz20").count(),
            1,
            "each machine once"
        );
        assert!(now.contains(&"generic_pes".to_string()));
        // A machine that is not in the catalog any more does not show.
        remember(&mut st.settings, "a_machine_that_was_removed");
        assert!(!ids(&st).contains(&"a_machine_that_was_removed".to_string()));
        // Your own machine shows once, also when you picked it last.
        let lib = st.machines.get("husqvarna_topaz20").unwrap().clone();
        let own = st.save_user_machine(copy_for_user(&lib), None).unwrap();
        remember(&mut st.settings, &own);
        let now = ids(&st);
        assert_eq!(now.iter().filter(|id| **id == own).count(), 1, "{now:?}");
    }

    /// The audit of 2026-12-17: a text with no letter or digit finds no
    /// machine, a name in another script can be found, and a brand with
    /// other capital letters is in the section of its brand.
    #[test]
    fn search_and_brands_of_the_machines_of_the_user() {
        let mut catalog = MachineCatalog::builtin();
        assert!(search(&catalog, "—").is_empty());
        assert!(search(&catalog, "ブラザー").is_empty());
        let mut mine = catalog.get("husqvarna_topaz20").unwrap().clone();
        mine.id = "mine".into();
        mine.name = "刺しゅう機 PE".into();
        mine.brand = Some("brother".into());
        catalog.machines.push(mine);
        let found: Vec<&str> = search(&catalog, "刺しゅう").iter().map(|m| m.id.as_str()).collect();
        assert_eq!(found, ["mine"]);
        let groups = brands(&catalog);
        let brother: Vec<_> = groups
            .iter()
            .filter(|(b, _)| b.as_deref().is_some_and(|b| b.eq_ignore_ascii_case("brother")))
            .collect();
        assert_eq!(brother.len(), 1, "one section for Brother");
        assert!(brother[0].1.iter().any(|m| m.id == "mine"));
    }

    #[test]
    fn the_last_machines_are_kept_newest_first() {
        let mut s = Settings::default();
        for i in 0..10 {
            remember(&mut s, &format!("m{i}"));
        }
        remember(&mut s, "m7");
        assert_eq!(s.recent_machines.len(), RECENT);
        assert_eq!(s.recent_machines[0], "m7");
        assert_eq!(s.recent_machines[1], "m9");
        assert_eq!(s.recent_machines.iter().filter(|m| *m == "m7").count(), 1);
    }

    #[test]
    fn the_details_give_the_formats_the_largest_hoop_and_the_needles() {
        let st = state();
        let topaz = st.machines.get("husqvarna_topaz20").unwrap();
        let text = details(topaz, &st.hoops);
        assert!(text.starts_with("Files: VP3"), "{text}");
        // The DESIGNER Crown Hoop: 260 mm high on the machine.
        assert!(text.contains("largest hoop 200 × 260 mm"), "{text}");
        let multi = st
            .machines
            .machines
            .iter()
            .find(|m| m.needles.is_some_and(|n| n > 1))
            .unwrap();
        let text = details(multi, &st.hoops);
        assert!(text.contains(&format!("{} needles", multi.needles.unwrap())), "{text}");
    }

    #[test]
    fn a_copy_for_the_user_has_the_values_a_new_name_and_no_id() {
        let st = state();
        let topaz = st.machines.get("husqvarna_topaz20").unwrap();
        let copy = copy_for_user(topaz);
        assert!(copy.id.is_empty());
        assert_eq!(copy.name, format!("{} (mine)", topaz.name));
        assert_eq!(copy.formats, topaz.formats);
        assert_eq!(copy.hoops, topaz.hoops);
        assert_eq!(copy.stitches_per_minute, topaz.stitches_per_minute);
        // Each library machine makes a machine that the form can save.
        let mut st = st;
        for m in st.machines.machines.clone() {
            let copy = copy_for_user(&m);
            assert!(
                copy.formats
                    .iter()
                    .all(|f| crate::my_machines::FORMATS.contains(&f.as_str())),
                "{}",
                m.id
            );
            assert!(copy.formats.contains(&copy.default_format), "{}", m.id);
            let id = st
                .save_user_machine(copy, None)
                .unwrap_or_else(|e| panic!("{}: {e}", m.id));
            assert!(id.starts_with("my_"), "{id}");
        }
    }

    #[test]
    fn the_list_draws_closed_open_and_with_a_search() {
        let st = state();
        let ctx = egui::Context::default();
        let mut button = None;
        let filter = egui::Id::new(("machine_filter", "test"));
        for frame in 0..6 {
            let mut out = ctx.run_ui(Default::default(), |ui| {
                if frame == 4 {
                    ui.data_mut(|d| d.insert_temp(filter, "tajima".to_string()));
                }
                let (resp, picked) = list(ui, &st, "test", Some("husqvarna_topaz20"), 220.0, None);
                assert!(picked.is_none());
                button = Some(resp.id);
            });
            out.textures_delta.clear();
            if frame == 0 {
                egui::Popup::open_id(&ctx, button.unwrap().with("popup"));
            }
        }
        assert!(
            egui::Popup::is_id_open(&ctx, button.unwrap().with("popup")),
            "the list stays open"
        );
        assert_eq!(
            ctx.data(|d| d.get_temp::<String>(filter)).as_deref(),
            Some("tajima"),
            "an open list keeps its search text"
        );
        // A closed list forgets it.
        egui::Popup::close_id(&ctx, button.unwrap().with("popup"));
        let mut out = ctx.run_ui(Default::default(), |ui| {
            list(ui, &st, "test", Some("husqvarna_topaz20"), 220.0, None);
        });
        out.textures_delta.clear();
        assert!(ctx.data(|d| d.get_temp::<String>(filter)).is_none());
    }
}
