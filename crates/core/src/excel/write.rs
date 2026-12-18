//! Writing the workbook: Work items rows and the generated Timeline, Summary, Guide, _lists and _meta
//! sheets (SPEC 6.1). Generated sheets are rewritten in place on every sync, so their order is kept.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use umya_spreadsheet::{
    ConditionalFormatValues, ConditionalFormatting, ConditionalFormattingRule, DataValidation, DataValidationValues,
    DataValidations, Formula, PatternValues, Style, Workbook, Worksheet,
};

use super::columns::{Field, COMPUTED, USER_COLUMN};
use super::values::{date_to_serial, type_label, Values};
use crate::domain::{Member, Project, Sprint, State, WorkItem, WorkItemType};
use crate::store::{add_days, days_between, now};

pub(crate) const WORK_ITEMS: &str = "Work items";
const TIMELINE: &str = "Timeline";
const SUMMARY: &str = "Summary";
const GUIDE: &str = "Guide";
const LISTS: &str = "_lists";
const META: &str = "_meta";
pub(crate) const SCHEMA_VERSION: i64 = 1;

const FONT: &str = "Arial";
const HEAD_EDIT: &str = "FF18181B";
const HEAD_RO: &str = "FFD4D4D8";
const HEAD_USER: &str = "FFFEF3C7";
const GRAY: &str = "FFF4F4F5";
const MUTED: &str = "FF71717A";
const TEXT: &str = "FF18181B";

/// Everything the writer needs about one project.
pub(crate) struct Context<'a> {
    pub project: &'a Project,
    pub items: &'a [WorkItem],
    pub members: &'a [Member],
    pub states: &'a [State],
    pub sprints: &'a [Sprint],
    pub values: &'a HashMap<String, Values>,
    /// The synced sheet and its custom header names.
    pub sheet: &'a str,
    pub column_map: &'a HashMap<String, Option<Field>>,
}

/// Column number → letters (1 → A, 27 → AA).
pub(crate) fn letter(mut col: u32) -> String {
    let mut s = String::new();
    while col > 0 {
        let rem = (col - 1) % 26;
        s.insert(0, (b'A' + rem as u8) as char);
        col = (col - 1) / 26;
    }
    s
}

fn style(sheet: &mut Worksheet, col: u32, row: u32, color: &str, bold: bool, fill: Option<&str>, size: f64) {
    let st = sheet.cell_mut((col, row)).style_mut();
    let font = st.font_mut();
    font.set_name(FONT).set_size(size).set_bold(bold);
    font.color_mut().set_argb_str(color);
    if let Some(fill) = fill {
        st.set_background_color(fill);
    }
}

fn number_format(sheet: &mut Worksheet, col: u32, row: u32, code: &str) {
    sheet.cell_mut((col, row)).style_mut().number_format_mut().set_format_code(code);
}

fn formula(sheet: &mut Worksheet, col: u32, row: u32, text: &str) {
    sheet.cell_mut((col, row)).set_formula(text.trim_start_matches('='));
}

fn text(sheet: &mut Worksheet, col: u32, row: u32, value: &str) {
    sheet.cell_mut((col, row)).set_value_string(value);
}

fn width(sheet: &mut Worksheet, col: u32, w: f64) {
    sheet.column_dimension_by_number_mut(col).set_width(w);
}

/// Clears a generated sheet's cells, rules and merges so it can be written again.
fn clear(sheet: &mut Worksheet) {
    let coordinates: Vec<(u32, u32)> =
        sheet.cells().iter().map(|c| (c.coordinate().col_num(), c.coordinate().row_num())).collect();
    for coordinate in coordinates {
        sheet.remove_cell(coordinate);
    }
    sheet.set_conditional_formatting_collection(Vec::new());
    sheet.merge_cells_mut().clear();
}

fn sheet_mut<'b>(book: &'b mut Workbook, name: &str) -> &'b mut Worksheet {
    if book.sheet_by_name(name).is_err() {
        book.new_sheet(name).expect("new sheet name is free");
    }
    book.sheet_by_name_mut(name).expect("sheet exists")
}

fn rule(sheet: &mut Worksheet, sqref: &str, expression: &str, fill: Option<&str>, font: Option<(&str, bool)>, priority: i32) {
    let mut st = Style::default();
    if let Some(fill) = fill {
        let pattern = st.fill_mut().pattern_fill_mut();
        pattern.set_pattern_type(PatternValues::Solid);
        pattern.background_color_mut().set_argb_str(fill);
        pattern.foreground_color_mut().set_argb_str(fill);
    }
    if let Some((color, bold)) = font {
        st.font_mut().set_bold(bold).color_mut().set_argb_str(color);
    }
    let mut f = Formula::default();
    f.set_string_value(expression);
    let mut r = ConditionalFormattingRule::default();
    r.set_type(ConditionalFormatValues::Expression).set_priority(priority).set_stop_if_true(true).set_style(st).set_formula(f);
    let mut cf = ConditionalFormatting::default();
    cf.sequence_of_references_mut().set_sqref(sqref);
    cf.add_conditional_collection(r);
    sheet.add_conditional_formatting_collection(cf);
}

