// SPDX-FileCopyrightText: Copyright Logically Magic Inc. <hello@logicallymagic.com>
// SPDX-FileCopyrightText: Copyright Hamid Jahanzad <Hamid@Jahanzad.com>
// SPDX-FileCopyrightText: Copyright Contributors to the Real8:MLS
// SPDX-License-Identifier: Apache-2.0

//! Deployment board profile (`DESIGN.md` §3 - configuration).
//!
//! A board is a registry row: code, feed kind, feed URL, credential reference
//! and its metadata tree. A deployment loads its profile through the operator
//! surface; a second board is another profile row, never a release. The seed
//! file is data: [`SEED_PROFILE`] is compiled in so an operator can apply it
//! from a fresh environment, and the apply is idempotent so a later operator
//! edit survives a re-seed.

use serde::{Deserialize, Serialize};

/// The embedded deployment board profile.
pub const SEED_PROFILE: &str = include_str!("../seed/profile.json");

/// One field in the deployment profile.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct SeedField {
    /// Field system name as the board names it.
    pub system_name: String,
    /// Field standard name.
    #[serde(default)]
    pub standard_name: String,
    /// Visible label.
    #[serde(default)]
    pub visible_name: String,
    /// Storage type the board reports.
    #[serde(default)]
    pub field_type: String,
    /// Whether the field repeats.
    #[serde(default)]
    pub repeating: bool,
}

/// One class in the deployment profile.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct SeedClass {
    /// Class code as the board names it.
    pub code: String,
    /// Fields captured for the class.
    #[serde(default)]
    pub fields: Vec<SeedField>,
}

/// One resource in the deployment profile.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct SeedResource {
    /// Resource code as the board names it.
    pub code: String,
    /// Classes declared by the resource.
    #[serde(default)]
    pub classes: Vec<SeedClass>,
}

/// One board in the deployment profile.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct SeedBoard {
    /// Board code.
    pub code: String,
    /// Board name.
    pub name: String,
    /// Feed kind (`rets` or `ddf`).
    pub feed_kind: String,
    /// Feed endpoint URL.
    #[serde(default)]
    pub feed_url: String,
    /// Secret reference for the feed credential.
    #[serde(default)]
    pub credential_ref: String,
    /// Whether the board is active.
    #[serde(default)]
    pub active: bool,
    /// Resources declared by the board.
    #[serde(default)]
    pub resources: Vec<SeedResource>,
}

/// The deployment board profile.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SeedProfile {
    /// Board rows.
    pub boards: Vec<SeedBoard>,
}

/// Parse one profile document.
///
/// # Errors
/// Returns a message when the document does not decode, a board code repeats,
/// a feed kind is unknown, or a resource or class repeats within its parent.
pub fn parse(json: &str) -> Result<SeedProfile, String> {
    let profile: SeedProfile =
        serde_json::from_str(json).map_err(|error| format!("invalid board profile: {error}"))?;
    if profile.boards.is_empty() {
        return Err("board profile: no boards".into());
    }
    let mut board_codes = std::collections::BTreeSet::new();
    for board in &profile.boards {
        if board.code.trim().is_empty() || board.name.trim().is_empty() {
            return Err("board profile: every board needs a code and a name".into());
        }
        if !matches!(board.feed_kind.as_str(), "rets" | "ddf") {
            return Err(format!(
                "board profile: board '{}' feed kind must be 'rets' or 'ddf'",
                board.code
            ));
        }
        if !board_codes.insert(board.code.clone()) {
            return Err(format!("board profile: board '{}' repeats", board.code));
        }
        let mut resource_codes = std::collections::BTreeSet::new();
        for resource in &board.resources {
            if resource.code.trim().is_empty() {
                return Err(format!(
                    "board profile: board '{}' has a resource without a code",
                    board.code
                ));
            }
            if !resource_codes.insert(resource.code.clone()) {
                return Err(format!(
                    "board profile: board '{}' repeats resource '{}'",
                    board.code, resource.code
                ));
            }
            let mut class_codes = std::collections::BTreeSet::new();
            for class in &resource.classes {
                if class.code.trim().is_empty() {
                    return Err(format!(
                        "board profile: board '{}' has a class without a code",
                        board.code
                    ));
                }
                if !class_codes.insert(class.code.clone()) {
                    return Err(format!(
                        "board profile: board '{}' resource '{}' repeats class '{}'",
                        board.code, resource.code, class.code
                    ));
                }
                for field in &class.fields {
                    if field.system_name.trim().is_empty() {
                        return Err(format!(
                            "board profile: board '{}' class '{}' has a field without a system name",
                            board.code, class.code
                        ));
                    }
                }
            }
        }
    }
    Ok(profile)
}

/// Parse the embedded deployment profile.
///
/// # Errors
/// Returns a message when the embedded profile is not valid.
pub fn profile() -> Result<SeedProfile, String> {
    parse(SEED_PROFILE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_embedded_profile_parses() {
        let profile = profile().expect("embedded profile is valid");
        assert!(!profile.boards.is_empty());
        assert!(profile.boards.iter().all(|b| !b.resources.is_empty()));
    }

    #[test]
    fn a_repeated_board_code_is_refused() {
        let json = r#"{"boards":[
            {"code":"T","name":"Toronto","feed_kind":"rets"},
            {"code":"T","name":"Toronto Again","feed_kind":"rets"}
        ]}"#;
        assert!(parse(json).is_err());
    }

    #[test]
    fn an_unknown_feed_kind_is_refused() {
        let json = r#"{"boards":[{"code":"T","name":"Toronto","feed_kind":"soap"}]}"#;
        assert!(parse(json).is_err());
    }

    #[test]
    fn a_repeated_resource_is_refused() {
        let json = r#"{"boards":[{"code":"T","name":"Toronto","feed_kind":"rets","resources":[
            {"code":"Property","classes":[]},
            {"code":"Property","classes":[]}
        ]}]}"#;
        assert!(parse(json).is_err());
    }
}
