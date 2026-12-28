//! The library of teams (P32, ADR 0345): the list of a team as a file in the
//! folder `teams` next to the settings of the program. The files stay on this
//! computer; the program sends them nowhere.

use std::path::{Path, PathBuf};

use emb_model::{TeamColumn, TeamNames, TeamRow};
use serde::{Deserialize, Serialize};

use crate::app::AppState;
use crate::i18n::{fill, tr};

/// The file extension of a team (JSON).
const EXTENSION: &str = "team";
/// The largest file of a team, and the most rows that the program reads.
const MAX_BYTES: u64 = 8_000_000;
const MAX_ROWS: usize = 20_000;
/// The most columns of a team that the program reads.
const MAX_COLUMNS: usize = 50;

/// A column of a team: its lettering is a part of a design, not of the team.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Column {
    pub title: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub file_only: bool,
}

/// A team: the columns and the rows of its list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Team {
    pub name: String,
    pub columns: Vec<Column>,
    pub rows: Vec<TeamRow>,
}

impl Team {
    pub fn of(name: &str, tn: &TeamNames) -> Team {
        Team {
            name: name.to_string(),
            columns: (tn.columns.iter())
                .map(|c| Column {
                    title: c.title.clone(),
                    file_only: c.file_only,
                })
                .collect(),
            rows: tn.rows.clone(),
        }
    }

    pub fn load(path: &Path) -> Option<Team> {
        if emb_geom::fs::metadata(path).ok()?.len() > MAX_BYTES {
            return None;
        }
        let mut t: Team = serde_json::from_str(&emb_geom::fs::read_to_string(path).ok()?).ok()?;
        t.rows.truncate(MAX_ROWS);
        t.columns.truncate(MAX_COLUMNS);
        for r in &mut t.rows {
            r.values.truncate(MAX_COLUMNS);
        }
        Some(t)
    }

    /// The list of this team for the columns of `now`: a value goes to the
    /// column with its title, else to the next sewn column that got none. The
    /// columns for the names of files come too.
    pub fn names_for(&self, now: &TeamNames) -> TeamNames {
        let mut columns = now.columns.clone();
        for c in self.columns.iter().filter(|c| c.file_only) {
            if !columns.iter().any(|x| x.file_only && x.title == c.title) {
                columns.push(TeamColumn::for_file(&c.title));
            }
        }
        // The column of the team for each column of the design.
        let mut from: Vec<Option<usize>> = columns
            .iter()
            .map(|c| {
                self.columns
                    .iter()
                    .position(|x| x.file_only == c.file_only && x.title == c.title)
            })
            .collect();
        for i in 0..columns.len() {
            if from[i].is_none() && !columns[i].file_only {
                from[i] = (0..self.columns.len()).find(|k| !self.columns[*k].file_only && !from.contains(&Some(*k)));
            }
        }
        let rows = (self.rows.iter())
            .map(|r| TeamRow {
                values: from
                    .iter()
                    .map(|k| k.and_then(|k| r.values.get(k)).cloned().unwrap_or_default())
                    .collect(),
                quantity: r.quantity,
            })
            .collect();
        TeamNames { columns, rows }
    }
}

/// The folder of the teams of the user.
pub fn teams_dir() -> Option<PathBuf> {
    crate::workspace::settings_path()?.parent().map(|d| d.join("teams"))
}

/// The teams in `dir` in the order of their names, with their files.
pub fn teams_in(dir: &Path) -> Vec<(PathBuf, Team)> {
    let Ok(rd) = emb_geom::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut all: Vec<(PathBuf, Team)> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some(EXTENSION))
        .filter_map(|p| Team::load(&p).map(|t| (p, t)))
        .collect();
    all.sort_by_key(|(_, t)| t.name.to_lowercase());
    all
}