/// The column of each field and computed header in the Work items sheet's header row.
pub(crate) fn header_columns(sheet: &Worksheet, custom: &HashMap<String, Option<Field>>) -> (BTreeMap<Field, u32>, HashMap<String, u32>) {
    let (max_col, _) = sheet.highest_column_and_row();
    let mut fields = BTreeMap::new();
    let mut others = HashMap::new();
    for col in 1..=max_col {
        let header = super::values::cell_text(sheet, col, 1);
        // A header the PM mapped (or set to Ignore, stored as None) wins over the default names.
        let exact = match custom.get(&super::columns::normalise_header(&header)) {
            Some(choice) => *choice,
            None => [Field::Key].into_iter().chain(Field::SYNCED).find(|f| f.header().eq_ignore_ascii_case(&header)),
        };
        match exact {
            Some(f) => {
                fields.entry(f).or_insert(col);
            }
            None if !header.is_empty() => {
                others.insert(header.to_lowercase(), col);
            }
            None => {}
        }
    }
    (fields, others)
}

/// Writes a fresh workbook for a project: every sheet, every work item.
pub(crate) fn new_workbook(ctx: &Context) -> Workbook {
    let mut book = umya_spreadsheet::new_file();
    book.sheet_mut(0).expect("first sheet").set_name(WORK_ITEMS);
    {
        let sheet = book.sheet_by_name_mut(WORK_ITEMS).expect("sheet");
        let mut col = 1;
        let mut put_head = |sheet: &mut Worksheet, name: &str, kind: &str, w: f64| {
            text(sheet, col, 1, name);
            let (fill, color) = match kind {
                "edit" => (HEAD_EDIT, "FFFFFFFF"),
                "user" => (HEAD_USER, "FF3F3F46"),
                _ => (HEAD_RO, "FF3F3F46"),
            };
            style(sheet, col, 1, color, true, Some(fill), 10.0);
            width(sheet, col, w);
            col += 1;
        };
        put_head(sheet, Field::Key.header(), "ro", 9.0);
        let widths = [15.0, 40.0, 13.0, 13.0, 12.0, 12.0, 13.0, 13.0, 10.0, 10.0, 7.0, 9.0, 15.0, 10.0];
        for (field, w) in Field::SYNCED.iter().zip(widths) {
            put_head(sheet, field.header(), "edit", w);
        }
        for (name, w) in COMPUTED.iter().zip([15.0, 9.0, 14.0, 16.0]) {
            put_head(sheet, name, "ro", w);
        }
        put_head(sheet, USER_COLUMN, "user", 30.0);
        sheet.row_dimension_mut(1).set_height(32.0);
        let (columns, others) = header_columns(sheet, &HashMap::new());
        for (index, item) in ctx.items.iter().enumerate() {
            let row = index as u32 + 2;
            write_row(sheet, row, &item.key, &ctx.values[&item.id], &columns);
            write_updated(sheet, row, item, &others);
        }
    }
    refresh_generated(&mut book, ctx);
    book.set_active_sheet(0);
    book
}

/// Writes a row's Key and synced values.
pub(crate) fn write_row(sheet: &mut Worksheet, row: u32, key: &str, values: &Values, columns: &BTreeMap<Field, u32>) {
    if let Some(&col) = columns.get(&Field::Key) {
        text(sheet, col, row, key);
        style(sheet, col, row, MUTED, false, Some(GRAY), 10.0);
    }
    for (&field, &col) in columns {
        if field != Field::Key {
            write_value(sheet, col, row, field, values.get(&field));
        }
    }
}

pub(crate) fn write_value(sheet: &mut Worksheet, col: u32, row: u32, field: Field, value: Option<&String>) {
    let cell = sheet.cell_mut((col, row));
    match value {
        None => {
            cell.set_value_string("");
        }
        Some(v) if field.is_date() => {
            match date_to_serial(v) {
                Some(serial) => cell.set_value_number(serial),
                None => cell.set_value_string(v.as_str()),
            };
            number_format(sheet, col, row, "dd-mmm-yyyy");
        }
        Some(v) if field.is_number() => {
            cell.set_value_number(v.parse::<f64>().unwrap_or(0.0));
        }
        Some(v) if field == Field::Progress => {
            cell.set_value_number(v.parse::<f64>().unwrap_or(0.0) / 100.0);
            number_format(sheet, col, row, "0%");
        }
        Some(v) => {
            cell.set_value_string(v.as_str());
        }
    }
    let cell = sheet.cell_mut((col, row));
    let font = cell.style_mut().font_mut();
    font.set_name(FONT).set_size(10.0);
}

