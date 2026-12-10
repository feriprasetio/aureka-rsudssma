//! Bounded source-page consistency guard for the pinned public INM RPC contract.
//! This validates metadata and page identity only; no database access or data storage.
use std::collections::BTreeSet;

use serde_json::Value;

pub const PAGE_LIMIT: usize = 400;
pub const MAX_RECORDS: usize = 100_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SnapshotError {
    InvalidScope,
    InvalidPage,
    Duplicate,
    Incomplete,
    Changed,
}

pub struct Snapshot {
    fingerprint: String,
    total: usize,
    seen: BTreeSet<String>,
}

impl Snapshot {
    pub fn begin(scope: &Value) -> Result<Self, SnapshotError> {
        let fingerprint = scope["fingerprint"]
            .as_str()
            .filter(|s| !s.is_empty() && s.len() <= 256)
            .ok_or(SnapshotError::InvalidScope)?;
        let total = scope["records"]
            .as_u64()
            .filter(|n| *n <= MAX_RECORDS as u64)
            .ok_or(SnapshotError::InvalidScope)? as usize;
        if scope["profiles"].as_u64() != Some(13)
            || scope["profile_rows"]
                .as_array()
                .is_none_or(|a| a.len() != 13)
        {
            return Err(SnapshotError::InvalidScope);
        }
        Ok(Self {
            fingerprint: fingerprint.to_owned(),
            total,
            seen: BTreeSet::new(),
        })
    }

    /// Request only the next bounded page, never the full source dataset.
    pub fn next_page(&self) -> Option<(usize, usize)> {
        let offset = self.seen.len();
        (offset < self.total).then(|| (offset, PAGE_LIMIT.min(self.total - offset)))
    }

    /// A rejected page never mutates snapshot state. No row content retained.
    pub fn accept_page(&mut self, offset: usize, rows: &Value) -> Result<(), SnapshotError> {
        let (expected_offset, limit) = self.next_page().ok_or(SnapshotError::InvalidPage)?;
        let rows = rows
            .as_array()
            .filter(|a| a.len() == limit)
            .ok_or(SnapshotError::InvalidPage)?;
        if offset != expected_offset {
            return Err(SnapshotError::InvalidPage);
        }
        let mut ids = BTreeSet::new();
        for row in rows {
            let id = row["id"]
                .as_str()
                .filter(|s| !s.is_empty() && s.len() <= 128)
                .ok_or(SnapshotError::InvalidPage)?;
            if row["status"] != "validated" || !row["review_rows"].is_array() {
                return Err(SnapshotError::InvalidPage);
            }
            if self.seen.contains(id) || !ids.insert(id.to_owned()) {
                return Err(SnapshotError::Duplicate);
            }
        }
        self.seen.extend(ids);
        Ok(())
    }

    /// A changed fingerprint invalidates the whole read, even with all pages present.
    pub fn finish(self, after: &Value) -> Result<(), SnapshotError> {
        if self.seen.len() != self.total {
            return Err(SnapshotError::Incomplete);
        }
        let after = Self::begin(after)?;
        if self.fingerprint != after.fingerprint || self.total != after.total {
            return Err(SnapshotError::Changed);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn scope(n: usize, fingerprint: &str) -> Value {
        json!({"fingerprint":fingerprint,"records":n,"profiles":13,"profile_rows":vec![json!({});13]})
    }

    fn page(start: usize, n: usize) -> Value {
        json!(
            (start..start + n)
                .map(
                    |i| json!({"id":format!("synthetic-{i}"),"status":"validated","review_rows":[]})
                )
                .collect::<Vec<_>>()
        )
    }

    #[test]
    fn exact_pagination_and_snapshot_consistency() {
        let mut read = Snapshot::begin(&scope(401, "a")).unwrap();
        assert_eq!(read.next_page(), Some((0, 400)));
        assert_eq!(
            read.accept_page(0, &page(0, 399)),
            Err(SnapshotError::InvalidPage)
        );
        read.accept_page(0, &page(0, 400)).unwrap();
        assert_eq!(read.next_page(), Some((400, 1)));
        assert_eq!(
            read.accept_page(400, &page(399, 1)),
            Err(SnapshotError::Duplicate)
        );
        read.accept_page(400, &page(400, 1)).unwrap();
        assert_eq!(read.next_page(), None);
        assert_eq!(read.finish(&scope(401, "b")), Err(SnapshotError::Changed));
    }

    #[test]
    fn rejects_unvalidated_and_incomplete_sources() {
        let mut read = Snapshot::begin(&scope(1, "a")).unwrap();
        assert_eq!(
            read.accept_page(
                0,
                &json!([{"id":"test","status":"ready","review_rows":[]} ])
            ),
            Err(SnapshotError::InvalidPage)
        );
        assert_eq!(read.finish(&scope(1, "a")), Err(SnapshotError::Incomplete));
        assert!(Snapshot::begin(&scope(MAX_RECORDS + 1, "a")).is_err());
        assert_eq!(
            Snapshot::begin(&scope(0, "a"))
                .unwrap()
                .finish(&scope(0, "a")),
            Ok(())
        );
    }
}