impl AppState {
    /// Saves the list of the design as a team in `dir`. The file of another
    /// team stays, and a team with the same name is replaced only when the
    /// user says it again.
    pub fn save_team(&mut self, dir: &Path, name: &str) -> Result<PathBuf, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err(tr("Type a name for the team.").into());
        }
        let tn = self.doc.design().team_names.clone().unwrap_or_default();
        if tn.rows.is_empty() {
            return Err(tr("The list has no names.").into());
        }
        emb_geom::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let same = |a: &str| a.to_lowercase() == name.to_lowercase();
        let there = teams_in(dir).into_iter().find(|(_, t)| same(&t.name)).map(|(p, _)| p);
        let text = serde_json::to_string_pretty(&Team::of(name, &tn)).map_err(|e| e.to_string())?;
        let path = match there {
            Some(p) => {
                let asked = &mut self.team_window.replace_team;
                if !asked.as_deref().is_some_and(same) {
                    *asked = Some(name.to_string());
                    return Err(fill(
                        "There is a team {}. Choose Save Team again to replace it.",
                        &[&name],
                    ));
                }
                emb_geom::file::write(&p, text).map_err(|e| format!("{}: {e}", p.display()))?;
                p
            }
            None => {
                let part = crate::teamnames::file_part(name);
                // The test for the file and the write are one step: a second
                // program can save a team now too.
                let claim = crate::output_files::Claim::default();
                let mut free = None;
                for n in 1..10_000 {
                    let number = if n == 1 { String::new() } else { format!("-{n}") };
                    let p = dir.join(format!("{part}{number}.{EXTENSION}"));
                    match crate::output_files::put_files(vec![(p.clone(), Some(text.clone().into_bytes()))], &claim) {
                        Ok(_) => {
                            free = Some(p);
                            break;
                        }
                        Err(crate::output_files::NotPut::Taken(_)) => {}
                        Err(e) => return Err(e.text()),
                    }
                }
                free.ok_or(tr("No folder for the teams."))?
            }
        };
        self.team_window.replace_team = None;
        self.team_window.teams = None;
        Ok(path)
    }

    /// Takes the names of the team in the file `path` for the design.
    pub fn open_team(&mut self, path: &Path) -> Result<usize, String> {
        let t = Team::load(path).ok_or_else(|| fill("The team {} cannot be read.", &[&path.display()]))?;
        let now = self.doc.design().team_names.clone().unwrap_or_default();
        // With no column, the values have no place.
        if now.columns.iter().all(|c| c.file_only) {
            return Err(tr("Add a column for the names first.").into());
        }
        let tn = t.names_for(&now);
        let n = tn.rows.len();
        self.team_window.team_name = t.name;
        self.team_window.replace_team = None;
        if tn != now {
            self.set_team_names(tn, None);
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use emb_model::{HoopCatalog, MachineCatalog, ObjectId};

    use super::*;

    fn list(columns: &[(&str, bool)], rows: &[&[&str]]) -> TeamNames {
        TeamNames {
            columns: columns
                .iter()
                .enumerate()
                .map(|(i, (t, file))| TeamColumn {
                    object: ObjectId(i as u64 + 1),
                    file_only: *file,
                    ..TeamColumn::for_file(t)
                })
                .collect(),
            rows: rows
                .iter()
                .map(|r| TeamRow {
                    values: r.iter().map(|v| v.to_string()).collect(),
                    quantity: 2,
                })
                .collect(),
        }
    }

    #[test]
    fn the_values_go_to_the_columns_with_their_titles() {
        let t = Team::of(
            "Bears",
            &list(
                &[("Name", false), ("Order", true), ("No", false)],
                &[&["Ann", "A1", "7"]],
            ),
        );
        let values = |now: &TeamNames| {
            let n = t.names_for(now);
            assert!(n.rows.iter().all(|r| r.values.len() == n.columns.len()));
            (n.columns.len(), n.rows[0].values.clone())
        };
        // Other order of the columns; the column for the file comes too.
        assert_eq!(
            values(&list(&[("No", false), ("Name", false)], &[])),
            (3, ["7", "Ann", "A1"].map(String::from).to_vec())
        );
        // Other titles: in their order.
        assert_eq!(
            values(&list(&[("Text", false), ("Digits", false)], &[])),
            (3, ["Ann", "7", "A1"].map(String::from).to_vec())
        );
    }

    /// A file with very many columns does not make the window slow (the review
    /// of P32).
    #[test]
    fn the_columns_of_a_team_have_a_limit() {
        let path = std::env::temp_dir().join(format!("emb-team-wide-{}.team", std::process::id()));
        let titles: Vec<String> = (0..5000).map(|i| format!("C{i}")).collect();
        let columns: Vec<(&str, bool)> = titles.iter().map(|t| (t.as_str(), true)).collect();
        let row: Vec<&str> = titles.iter().map(String::as_str).collect();
        let t = Team::of("Wide", &list(&columns, &[&row]));
        std::fs::write(&path, serde_json::to_string(&t).unwrap()).unwrap();
        let t = Team::load(&path).unwrap();
        assert_eq!((t.columns.len(), t.rows[0].values.len()), (MAX_COLUMNS, MAX_COLUMNS));
        std::fs::remove_file(path).ok();
    }

    /// Two programs that save a team with one file name at the same time: each
    /// team has its file (the review of P32).
    #[test]
    fn two_programs_save_a_team_at_the_same_time() {
        let dir = std::env::temp_dir().join(format!("emb-teams-two-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        let paths: Vec<_> = std::thread::scope(|s| {
            let jobs: Vec<_> = (0..8)
                .map(|i| {
                    let dir = &dir;
                    s.spawn(move || {
                        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
                        st.set_team_names(list(&[("Name", false)], &[&["Ann"]]), None);
                        // Different names, and one name for the file.
                        let name = ["A/B", "A:B", "A?B", "A*B", "A|B", "A<B", "A>B", "A\\B"][i];
                        (st.save_team(dir, name).unwrap(), name)
                    })
                })
                .collect();
            jobs.into_iter().map(|j| j.join().unwrap()).collect()
        });
        for (p, name) in &paths {
            assert_eq!(&Team::load(p).unwrap().name, name);
        }
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_team_is_saved_and_opened_and_not_written_over() {
        let dir = std::env::temp_dir().join(format!("emb-teams-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        let mut st = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        assert!(st.save_team(&dir, "Bears").is_err(), "no names");
        st.set_team_names(list(&[("Name", false)], &[&["Ann"], &["Bo"]]), None);
        let a = st.save_team(&dir, "Bears/U12").unwrap();
        // Another team with the same name of the file, and a reserved name.
        let b = st.save_team(&dir, "Bears:U12").unwrap();
        let c = st.save_team(&dir, "CON").unwrap();
        assert!(a != b && c.file_stem().unwrap() != "CON");
        st.set_team_names(list(&[("Name", false)], &[&["Cy"]]), None);
        assert!(st.save_team(&dir, "bears/u12").is_err(), "it asks first");
        assert_eq!(Team::load(&a).unwrap().rows.len(), 2);
        assert_eq!(st.save_team(&dir, "bears/u12").unwrap(), a);
        assert_eq!(Team::load(&a).unwrap().rows.len(), 1);
        assert_eq!(teams_in(&dir).len(), 3);
        // Open it in the design: one undo step, and none if nothing changes.
        assert_eq!(st.open_team(&b).unwrap(), 2);
        let steps = st.doc.undo_len();
        assert_eq!(st.open_team(&b).unwrap(), 2);
        assert_eq!(st.doc.undo_len(), steps);
        // A design with no column takes no names, and loses nothing.
        let mut other = AppState::new(HoopCatalog::builtin(), MachineCatalog::builtin(), String::new());
        assert!(other.open_team(&b).is_err() && other.doc.design().team_names.is_none());
        std::fs::write(dir.join("bad.team"), "{").unwrap();
        assert!(st.open_team(&dir.join("bad.team")).is_err());
        assert_eq!(teams_in(&dir).len(), 3);
        std::fs::remove_dir_all(dir).ok();
    }
}