pub(crate) fn write_updated(sheet: &mut Worksheet, row: u32, item: &WorkItem, others: &HashMap<String, u32>) {
    if let Some(&col) = others.get("updated") {
        let stamp: String = item.updated_at.chars().take(16).collect::<String>().replace('T', " ");
        text(sheet, col, row, &stamp);
        style(sheet, col, row, MUTED, false, Some(GRAY), 10.0);
    }
}

const GENERATED: [&str; 5] = [TIMELINE, SUMMARY, GUIDE, LISTS, META];

/// The generated sheets the app may write in this workbook: ones it wrote before (listed in its
/// `_meta`) and names that are still free. A sheet of the user's that happens to have one of these
/// names, or the synced sheet itself, is never touched.
fn owned_sheets(book: &Workbook, synced: &str) -> BTreeSet<&'static str> {
    let meta = book.sheet_by_name(META).ok();
    // Only a `_meta` the app wrote starts with its project id. Without one, the app wrote nothing.
    let meta_is_ours = meta.is_some_and(|m| super::values::cell_text(m, 1, 1) == "project_id");
    let listed: Option<Vec<String>> = meta.filter(|_| meta_is_ours).and_then(|m| {
        let (_, max_row) = m.highest_column_and_row();
        (1..=max_row)
            .find(|r| super::values::cell_text(m, 1, *r) == "generated")
            .map(|r| super::values::cell_text(m, 2, r).split(',').map(|s| s.trim().to_string()).collect())
    });
    GENERATED
        .into_iter()
        .filter(|name| *name != synced)
        .filter(|name| {
            book.sheet_by_name(name).is_err()
                || (meta_is_ours
                    && (*name == META
                        // Files written before the list existed: the app made all of them.
                        || listed.as_ref().is_none_or(|l| l.iter().any(|x| x == name))))
        })
        .collect()
}

/// Rewrites the computed columns of every data row, the Work items rules and dropdowns, and the
/// generated sheets the app owns.
pub(crate) fn refresh_generated(book: &mut Workbook, ctx: &Context) {
    let owned = owned_sheets(book, ctx.sheet);
    // In sheet order (Timeline, Summary, Guide, _lists, _meta), not the set's.
    for name in GENERATED.iter().filter(|n| owned.contains(*n)) {
        sheet_mut(book, name);
    }
    let (columns, others) = {
        let sheet = book.sheet_by_name(ctx.sheet).expect("Work items sheet");
        header_columns(sheet, ctx.column_map)
    };
    let letter_of = |f: Field| columns.get(&f).map(|c| letter(*c));
    let last_row = {
        let sheet = book.sheet_by_name(ctx.sheet).expect("Work items sheet");
        let key_col = columns.get(&Field::Key).copied().unwrap_or(1);
        let (_, max_row) = sheet.highest_column_and_row();
        (2..=max_row).rev().find(|r| !super::values::cell_text(sheet, key_col, *r).is_empty()).unwrap_or(1)
    };

    // Computed columns: Health, Variance (days), Hours used / estimate.
    if let (Some(ps), Some(pe), Some(as_), Some(ae), Some(est), Some(spent)) = (
        letter_of(Field::PlannedStart),
        letter_of(Field::PlannedEnd),
        letter_of(Field::ActualStart),
        letter_of(Field::ActualEnd),
        letter_of(Field::EstimateHours),
        letter_of(Field::SpentHours),
    ) {
        let sheet = book.sheet_by_name_mut(ctx.sheet).expect("Work items sheet");
        for row in 2..=last_row {
            let r = row;
            if let Some(&col) = others.get("health") {
                formula(sheet, col, row, &format!(
                    "IF({ae}{r}<>\"\",IF(AND({pe}{r}<>\"\",{ae}{r}>{pe}{r}),\"Done late\",\"Done on time\"),IF(AND({pe}{r}<>\"\",TODAY()>{pe}{r}),\"Overdue\",IF(AND({ps}{r}<>\"\",{as_}{r}=\"\",TODAY()>{ps}{r}),\"Late start\",IF(AND(N({est}{r})>0,N({spent}{r})>{est}{r}),\"Over estimate\",IF({pe}{r}=\"\",\"Unscheduled\",\"On track\")))))"
                ));
                style(sheet, col, row, TEXT, false, Some(GRAY), 10.0);
            }
            if let Some(&col) = others.get("variance (days)") {
                formula(sheet, col, row, &format!("IF({pe}{r}=\"\",\"\",IF({ae}{r}<>\"\",{ae}{r}-{pe}{r},IF(TODAY()>{pe}{r},TODAY()-{pe}{r},0)))"));
                number_format(sheet, col, row, "+0;-0;0");
                style(sheet, col, row, TEXT, false, Some(GRAY), 10.0);
            }
            if let Some(&col) = others.get("hours used / estimate") {
                formula(sheet, col, row, &format!("IF(N({est}{r})=0,\"\",N({spent}{r})/{est}{r})"));
                number_format(sheet, col, row, "0%");
                style(sheet, col, row, TEXT, false, Some(GRAY), 10.0);
            }
        }
        if let Some(&col) = others.get("health") {
            let h = letter(col);
            sheet.set_conditional_formatting_collection(Vec::new());
            let range = format!("{h}2:{h}{}", last_row.max(2));
            for (n, (label, bg, fg)) in [
                ("Overdue", "FFFDE2E2", "FFB91C1C"),
                ("Late start", "FFFFEDD5", "FFC2410C"),
                ("Over estimate", "FFFEF3C7", "FFA16207"),
                ("Done late", "FFF4F4F5", "FFB91C1C"),
            ]
            .iter()
            .enumerate()
            {
                rule(sheet, &range, &format!("${h}2=\"{label}\""), Some(bg), Some((fg, true)), n as i32 + 1);
            }
        }
    }

    if owned.contains(LISTS) {
        write_lists(book, ctx);
        add_dropdowns(book, ctx, &columns);
    }
    if owned.contains(TIMELINE) {
        write_timeline(book, ctx, &columns, &others, last_row);
    }
    if owned.contains(SUMMARY) {
        write_summary(book, ctx, &columns, &others);
    }
    if owned.contains(GUIDE) {
        write_guide(book);
    }
    if owned.contains(META) {
        write_meta(book, ctx, &owned);
    }
}

