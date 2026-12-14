//! Candidate opaque-session quality read request contract.
use crate::quality::{valid_cursor, valid_scope};
use serde::Deserialize;

pub(crate) const PATH: &str = "/api/v1/quality/read-bundle";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Input {
    pub(crate) room_id: i64,
    pub(crate) year: i32,
    pub(crate) limit: u16,
    pub(crate) after: Option<String>,
}

impl Input {
    pub(crate) fn valid(&self) -> bool {
        valid_scope(self.room_id, self.year)
            && (1..=100).contains(&self.limit)
            && self.after.as_deref().is_none_or(valid_cursor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_path_and_valid_scope() {
        assert_eq!(PATH, "/api/v1/quality/read-bundle");
        let input = serde_json::from_str::<Input>(
            r#"{"room_id":30,"year":2027,"limit":20,"after":null}"#,
        )
        .unwrap();
        assert!(input.valid());
    }

    #[test]
    fn rejects_out_of_range_and_invalid_cursor() {
        for raw in [
            r#"{"room_id":0,"year":2027,"limit":20}"#,
            r#"{"room_id":30,"year":2101,"limit":20}"#,
            r#"{"room_id":30,"year":2027,"limit":101}"#,
            r#"{"room_id":30,"year":2027,"limit":0}"#,
            r#"{"room_id":30,"year":2027,"limit":20,"after":"bad"}"#,
        ] {
            assert!(!serde_json::from_str::<Input>(raw).unwrap().valid());
        }
    }

    #[test]
    fn rejects_client_supplied_identity_and_missing_scope() {
        for raw in [
            r#"{"room_id":30,"year":2027,"limit":20,"role":"ADMIN"}"#,
            r#"{"year":2027,"limit":20}"#,
            r#"{"room_id":30,"year":2027,"limit":20,"room_id":31}"#,
        ] {
            assert!(serde_json::from_str::<Input>(raw).is_err());
        }
    }
}
