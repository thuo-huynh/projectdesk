//! The Work items sheet's columns (SPEC 6.1) and how headers map to fields.

use serde::{Deserialize, Serialize};

/// A synced field of a work item, as one Excel column carries it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Field {
    Key,
    Type,
    Title,
    Status,
    Assignee,
    PlannedStart,
    PlannedEnd,
    ActualStart,
    ActualEnd,
    EstimateHours,
    SpentHours,
    Points,
    Progress,
    DependsOn,
    Sprint,
}

impl Field {
    /// Every field the sync compares, in sheet order. Key is the match column, not compared.
    pub const SYNCED: [Field; 14] = [
        Field::Type,
        Field::Title,
        Field::Status,
        Field::Assignee,
        Field::PlannedStart,
        Field::PlannedEnd,
        Field::ActualStart,
        Field::ActualEnd,
        Field::EstimateHours,
        Field::SpentHours,
        Field::Points,
        Field::Progress,
        Field::DependsOn,
        Field::Sprint,
    ];

    pub fn header(self) -> &'static str {
        match self {
            Field::Key => "Key",
            Field::Type => "Type",
            Field::Title => "Title",
            Field::Status => "Status",
            Field::Assignee => "Assignee",
            Field::PlannedStart => "Planned start",
            Field::PlannedEnd => "Planned end",
            Field::ActualStart => "Actual start",
            Field::ActualEnd => "Actual end",
            Field::EstimateHours => "Estimate (h)",
            Field::SpentHours => "Actual (h)",
            Field::Points => "Points",
            Field::Progress => "Progress",
            Field::DependsOn => "Depends on",
            Field::Sprint => "Sprint",
        }
    }

    pub fn is_date(self) -> bool {
        matches!(self, Field::PlannedStart | Field::PlannedEnd | Field::ActualStart | Field::ActualEnd)
    }

    pub fn is_number(self) -> bool {
        matches!(self, Field::EstimateHours | Field::SpentHours | Field::Points)
    }

    /// Header names the import wizard recognises, English and Vietnamese, lower case without accents
    /// stripped (compared after `normalise_header`).
    fn aliases(self) -> &'static [&'static str] {
        match self {
            Field::Key => &["key", "id", "ma", "mã", "mã task", "task id"],
            Field::Type => &["type", "loại", "loai", "kind"],
            Field::Title => &["title", "task", "name", "tên", "tên task", "công việc", "cong viec", "tiêu đề", "summary", "subject"],
            Field::Status => &["status", "state", "trạng thái", "trang thai", "tình trạng"],
            Field::Assignee => &["assignee", "owner", "người phụ trách", "nguoi phu trach", "phụ trách", "người làm", "assigned to"],
            Field::PlannedStart => &["planned start", "start", "start date", "bắt đầu", "ngày bắt đầu", "bat dau"],
            Field::PlannedEnd => &["planned end", "due", "due date", "end", "end date", "deadline", "hạn", "han", "ngày kết thúc", "kết thúc"],
            Field::ActualStart => &["actual start", "bắt đầu thực tế"],
            Field::ActualEnd => &["actual end", "finished", "completed", "kết thúc thực tế", "hoàn thành"],
            Field::EstimateHours => &["estimate (h)", "estimate", "estimated hours", "ước lượng", "ước lượng (h)", "dự kiến (h)"],
            Field::SpentHours => &["actual (h)", "spent", "spent hours", "logged", "thực tế (h)", "giờ thực tế"],
            Field::Points => &["points", "story points", "sp", "điểm"],
            Field::Progress => &["progress", "% complete", "tiến độ", "tien do", "%"],
            Field::DependsOn => &["depends on", "dependencies", "predecessors", "phụ thuộc", "phu thuoc"],
            Field::Sprint => &["sprint", "cycle", "iteration"],
        }
    }

    /// Guesses the field for an Excel header, or None for a column the app should leave alone.
    pub fn guess(header: &str) -> Option<Field> {
        let h = normalise_header(header);
        if h.is_empty() {
            return None;
        }
        let all = [Field::Key].into_iter().chain(Field::SYNCED);
        all.into_iter().find(|f| f.aliases().iter().any(|a| *a == h))
    }
}

pub(crate) fn normalise_header(header: &str) -> String {
    header.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// The computed, read-only columns the app writes after the synced ones.
pub(crate) const COMPUTED: [&str; 4] = ["Health", "Variance (days)", "Hours used / estimate", "Updated"];

/// The user's own column added to new files.
pub(crate) const USER_COLUMN: &str = "Client notes";