/// Status, Type, Assignee and Sprint dropdowns from the `_lists` sheet.
fn add_dropdowns(book: &mut Workbook, ctx: &Context, columns: &BTreeMap<Field, u32>) {
    let sheet = book.sheet_by_name_mut(ctx.sheet).expect("Work items sheet");
    let mut dvs = DataValidations::default();
    for (field, list_col, count) in [
        (Field::Status, "A", ctx.states.len()),
        (Field::Type, "B", WorkItemType::ALL.len()),
        (Field::Assignee, "C", ctx.members.len()),
        (Field::Sprint, "D", ctx.sprints.len()),
    ] {
        if let (Some(col), true) = (columns.get(&field), count > 0) {
            let l = letter(*col);
            let mut dv = DataValidation::default();
            dv.set_type(DataValidationValues::List)
                .set_allow_blank(true)
                .set_show_error_message(true)
                .set_error_message("Pick a value from the list")
                .set_formula1(format!("'{LISTS}'!${list_col}$2:${list_col}${}", count + 1));
            dv.sequence_of_references_mut().set_sqref(format!("{l}2:{l}1000"));
            dvs.add_data_validation_list(dv);
        }
    }
    sheet.set_data_validations(dvs);
}

fn write_lists(book: &mut Workbook, ctx: &Context) {
    let sheet = sheet_mut(book, LISTS);
    clear(sheet);
    let lists: [(&str, Vec<String>); 4] = [
        ("Status", ctx.states.iter().map(|s| s.name.clone()).collect()),
        ("Type", WorkItemType::ALL.iter().map(|k| type_label(*k).to_string()).collect()),
        ("Assignee", ctx.members.iter().map(|m| m.name.clone()).collect()),
        ("Sprint", ctx.sprints.iter().map(|s| s.name.clone()).collect()),
    ];
    for (index, (head, values)) in lists.iter().enumerate() {
        let col = index as u32 + 1;
        text(sheet, col, 1, head);
        for (n, v) in values.iter().enumerate() {
            text(sheet, col, n as u32 + 2, v);
        }
    }
    sheet.set_sheet_state("hidden".into());
}

