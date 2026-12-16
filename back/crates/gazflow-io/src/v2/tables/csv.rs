//! Lecture stricte des tables CSV : UTF-8, séparateur déclaré, en-têtes `nom[unité]`.
//!
//! Chaque erreur porte le fichier, la ligne physique (l'en-tête est la ligne 1) et la colonne.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use super::{TableError, units::Quantity};

pub(super) struct Column {
    pub name: String,
    pub unit: Option<String>,
}

pub(super) struct Record {
    pub line: usize,
    cells: Vec<String>,
}

/// Table lue. L'usage des colonnes et les cellules vides sont suivis pour le compte rendu.
pub(super) struct Table {
    pub file: String,
    columns: Vec<Column>,
    pub records: Vec<Record>,
    used: RefCell<BTreeSet<String>>,
    blanks: RefCell<BTreeMap<String, (String, Vec<usize>)>>,
}

/// Découpe une ligne selon le séparateur, avec guillemets doubles et `""` pour un guillemet.
fn split_line(file: &str, line: usize, text: &str, sep: char) -> Result<Vec<String>, TableError> {
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut was_quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    cell.push('"');
                } else {
                    quoted = false;
                }
            } else {
                cell.push(c);
            }
        } else if c == '"' && cell.trim().is_empty() && !was_quoted {
            quoted = true;
            was_quoted = true;
            cell.clear();
        } else if c == sep {
            cells.push(if was_quoted {
                std::mem::take(&mut cell)
            } else {
                cell.trim().to_string()
            });
            cell.clear();
            was_quoted = false;
        } else if was_quoted {
            if !c.is_whitespace() {
                return Err(TableError::new(
                    file,
                    line,
                    "",
                    "texte après le guillemet fermant",
                ));
            }
        } else {
            cell.push(c);
        }
    }
    if quoted {
        return Err(TableError::new(
            file,
            line,
            "",
            "guillemet non fermé (un retour à la ligne dans une cellule n'est pas accepté)",
        ));
    }
    cells.push(if was_quoted {
        cell
    } else {
        cell.trim().to_string()
    });
    Ok(cells)
}

fn parse_header(file: &str, cell: &str) -> Result<Column, TableError> {
    let bad = |m: &str| TableError::new(file, 1, cell, m);
    let (name, unit) = match cell.find('[') {
        None => (cell, None),
        Some(open) => {
            let Some(unit) = cell[open + 1..].strip_suffix(']') else {
                return Err(bad("unité mal formée : attendu nom[unité]"));
            };
            if unit.trim().is_empty() {
                return Err(bad("unité vide entre crochets"));
            }
            (cell[..open].trim_end(), Some(unit.trim().to_string()))
        }
    };
    if name.is_empty() {
        return Err(bad("nom de colonne vide"));
    }
    Ok(Column {
        name: name.to_string(),
        unit,
    })
}

impl Table {
    pub fn parse(file: &str, bytes: &[u8], sep: char) -> Result<Self, TableError> {
        let text = std::str::from_utf8(bytes)
            .map_err(|e| TableError::new(file, 1, "", format!("fichier non UTF-8 : {e}")))?;
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut lines = text.lines().enumerate().map(|(i, l)| (i + 1, l));
        let Some((header_line, header)) = lines.find(|(_, l)| !l.trim().is_empty()) else {
            return Err(TableError::new(file, 1, "", "fichier vide : en-tête absent"));
        };
        if header_line != 1 {
            return Err(TableError::new(
                file,
                header_line,
                "",
                "l'en-tête doit être la première ligne",
            ));
        }
        let mut columns: Vec<Column> = Vec::new();
        for cell in split_line(file, 1, header, sep)? {
            let column = parse_header(file, &cell)?;
            if columns.iter().any(|c| c.name == column.name) {
                return Err(TableError::new(file, 1, &column.name, "colonne en double"));
            }
            columns.push(column);
        }
        let mut records = Vec::new();
        for (line, raw) in lines {
            if raw.trim().is_empty() {
                continue;
            }
            let cells = split_line(file, line, raw, sep)?;
            if cells.len() != columns.len() {
                return Err(TableError::new(
                    file,
                    line,
                    "",
                    format!(
                        "{} cellules au lieu de {} (séparateur déclaré : {:?})",
                        cells.len(),
                        columns.len(),
                        sep
                    ),
                ));
            }
            records.push(Record { line, cells });
        }
        Ok(Self {
            file: file.to_string(),
            columns,
            records,
            used: RefCell::default(),
            blanks: RefCell::default(),
        })
    }

