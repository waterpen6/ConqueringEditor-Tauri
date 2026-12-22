use std::path::Path;

use domain::{ProjectSummary, ValidationIssue};

mod scenario_events;

pub use scenario_events::{
    has_scenario_event_errors, validate_event_popup_asset_references,
    validate_event_popup_style_references, validate_scenario_event_asset_references,
    validate_scenario_events,
};

pub fn validate_remake_root(root: &Path) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    for required in ["gradlew.bat", "settings.gradle", "app/build.gradle"] {
        if !root.join(required).is_file() {
            issues.push(
                ValidationIssue::error(
                    "MISSING_REMAKE_FILE",
                    format!("WC2 工程缺少 {required}"),
                )
                .localized("validation.issue.missing-remake-file")
                .message_param("file", required),
            );
        }
    }
    if !root.join("app/src/main/assets").is_dir() {
        issues.push(
            ValidationIssue::error(
                "MISSING_ASSETS_DIRECTORY",
                "WC2 工程缺少 app/src/main/assets",
            )
            .localized("validation.issue.missing-assets-directory"),
        );
    }
    issues
}

pub fn validate_summary(summary: &ProjectSummary) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    if summary.map_count == 0 {
        issues.push(
            ValidationIssue::error("NO_MAPS", "工程未发现 area{id}.bin 地图资源")
                .localized("validation.issue.no-maps"),
        );
    }
    if summary.area_count == 0 {
        issues.push(
            ValidationIssue::warning("EMPTY_MAP", "当前地图未读取到地块数量")
                .localized("validation.issue.empty-map"),
        );
    }
    issues
}
