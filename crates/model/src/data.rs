//! Data files a model reads: a column of a CSV file for `empirical(file:
//! ...)` and `discrete(file: ...)`, and a source's `arrival_times`.
//!
//! The model names a file by a path relative to the model file (in a
//! project, to the project folder): `data/service.csv`. Who reads it is up
//! to the caller ([`DataFiles`]): the command line reads next to the model,
//! the server reads the project at the version being run.

use std::collections::BTreeMap;

/// Most values a data file's column may have.
pub const MOST_ROWS: usize = 1_000_000;

/// Reads the data files a model names, by their path as written.
pub trait DataFiles {
    fn read(&self, path: &str) -> Result<String, String>;
}

/// For a model given as text only: it can't read data files.
pub struct NoDataFiles;

impl DataFiles for NoDataFiles {
    fn read(&self, path: &str) -> Result<String, String> {
        Err(format!(
            "can't read `{path}`: data files are read for a model file or a project, not for a model given as text"
        ))
    }
}

/// A data file's path must stay inside the folder the model is in: relative,
/// without `..`, and a `.csv`, `.tsv` or `.txt` file.
pub fn check_path(path: &str) -> Result<(), String> {
    let bad = |why: &str| Err(format!("the data file `{path}` {why}"));
    if path.is_empty() {
        return Err("a data file needs a path, like `data/service.csv`".into());
    }
    if path.starts_with('/') || path.starts_with('\\') || path.contains(':') {
        return bad("must be a path relative to the model, like `data/service.csv`");
    }
    if path
        .split(['/', '\\'])
        .any(|part| part == ".." || part.is_empty())
    {
        return bad("must stay in the model's folder (no `..` or empty parts)");
    }
    let lower = path.to_ascii_lowercase();
    if ![".csv", ".tsv", ".txt"]
        .iter()
        .any(|ext| lower.ends_with(ext))
    {
        return bad("must be a `.csv`, `.tsv` or `.txt` file");
    }
    Ok(())
}

/// `file: data/x.csv, column: minutes, unit: min` inside a distribution's
/// parentheses, or `None` when the text doesn't start with `file:`.
pub struct FileArgs {
    pub file: String,
    pub column: Option<String>,
    pub unit: Option<String>,
}

impl FileArgs {
    pub fn parse(what: &str, inner: &str) -> Option<Result<FileArgs, String>> {
        if !inner.trim_start().starts_with("file:") {
            return None;
        }
        let mut args = FileArgs {
            file: String::new(),
            column: None,
            unit: None,
        };
        for arg in inner.split(',') {
            let Some((key, value)) = arg.split_once(':') else {
                return Some(Err(format!(
                    "`{what}` from a file takes `file:`, `column:` and `unit:`, got `{}`",
                    arg.trim()
                )));
            };
            let value = value.trim().trim_matches('"').to_string();
            let slot = match key.trim() {
                "file" => &mut args.file,
                "column" => args.column.get_or_insert_default(),
                "unit" => args.unit.get_or_insert_default(),
                other => {
                    return Some(Err(format!(
                        "`{what}` from a file has no `{other}` (expected: file, column, unit)"
                    )));
                }
            };
            *slot = value;
        }
        Some(check_path(&args.file).map(|()| args))
    }
}

/// The values of one column of a data file, as numbers. A file with several
/// columns needs `column`. Values can't be negative.
pub fn read_column(
    data: &dyn DataFiles,
    path: &str,
    column: Option<&str>,
) -> Result<Vec<f64>, String> {
    check_path(path)?;
    let text = data.read(path)?;
    let values = parse_column(&text, path, column, "`column:`")?;
    if values.is_empty() {
        return Err(format!("{path} has no values"));
    }
    if values.len() > MOST_ROWS {
        return Err(format!(
            "{path} has {} values; a data file may have at most {MOST_ROWS}",
            values.len()
        ));
    }
    Ok(values)
}

/// Values and their cumulative shares (for `discrete`): each different value
/// once, as likely as it's frequent.
pub fn frequencies(values: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let mut counts: BTreeMap<u64, (f64, usize)> = BTreeMap::new();
    for v in values {
        // Ordered by value: the bits of a non-negative float sort like it.
        counts.entry(v.to_bits()).or_insert((*v, 0)).1 += 1;
    }
    let total = values.len() as f64;
    let mut running = 0;
    let mut out = (
        Vec::with_capacity(counts.len()),
        Vec::with_capacity(counts.len()),
    );
    for (v, n) in counts.into_values() {
        running += n;
        out.0.push(v);
        out.1.push(running as f64 / total);
    }
    if let Some(last) = out.1.last_mut() {
        *last = 1.0;
    }
    out
}

// --- CSV --------------------------------------------------------------------

/// The separator of a CSV text: the one the first line uses most, if any.
fn separator(text: &str) -> Option<char> {
    let first = text.lines().next().unwrap_or("");
    [',', ';', '\t']
        .into_iter()
        .max_by_key(|s| first.matches(*s).count())
        .filter(|s| first.contains(*s))
}

/// The fields of each non-blank line.
fn rows(text: &str) -> impl Iterator<Item = Vec<String>> + '_ {
    let separator = separator(text);
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(move |line| match separator {
            Some(s) => line
                .split(s)
                .map(|f| f.trim().trim_matches('"').to_string())
                .collect(),
            None => vec![line.trim().trim_matches('"').to_string()],
        })
}