fn write_meta(book: &mut Workbook, ctx: &Context, owned: &BTreeSet<&str>) {
    let sheet = sheet_mut(book, META);
    clear(sheet);
    let generated = GENERATED.iter().filter(|n| owned.contains(*n)).copied().collect::<Vec<_>>().join(",");
    let rows = [
        ("project_id", ctx.project.id.clone()),
        ("project_key", ctx.project.key.clone()),
        ("schema_version", SCHEMA_VERSION.to_string()),
        ("sheet", ctx.sheet.to_string()),
        ("key_column", "Key".to_string()),
        ("last_sync", now()),
        ("generated", generated),
    ];
    for (n, (k, v)) in rows.iter().enumerate() {
        text(sheet, 1, n as u32 + 1, k);
        text(sheet, 2, n as u32 + 1, v);
    }
    sheet.set_sheet_state("hidden".into());
}

fn write_guide(book: &mut Workbook) {
    let sheet = sheet_mut(book, GUIDE);
    clear(sheet);
    let lines: [(&str, &str, bool); 23] = [
        ("How to use this file", "", true),
        ("ProjectDesk syncs this file both ways. Edit in Excel, save, then click Sync in the app.", "", false),
        ("", "", false),
        ("Header colors", "", true),
        ("Black", "Editable in both the app and Excel. Changes sync.", false),
        ("Gray", "Read-only: Key, Health, Variance, Hours used, Updated. Edits here are overwritten.", false),
        ("Yellow", "Your own column. The app never reads or writes it.", false),
        ("", "", false),
        ("How Health is calculated", "", true),
        ("Overdue", "Today is past Planned end and there is no Actual end.", false),
        ("Late start", "Today is past Planned start and there is no Actual start.", false),
        ("Over estimate", "Actual (h) is greater than Estimate (h) and the task is not done.", false),
        ("Done late", "Actual end is after Planned end.", false),
        ("", "", false),
        ("Adding tasks", "", true),
        ("Add a row at the bottom and leave Key blank. On the next sync the app creates the task and fills in the Key.", "", false),
        ("Deleting rows", "The app asks before deleting the matching task.", false),
        ("", "", false),
        ("Timeline sheet", "", true),
        ("Light bar", "Planned dates (Planned start to Planned end).", false),
        ("Dark bar", "Actual work (Actual start to Actual end, or to today if not done).", false),
        ("Red", "Days past Planned end: overdue, or finished late.", false),
        ("◆", "Milestone on its due date. Yellow column = today.", false),
    ];
    for (n, (a, b, bold)) in lines.iter().enumerate() {
        let row = n as u32 + 1;
        text(sheet, 1, row, a);
        style(sheet, 1, row, TEXT, *bold, None, if *bold { 12.0 } else { 10.0 });
        if !b.is_empty() {
            text(sheet, 2, row, b);
            style(sheet, 2, row, TEXT, false, None, 10.0);
        }
    }
    style(sheet, 1, 5, "FFFFFFFF", true, Some(HEAD_EDIT), 10.0);
    style(sheet, 1, 6, "FF3F3F46", true, Some(HEAD_RO), 10.0);
    style(sheet, 1, 7, "FF3F3F46", true, Some(HEAD_USER), 10.0);
    width(sheet, 1, 16.0);
    width(sheet, 2, 80.0);
}

