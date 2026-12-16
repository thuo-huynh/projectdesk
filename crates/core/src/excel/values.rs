//! Normalised field values, so app values, Excel cells and the baseline compare as plain strings.

use std::collections::{BTreeMap, HashMap};

use chrono::{Duration, NaiveDate};
use umya_spreadsheet::{CellRawValue, Worksheet};

use super::columns::Field;
use crate::domain::{WorkItem, WorkItemType};

/// A row's synced values. A missing field means an empty cell.
pub(crate) type Values = BTreeMap<Field, String>;

pub(crate) fn type_label(kind: WorkItemType) -> &'static str {
    match kind {
        WorkItemType::Task => "Task",
        WorkItemType::Bug => "Bug",
        WorkItemType::Feature => "Feature",
        WorkItemType::ChangeRequest => "Change request",
        WorkItemType::Epic => "Epic",
        WorkItemType::Milestone => "Milestone",
    }
}

pub(crate) fn parse_type_label(label: &str) -> Option<WorkItemType> {
    let l = label.trim().to_lowercase();
    WorkItemType::ALL
        .iter()
        .copied()
        .find(|k| type_label(*k).to_lowercase() == l || k.as_str() == l || (l == "change" && *k == WorkItemType::ChangeRequest))
}

pub(crate) fn number(value: f64) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    if rounded.fract() == 0.0 {
        format!("{rounded:.0}")
    } else {
        format!("{rounded}")
    }
}

fn excel_epoch() -> NaiveDate {
    NaiveDate::from_ymd_opt(1899, 12, 30).expect("valid date")
}

pub(crate) fn date_to_serial(iso: &str) -> Option<f64> {
    NaiveDate::parse_from_str(iso, "%Y-%m-%d").ok().map(|d| (d - excel_epoch()).num_days() as f64)
}

fn serial_to_date(serial: f64) -> String {
    (excel_epoch() + Duration::days(serial.floor() as i64)).format("%Y-%m-%d").to_string()
}

fn parse_date_text(text: &str) -> Option<String> {
    for format in ["%Y-%m-%d", "%d/%m/%Y", "%d-%b-%Y", "%d %b %Y", "%Y/%m/%d", "%d.%m.%Y"] {
        if let Ok(d) = NaiveDate::parse_from_str(text, format) {
            return Some(d.format("%Y-%m-%d").to_string());
        }
    }
    None
}

/// Sorted, de-duplicated, upper-case keys joined by ", ".
pub(crate) fn key_list(keys: impl IntoIterator<Item = String>) -> String {
    let mut keys: Vec<String> = keys.into_iter().map(|k| k.trim().to_uppercase()).filter(|k| !k.is_empty()).collect();
    keys.sort_by_key(|k| (k.split('-').next().unwrap_or("").to_string(), k.rsplit('-').next().and_then(|n| n.parse::<i64>().ok())));
    keys.dedup();
    keys.join(", ")
}

/// The app's values for one work item. `predecessors` maps a work item id to its predecessors' keys.
pub(crate) fn app_values(item: &WorkItem, predecessors: &HashMap<String, Vec<String>>) -> Values {
    let mut v = Values::new();
    let mut put = |field: Field, value: Option<String>| {
        if let Some(value) = value.filter(|s| !s.is_empty()) {
            v.insert(field, value);
        }
    };
    put(Field::Type, Some(type_label(item.kind).into()));
    put(Field::Title, Some(item.title.clone()));
    put(Field::Status, Some(item.state.clone()));
    put(Field::Assignee, item.assignee.clone());
    put(Field::PlannedStart, item.planned_start.clone());
    put(Field::PlannedEnd, item.planned_end.clone());
    put(Field::ActualStart, item.actual_start.clone());
    put(Field::ActualEnd, item.actual_end.clone());
    put(Field::EstimateHours, item.estimate_hours.map(number));
    put(Field::SpentHours, item.spent_hours.map(number));
    put(Field::Points, item.estimate_points.map(number));
    put(Field::Progress, Some(item.derived_progress.to_string()));
    put(Field::DependsOn, predecessors.get(&item.id).map(|keys| key_list(keys.clone())));
    put(Field::Sprint, item.sprint.clone());
    v
}

/// A cell's text as the user sees it, trimmed. Formulas read their cached result.
pub(crate) fn cell_text(sheet: &Worksheet, col: u32, row: u32) -> String {
    sheet.cell((col, row)).map(|c| c.value().trim().to_string()).unwrap_or_default()
}

fn cell_number(sheet: &Worksheet, col: u32, row: u32) -> Option<f64> {
    let cell = sheet.cell((col, row))?;
    match cell.raw_value() {
        CellRawValue::Numeric(n) => Some(*n),
        _ => None,
    }
}

/// Reads one row's mapped cells and normalises them. Returns the problem for a value that
/// cannot be read (a bad date or number); name lookups happen later.
pub(crate) fn row_values(sheet: &Worksheet, row: u32, columns: &BTreeMap<Field, u32>) -> Result<Values, String> {
    let mut v = Values::new();
    for (&field, &col) in columns {
        if field == Field::Key {
            continue;
        }
        let text = cell_text(sheet, col, row);
        let numeric = cell_number(sheet, col, row);
        if text.is_empty() && numeric.is_none() {
            continue;
        }
        let value = if field.is_date() {
            match numeric {
                Some(serial) => serial_to_date(serial),
                None => parse_date_text(&text).ok_or_else(|| format!("{} \"{text}\" is not a date", field.header()))?,
            }
        } else if field.is_number() {
            let n = numeric.or_else(|| text.replace(',', ".").parse().ok());
            number(n.ok_or_else(|| format!("{} \"{text}\" is not a number", field.header()))?)
        } else if field == Field::Progress {
            let n = numeric.or_else(|| {
                let t = text.trim_end_matches('%').trim();
                t.parse::<f64>().ok().map(|p| if text.ends_with('%') { p / 100.0 } else { p })
            });
            let n = n.ok_or_else(|| format!("Progress \"{text}\" is not a percentage"))?;
            let percent = if n <= 1.0 { n * 100.0 } else { n };
            if !(0.0..=100.0).contains(&percent) {
                return Err(format!("Progress \"{text}\" is not between 0% and 100%"));
            }
            format!("{}", percent.round() as i64)
        } else if field == Field::DependsOn {
            key_list(text.split([',', ';', ' ']).map(String::from))
        } else {
            text
        };
        if !value.is_empty() {
            v.insert(field, value);
        }
    }
    Ok(v)
}