    fn column(&self, name: &str) -> Option<(usize, &Column)> {
        self.used.borrow_mut().insert(name.to_string());
        self.columns.iter().enumerate().find(|(_, c)| c.name == name)
    }

    /// Refuse les colonnes qu'aucun lecteur n'a demandées (faute de frappe probable).
    pub fn reject_unknown_columns(&self) -> Result<(), TableError> {
        let used = self.used.borrow();
        match self.columns.iter().find(|c| !used.contains(&c.name)) {
            Some(c) => Err(TableError::new(&self.file, 1, &c.name, "colonne inconnue")),
            None => Ok(()),
        }
    }

    /// Colonnes laissées vides : (colonne, signification, lignes).
    pub fn blanks(&self) -> Vec<(String, String, Vec<usize>)> {
        self.blanks
            .borrow()
            .iter()
            .map(|(c, (m, l))| (c.clone(), m.clone(), l.clone()))
            .collect()
    }

    pub fn rows(&self) -> impl Iterator<Item = Row<'_>> {
        (0..self.records.len()).map(|index| Row { table: self, index })
    }
}

/// Une ligne de table, avec des accesseurs typés qui localisent leurs erreurs.
#[derive(Clone, Copy)]
pub(super) struct Row<'a> {
    table: &'a Table,
    index: usize,
}

type Cell<'a> = Option<(&'a str, Option<&'a str>)>;