fn write_summary(book: &mut Workbook, ctx: &Context, columns: &BTreeMap<Field, u32>, others: &HashMap<String, u32>) {
    let w = format!("'{}'", ctx.sheet);
    let col = |f: Field| columns.get(&f).map(|c| letter(*c)).unwrap_or_else(|| "A".into());
    let health = others.get("health").map(|c| letter(*c)).unwrap_or_else(|| "A".into());
    let (assignee, status, est, spent) = (col(Field::Assignee), col(Field::Status), col(Field::EstimateHours), col(Field::SpentHours));
    let range = |l: &str| format!("{w}!${l}$2:${l}$1000");
    let done_state = ctx
        .states
        .iter()
        .find(|s| s.group == crate::domain::StateGroup::Completed)
        .map(|s| s.name.clone())
        .unwrap_or_else(|| "Done".into());

    let sheet = sheet_mut(book, SUMMARY);
    clear(sheet);
    text(sheet, 1, 1, "Progress summary");
    style(sheet, 1, 1, TEXT, true, None, 14.0);
    text(sheet, 1, 2, "Generated by the app with formulas over Work items. Not synced back.");
    style(sheet, 1, 2, MUTED, false, None, 10.0);
    text(sheet, 1, 3, "As of");
    formula(sheet, 2, 3, "TODAY()");
    number_format(sheet, 2, 3, "dd-mmm-yyyy");

    let head = |sheet: &mut Worksheet, row: u32, labels: &[&str]| {
        for (n, l) in labels.iter().enumerate() {
            text(sheet, n as u32 + 1, row, l);
            style(sheet, n as u32 + 1, row, "FFFFFFFF", true, Some(HEAD_EDIT), 10.0);
        }
    };
    head(sheet, 5, &["Health", "Tasks"]);
    let healths = ["Overdue", "Late start", "Over estimate", "On track", "Unscheduled", "Done on time", "Done late"];
    for (n, h) in healths.iter().enumerate() {
        let row = n as u32 + 6;
        text(sheet, 1, row, h);
        formula(sheet, 2, row, &format!("COUNTIF({},A{row})", range(&health)));
    }
    let r0 = 15;
    head(
        sheet,
        r0,
        &[
            "Member", "Tasks", "Late tasks", "Estimate (h)", "Logged (h)", "Done tasks: estimate (h)",
            "Done tasks: actual (h)", "Done tasks: variance (h)", "Done tasks: actual / estimate",
        ],
    );
    for (n, m) in ctx.members.iter().enumerate() {
        let i = r0 + 1 + n as u32;
        text(sheet, 1, i, &m.name);
        formula(sheet, 2, i, &format!("COUNTIF({},A{i})", range(&assignee)));
        formula(sheet, 3, i, &format!(
            "COUNTIFS({a},A{i},{h},\"Overdue\")+COUNTIFS({a},A{i},{h},\"Late start\")",
            a = range(&assignee),
            h = range(&health)
        ));
        formula(sheet, 4, i, &format!("SUMIF({},A{i},{})", range(&assignee), range(&est)));
        formula(sheet, 5, i, &format!("SUMIF({},A{i},{})", range(&assignee), range(&spent)));
        formula(sheet, 6, i, &format!("SUMIFS({},{},A{i},{},\"{done_state}\")", range(&est), range(&assignee), range(&status)));
        formula(sheet, 7, i, &format!("SUMIFS({},{},A{i},{},\"{done_state}\")", range(&spent), range(&assignee), range(&status)));
        formula(sheet, 8, i, &format!("G{i}-F{i}"));
        number_format(sheet, 8, i, "+0;-0;0");
        formula(sheet, 9, i, &format!("IF(F{i}=0,\"\",G{i}/F{i})"));
        number_format(sheet, 9, i, "0%");
    }
    let total = r0 + 1 + ctx.members.len() as u32;
    text(sheet, 1, total, "Project total");
    style(sheet, 1, total, TEXT, true, None, 10.0);
    for c in 2..=8u32 {
        let l = letter(c);
        formula(sheet, c, total, &format!("SUM({l}{}:{l}{})", r0 + 1, total - 1));
    }
    formula(sheet, 9, total, &format!("IF(F{total}=0,\"\",G{total}/F{total})"));
    number_format(sheet, 9, total, "0%");
    text(sheet, 1, total + 1, "Unassigned tasks are excluded. The ratio counts done tasks only, since open tasks have not used all their hours yet.");
    style(sheet, 1, total + 1, MUTED, false, None, 10.0);
    for (c, wd) in [18.0, 12.0, 10.0, 11.0, 11.0, 13.0, 13.0, 13.0, 15.0].iter().enumerate() {
        width(sheet, c as u32 + 1, *wd);
    }
    rule(sheet, &format!("C{}:C{total}", r0 + 1), &format!("C{}>0", r0 + 1), None, Some(("FFB91C1C", true)), 1);
    rule(sheet, &format!("I{}:I{total}", r0 + 1), &format!("AND(I{}<>\"\",I{}>1)", r0 + 1, r0 + 1), None, Some(("FFA16207", true)), 2);
}

