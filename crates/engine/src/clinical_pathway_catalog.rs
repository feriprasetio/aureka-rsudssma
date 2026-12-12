//! Contract candidate for the legacy Clinical Pathway library list only.
//! The caller must authenticate and enforce database row policies independently.
//! Rows must already be ordered using verified legacy Indonesian collation.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CatalogStatus {
    Draft,
    Published,
    Retired,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CatalogAudience {
    Unauthenticated,
    Staff,
    Superadmin,
}

/// The five catalog columns, without template JSON, source files or audit data.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CatalogRow<'a> {
    pub code: &'a str,
    pub name: &'a str,
    pub icd10: Option<&'a str>,
    pub status: CatalogStatus,
    pub version: i32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CatalogEntry<'a> {
    pub code: &'a str,
    pub name: &'a str,
    pub icd10: &'a str,
    pub status: CatalogStatus,
    pub version: i32,
}

pub fn visible_catalog<'a>(
    rows: &[CatalogRow<'a>],
    audience: CatalogAudience,
    status_filter: Option<CatalogStatus>,
    search: &str,
) -> Vec<CatalogEntry<'a>> {
    let needle = search.to_lowercase();
    let needle = needle.trim();
    rows.iter()
        .filter(|row| match audience {
            CatalogAudience::Unauthenticated => false,
            CatalogAudience::Staff => row.status == CatalogStatus::Published,
            CatalogAudience::Superadmin => true,
        })
        .filter(|row| status_filter.is_none_or(|status| status == row.status))
        .filter_map(|row| {
            let icd10 = row.icd10.unwrap_or_default();
            let entry = CatalogEntry {
                code: row.code,
                name: row.name,
                icd10,
                status: row.status,
                version: row.version,
            };
            (needle.is_empty()
                || format!("{} {} {}", row.name, icd10, row.code)
                    .to_lowercase()
                    .contains(needle))
            .then_some(entry)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use CatalogAudience::{Staff, Superadmin, Unauthenticated};
    use CatalogStatus::{Draft, Published, Retired};

    const ROWS: [CatalogRow<'static>; 3] = [
        CatalogRow {
            code: "SYN-02",
            name: "Évaluasi contoh",
            icd10: Some("I63"),
            status: Published,
            version: 2,
        },
        CatalogRow {
            code: "SYN-01",
            name: "Mastektomi contoh",
            icd10: None,
            status: Draft,
            version: 1,
        },
        CatalogRow {
            code: "SYN-03",
            name: "Z contoh",
            icd10: Some("J18"),
            status: Retired,
            version: 3,
        },
    ];

    #[test]
    fn staff_only_sees_published_and_admin_can_filter_retired_or_draft() {
        assert!(visible_catalog(&ROWS, Unauthenticated, None, "").is_empty());
        assert_eq!(visible_catalog(&ROWS, Staff, None, "").len(), 1);
        assert!(visible_catalog(&ROWS, Staff, Some(Draft), "mastektomi").is_empty());
        assert_eq!(visible_catalog(&ROWS, Superadmin, None, "").len(), 3);
        assert_eq!(
            visible_catalog(&ROWS, Superadmin, Some(Retired), "")[0].code,
            "SYN-03"
        );
        assert_eq!(
            visible_catalog(&ROWS, Superadmin, Some(Draft), "")[0].icd10,
            ""
        );
    }

    #[test]
    fn search_matches_legacy_trimmed_case_insensitive_cross_column_substring() {
        for query in ["  ÉVALUASI ", "I63", "syn-02", "contoh i63 syn"] {
            let matches = visible_catalog(&ROWS, Staff, None, query);
            assert_eq!(matches.len(), 1);
            assert_eq!(matches[0].code, "SYN-02");
            assert_eq!(matches[0].version, 2);
        }
        assert!(visible_catalog(&ROWS, Staff, None, "evaluasi").is_empty());
        assert!(visible_catalog(&ROWS, Superadmin, None, "syn-02 contoh").is_empty());
    }

    #[test]
    fn never_seeds_missing_catalog_and_keeps_upstream_order() {
        assert!(visible_catalog(&[], Superadmin, None, "").is_empty());
        let codes: Vec<_> = visible_catalog(&ROWS, Superadmin, None, "")
            .into_iter()
            .map(|row| row.code)
            .collect();
        assert_eq!(codes, ["SYN-02", "SYN-01", "SYN-03"]);
    }
}