impl Row<'_> {
    pub fn line(&self) -> usize {
        self.table.records[self.index].line
    }

    pub fn file(&self) -> &str {
        &self.table.file
    }

    pub fn err(&self, column: &str, message: impl Into<String>) -> TableError {
        TableError::new(&self.table.file, self.line(), column, message)
    }

    fn cell(&self, name: &str, required: bool) -> Result<Cell<'_>, TableError> {
        let Some((i, column)) = self.table.column(name) else {
            if required {
                return Err(TableError::new(
                    &self.table.file,
                    1,
                    name,
                    "colonne obligatoire absente",
                ));
            }
            return Ok(None);
        };
        let value = self.table.records[self.index].cells[i].as_str();
        Ok(Some((value, column.unit.as_deref())).filter(|_| !value.is_empty()))
    }

    fn note_blank(&self, name: &str, meaning: &str) {
        let mut blanks = self.table.blanks.borrow_mut();
        blanks
            .entry(name.to_string())
            .or_insert_with(|| (meaning.to_string(), Vec::new()))
            .1
            .push(self.line());
    }

    fn require_no_unit(&self, name: &str) -> Result<(), TableError> {
        match self.table.column(name) {
            Some((_, c)) if c.unit.is_some() => Err(TableError::new(
                &self.table.file,
                1,
                name,
                "unité inattendue sur une colonne de texte",
            )),
            _ => Ok(()),
        }
    }

    /// Texte obligatoire non vide.
    pub fn text(&self, name: &str) -> Result<String, TableError> {
        self.require_no_unit(name)?;
        match self.cell(name, true)? {
            Some((v, _)) => Ok(v.to_string()),
            None => Err(self.err(name, "valeur obligatoire absente")),
        }
    }

    /// Texte facultatif ; une cellule vide est consignée avec `meaning`.
    pub fn opt_text(&self, name: &str, meaning: &str) -> Result<Option<String>, TableError> {
        self.require_no_unit(name)?;
        let value = self.cell(name, false)?.map(|(v, _)| v.to_string());
        if value.is_none() {
            self.note_blank(name, meaning);
        }
        Ok(value)
    }

    fn convert(
        &self,
        name: &str,
        raw: &str,
        unit: Option<&str>,
        quantity: Quantity,
    ) -> Result<f64, TableError> {
        let Some(unit) = unit else {
            return Err(TableError::new(
                &self.table.file,
                1,
                name,
                format!(
                    "unité absente de l'en-tête (écrire {name}[unité], unités acceptées : {})",
                    quantity.accepted()
                ),
            ));
        };
        let value: f64 = raw.parse().map_err(|_| {
            let hint = if raw.contains(',') {
                " (la virgule décimale n'est pas acceptée : utiliser le point)"
            } else {
                ""
            };
            self.err(name, format!("valeur numérique invalide {raw:?}{hint}"))
        })?;
        if !value.is_finite() {
            return Err(self.err(name, format!("valeur non finie {raw:?}")));
        }
        quantity.to_si(unit, value).map_err(|why| {
            let at = if why.starts_with("unité") { 1 } else { self.line() };
            TableError::new(&self.table.file, at, name, why)
        })
    }

    /// Nombre obligatoire, converti en unités SI.
    pub fn num(&self, name: &str, quantity: Quantity) -> Result<f64, TableError> {
        match self.cell(name, true)? {
            Some((raw, unit)) => self.convert(name, raw, unit, quantity),
            None => Err(self.err(name, "valeur obligatoire absente")),
        }
    }

    pub fn opt_num(
        &self,
        name: &str,
        quantity: Quantity,
        meaning: &str,
    ) -> Result<Option<f64>, TableError> {
        match self.cell(name, false)? {
            Some((raw, unit)) => self.convert(name, raw, unit, quantity).map(Some),
            None => {
                self.note_blank(name, meaning);
                Ok(None)
            }
        }
    }

    pub fn boolean(&self, name: &str) -> Result<bool, TableError> {
        self.bool_inner(name, true)?
            .ok_or_else(|| self.err(name, "valeur obligatoire absente"))
    }

    pub fn opt_bool(&self, name: &str, meaning: &str) -> Result<Option<bool>, TableError> {
        let value = self.bool_inner(name, false)?;
        if value.is_none() {
            self.note_blank(name, meaning);
        }
        Ok(value)
    }

    fn bool_inner(&self, name: &str, required: bool) -> Result<Option<bool>, TableError> {
        self.require_no_unit(name)?;
        match self.cell(name, required)? {
            Some(("true", _)) => Ok(Some(true)),
            Some(("false", _)) => Ok(Some(false)),
            Some((raw, _)) => Err(self.err(
                name,
                format!("booléen attendu (true ou false), lu {raw:?}"),
            )),
            None => Ok(None),
        }
    }

    /// Liste de nombres séparés par des espaces, dans l'unité déclarée `[gaslib]`.
    pub fn opt_list(&self, name: &str, meaning: &str) -> Result<Option<Vec<f64>>, TableError> {
        match self.cell(name, false)? {
            None => {
                self.note_blank(name, meaning);
                Ok(None)
            }
            Some((raw, unit)) => {
                if unit != Some("gaslib") {
                    return Err(TableError::new(
                        &self.table.file,
                        1,
                        name,
                        "coefficients : unité [gaslib] attendue (base polynomiale et unités du format GasLib)",
                    ));
                }
                raw.split_whitespace()
                    .map(|part| {
                        part.parse::<f64>()
                            .ok()
                            .filter(|v| v.is_finite())
                            .ok_or_else(|| self.err(name, format!("coefficient invalide {part:?}")))
                    })
                    .collect::<Result<Vec<_>, _>>()
                    .map(Some)
            }
        }
    }

    fn pick<'c>(&self, name: &str, value: &str, allowed: &[&'c str]) -> Result<&'c str, TableError> {
        allowed.iter().find(|a| **a == value).copied().ok_or_else(|| {
            self.err(
                name,
                format!("valeur {value:?} inconnue, attendu : {}", allowed.join(", ")),
            )
        })
    }

    /// Choix obligatoire dans une liste fermée de mots.
    pub fn choice<'c>(&self, name: &str, allowed: &[&'c str]) -> Result<&'c str, TableError> {
        let value = self.text(name)?;
        self.pick(name, &value, allowed)
    }

    pub fn opt_choice<'c>(
        &self,
        name: &str,
        allowed: &[&'c str],
        meaning: &str,
    ) -> Result<Option<&'c str>, TableError> {
        match self.opt_text(name, meaning)? {
            None => Ok(None),
            Some(value) => self.pick(name, &value, allowed).map(Some),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::split_line;

    #[test]
    fn quoted_identifiers_keep_significant_spaces() {
        let row = split_line("nodes.csv", 2, r#" a , " a" ,"""a""","a " "#, ',').unwrap();
        assert_eq!(row, ["a", " a", "\"a\"", "a "]);
        assert!(split_line("nodes.csv", 2, r#""a"x,b"#, ',').is_err());
    }
}