fn write_timeline(
    book: &mut Workbook,
    ctx: &Context,
    columns: &BTreeMap<Field, u32>,
    others: &HashMap<String, u32>,
    last_row: u32,
) {
    let w = format!("'{}'", ctx.sheet);
    // From the Monday before the earliest planned date to the project end or the last planned end.
    let dates: Vec<&str> = ctx
        .items
        .iter()
        .flat_map(|i| [i.planned_start.as_deref(), i.planned_end.as_deref()])
        .flatten()
        .collect();
    let first = dates.iter().min().copied().or(ctx.project.start_date.as_deref()).map(String::from);
    let last = dates.iter().max().copied().map(String::from).max(ctx.project.end_date.clone());
    let sheet = sheet_mut(book, TIMELINE);
    clear(sheet);
    text(sheet, 1, 1, "Timeline");
    style(sheet, 1, 1, TEXT, true, None, 14.0);
    text(sheet, 1, 2, "Generated by the app from Work items. Read-only, not synced back.");
    style(sheet, 1, 2, MUTED, false, None, 10.0);
    let (Some(first), Some(last)) = (first, last) else { return };
    let monday = {
        let d = crate::store::parse_date(&first).expect("valid date");
        let back = chrono::Datelike::weekday(&d).num_days_from_monday() as i64;
        add_days(&first, -back).expect("valid date")
    };
    let days = (days_between(&monday, &last).unwrap_or(0) + 1).clamp(7, 366) as u32;
    let first_col = 10u32;

    for (n, (label, fill, color)) in
        [("Planned", "FFC7C6F7", TEXT), ("Actual", "FF4F46E5", "FFFFFFFF"), ("Late vs plan", "FFFCA5A5", TEXT)].iter().enumerate()
    {
        let col = n as u32 + 3;
        text(sheet, col, 3, label);
        style(sheet, col, 3, color, true, Some(fill), 9.0);
    }
    text(sheet, 6, 3, "◆ Milestone");
    text(sheet, 9, 3, "Today");
    style(sheet, 9, 3, TEXT, true, Some("FFFFF4D6"), 9.0);

    for j in 0..days {
        let col = first_col + j;
        let l = letter(col);
        if j == 0 {
            sheet.cell_mut((col, 5)).set_value_number(date_to_serial(&monday).unwrap_or(0.0));
        } else {
            formula(sheet, col, 5, &format!("{}5+1", letter(col - 1)));
        }
        number_format(sheet, col, 5, "d");
        formula(sheet, col, 6, &format!("LEFT(TEXT({l}5,\"ddd\"),1)"));
        style(sheet, col, 5, MUTED, false, Some(GRAY), 9.0);
        style(sheet, col, 6, "FFFFFFFF", false, Some(HEAD_EDIT), 9.0);
        width(sheet, col, 3.2);
        if j % 7 == 0 {
            formula(sheet, col, 4, &format!("{l}5"));
            number_format(sheet, col, 4, "\"Week of\" dd-mmm");
            style(sheet, col, 4, "FF3F3F46", true, None, 9.0);
            if j + 6 < days {
                sheet.add_merge_cells(format!("{l}4:{}4", letter(col + 6)));
            }
        }
    }

    let sources: [(&str, Option<u32>); 9] = [
        ("Key", columns.get(&Field::Key).copied()),
        ("Type", columns.get(&Field::Type).copied()),
        ("Title", columns.get(&Field::Title).copied()),
        ("Assignee", columns.get(&Field::Assignee).copied()),
        ("Planned start", columns.get(&Field::PlannedStart).copied()),
        ("Planned end", columns.get(&Field::PlannedEnd).copied()),
        ("Actual start", columns.get(&Field::ActualStart).copied()),
        ("Actual end", columns.get(&Field::ActualEnd).copied()),
        ("Health", others.get("health").copied()),
    ];
    for (n, (head, _)) in sources.iter().enumerate() {
        text(sheet, n as u32 + 1, 6, head);
        style(sheet, n as u32 + 1, 6, "FFFFFFFF", true, Some(HEAD_EDIT), 10.0);
    }
    let rows = last_row.saturating_sub(1);
    for i in 0..rows {
        let r = 7 + i;
        let wr = 2 + i;
        for (n, (_, src)) in sources.iter().enumerate() {
            let col = n as u32 + 1;
            if let Some(src) = src {
                let s = letter(*src);
                formula(sheet, col, r, &format!("IF({w}!{s}{wr}=\"\",\"\",{w}!{s}{wr})"));
            }
            if (5..=8).contains(&col) {
                number_format(sheet, col, r, "dd-mmm");
            }
            style(sheet, col, r, if col <= 2 { MUTED } else { TEXT }, false, None, if col == 2 { 9.0 } else { 10.0 });
        }
        for j in 0..days {
            let col = first_col + j;
            let l = letter(col);
            formula(sheet, col, r, &format!("IF(AND($B{r}=\"Milestone\",{l}$5=$F{r}),\"◆\",\"\")"));
        }
    }
    let last_tl = 6 + rows.max(1);
    let j = letter(first_col);
    let end = letter(first_col + days - 1);
    let range = format!("{j}7:{end}{last_tl}");
    let rules: [(String, Option<&str>); 6] = [
        (format!("AND($B7=\"Milestone\",{j}$5=$F7)"), None),
        (format!("AND($F7<>\"\",$B7<>\"Milestone\",{j}$5>$F7,{j}$5<=IF($H7<>\"\",$H7,TODAY()))"), Some("FFFCA5A5")),
        (format!("AND($G7<>\"\",{j}$5>=$G7,{j}$5<=IF($H7<>\"\",$H7,TODAY()))"), Some("FF4F46E5")),
        (format!("AND($E7<>\"\",{j}$5>=$E7,{j}$5<=$F7)"), Some("FFC7C6F7")),
        (format!("{j}$5=TODAY()"), Some("FFFFF4D6")),
        (format!("WEEKDAY({j}$5,2)>5"), Some(GRAY)),
    ];
    for (n, (expr, fill)) in rules.iter().enumerate() {
        let font = if fill.is_none() { Some((TEXT, true)) } else { None };
        rule(sheet, &range, expr, *fill, font, n as i32 + 1);
    }
    rule(sheet, &format!("{j}5:{end}5"), &format!("{j}$5=TODAY()"), Some("FFFFF4D6"), Some(("FF4F46E5", true)), 7);
    for (n, (label, bg, fg)) in
        [("Overdue", "FFFDE2E2", "FFB91C1C"), ("Late start", "FFFFEDD5", "FFC2410C"), ("Over estimate", "FFFEF3C7", "FFA16207")]
            .iter()
            .enumerate()
    {
        rule(sheet, &format!("I7:I{last_tl}"), &format!("$I7=\"{label}\""), Some(bg), Some((fg, true)), 8 + n as i32);
    }
    for (n, wd) in [8.0, 14.0, 34.0, 12.0, 13.0, 13.0, 10.0, 10.0, 13.0].iter().enumerate() {
        width(sheet, n as u32 + 1, *wd);
    }
    sheet.column_dimension_by_number_mut(7).set_hidden(true);
    sheet.column_dimension_by_number_mut(8).set_hidden(true);
}