fn is_number(field: &str) -> bool {
    field.replace(',', ".").parse::<f64>().is_ok()
}

/// The columns of a CSV text: the header's names, or `1`, `2`... when the
/// first row is already data.
pub fn columns(text: &str) -> Vec<String> {
    let Some(first) = rows(text).next() else {
        return Vec::new();
    };
    if first.iter().all(|f| is_number(f)) {
        (1..=first.len()).map(|n| n.to_string()).collect()
    } else {
        first
    }
}

/// How many data rows a CSV text has (not counting a header).
pub fn row_count(text: &str) -> usize {
    let mut rows = rows(text);
    match rows.next() {
        None => 0,
        Some(first) => rows.count() + usize::from(first.iter().all(|f| is_number(f))),
    }
}

/// The values of one column of a CSV text (or a plain list, one per line).
/// `column` is a header name or a 1-based position; without it, the text
/// must have a single column. A first row that isn't numeric is a header.
/// Blank cells are skipped; a decimal comma is fine when the separator
/// isn't a comma. `name` is the file's name and `pick` how to choose a
/// column, for messages.
pub fn parse_column(
    text: &str,
    name: &str,
    column: Option<&str>,
    pick: &str,
) -> Result<Vec<f64>, String> {
    let separator = separator(text);
    let mut rows = rows(text);
    let Some(first) = rows.next() else {
        return Err(format!("{name} is empty"));
    };
    let header = !first.iter().all(|f| is_number(f));
    let index = match column {
        None if first.len() == 1 => 0,
        None => {
            return Err(format!(
                "{} has {} columns: pick one with {pick} ({})",
                name,
                first.len(),
                if header {
                    first.join(", ")
                } else {
                    format!("1 to {}", first.len())
                }
            ));
        }
        Some(c) => match c.parse::<usize>() {
            Ok(n) if (1..=first.len()).contains(&n) => n - 1,
            _ => first.iter().position(|h| header && h == c).ok_or_else(|| {
                format!(
                    "{} has no column `{c}` ({})",
                    name,
                    if header {
                        first.join(", ")
                    } else {
                        format!("columns 1 to {}", first.len())
                    }
                )
            })?,
        },
    };
    let data_rows: Vec<Vec<String>> = if header {
        rows.collect()
    } else {
        std::iter::once(first).chain(rows).collect()
    };
    let mut values = Vec::with_capacity(data_rows.len());
    for (i, row) in data_rows.iter().enumerate() {
        let Some(field) = row.get(index).filter(|f| !f.is_empty()) else {
            continue; // a blank cell
        };
        let field = if separator == Some(',') {
            field.clone()
        } else {
            field.replace(',', ".")
        };
        let v = field
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .ok_or_else(|| {
                format!(
                    "{}: row {} has `{field}`, not a number",
                    name,
                    i + 1 + usize::from(header)
                )
            })?;
        if v < 0.0 {
            return Err(format!(
                "{}: row {} has a negative value ({v})",
                name,
                i + 1 + usize::from(header)
            ));
        }
        values.push(v);
    }
    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_stay_in_the_model_folder() {
        assert!(check_path("data/service.csv").is_ok());
        assert!(check_path("arrivals.TXT").is_ok());
        for bad in [
            "",
            "/etc/passwd.csv",
            "../other/x.csv",
            "data/../../x.csv",
            "C:/x.csv",
            "data//x.csv",
            "data/x.yaml",
        ] {
            assert!(check_path(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn file_arguments() {
        assert!(FileArgs::parse("empirical", "1 min, 2 min").is_none());
        let args = FileArgs::parse("empirical", "file: data/s.csv, column: minutes, unit: min")
            .unwrap()
            .unwrap();
        assert_eq!(args.file, "data/s.csv");
        assert_eq!(args.column.as_deref(), Some("minutes"));
        assert_eq!(args.unit.as_deref(), Some("min"));
        let err = FileArgs::parse("empirical", "file: s.csv, sheet: 2")
            .unwrap()
            .err()
            .unwrap();
        assert!(err.contains("no `sheet`"), "{err}");
        assert!(
            FileArgs::parse("empirical", "file: ../s.csv")
                .unwrap()
                .is_err()
        );
    }

    #[test]
    fn columns_and_values() {
        let text = "who;minutes\nana;1,5\nbia;\nana;2\n";
        assert_eq!(columns(text), ["who", "minutes"]);
        assert_eq!(row_count(text), 3);
        assert_eq!(
            parse_column(text, "t.csv", Some("minutes"), "x").unwrap(),
            [1.5, 2.0]
        );
        assert_eq!(
            parse_column(text, "t.csv", Some("2"), "x").unwrap(),
            [1.5, 2.0]
        );
        assert!(
            parse_column(text, "t.csv", None, "`column:`")
                .unwrap_err()
                .contains("pick one with `column:` (who, minutes)")
        );
        assert_eq!(row_count("3\n4\n"), 2);
        assert_eq!(columns("3,4\n"), ["1", "2"]);
    }

    #[test]
    fn frequencies_sum_to_one() {
        let (values, cumulative) = frequencies(&[2.0, 1.0, 2.0, 3.0]);
        assert_eq!(values, [1.0, 2.0, 3.0]);
        assert_eq!(cumulative, [0.25, 0.75, 1.0]);
    }
}