/// The report's extra sheets: Milestones, Members with this week's load, and Sprints.
pub(crate) fn report_sheets(
    book: &mut Workbook,
    items: &[WorkItem],
    members: &[Member],
    loads: &[crate::domain::MemberLoad],
    sprints: &[crate::domain::SprintSummary],
) {
    let head = |sheet: &mut Worksheet, labels: &[&str]| {
        for (n, l) in labels.iter().enumerate() {
            text(sheet, n as u32 + 1, 1, l);
            style(sheet, n as u32 + 1, 1, "FFFFFFFF", true, Some(HEAD_EDIT), 10.0);
            width(sheet, n as u32 + 1, if n == 1 { 36.0 } else { 14.0 });
        }
    };
    let sheet = sheet_mut(book, "Milestones");
    head(sheet, &["Key", "Title", "Due", "Status", "Health"]);
    for (n, m) in items.iter().filter(|i| i.kind == WorkItemType::Milestone).enumerate() {
        let r = n as u32 + 2;
        text(sheet, 1, r, &m.key);
        text(sheet, 2, r, &m.title);
        write_value(sheet, 3, r, Field::PlannedEnd, m.planned_end.as_ref());
        text(sheet, 4, r, &m.state);
        text(sheet, 5, r, super::sync::health_label(m.health));
    }
    let sheet = sheet_mut(book, "Members");
    head(sheet, &["Member", "Role", "Capacity (h/week)", "Load this week (h)", "Load this week"]);
    for (n, m) in members.iter().enumerate() {
        let r = n as u32 + 2;
        text(sheet, 1, r, &m.name);
        text(sheet, 2, r, m.role.as_deref().unwrap_or(""));
        sheet.cell_mut((3, r)).set_value_number(m.capacity_hours_per_week);
        if let Some(load) = loads.iter().find(|l| l.member_id == m.id) {
            sheet.cell_mut((4, r)).set_value_number(load.hours);
            sheet.cell_mut((5, r)).set_value_number(load.percent as f64 / 100.0);
            number_format(sheet, 5, r, "0%");
        }
    }
    let sheet = sheet_mut(book, "Sprints");
    head(sheet, &["Sprint", "Goal", "Start", "End", "Status", "Points", "Points done", "Tasks", "Tasks done"]);
    for (n, s) in sprints.iter().enumerate() {
        let r = n as u32 + 2;
        text(sheet, 1, r, &s.sprint.name);
        text(sheet, 2, r, s.sprint.goal.as_deref().unwrap_or(""));
        write_value(sheet, 3, r, Field::PlannedStart, Some(&s.sprint.start_date));
        write_value(sheet, 4, r, Field::PlannedEnd, Some(&s.sprint.end_date));
        text(sheet, 5, r, s.sprint.status.as_str());
        sheet.cell_mut((6, r)).set_value_number(s.total_points);
        sheet.cell_mut((7, r)).set_value_number(s.done_points);
        sheet.cell_mut((8, r)).set_value_number(s.total_items as f64);
        sheet.cell_mut((9, r)).set_value_number(s.done_items as f64);
    }
}
