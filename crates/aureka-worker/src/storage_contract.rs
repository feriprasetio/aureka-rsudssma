//! Candidate R2 input contract, derived from the legacy private bucket settings.
//! This validates namespace, size and declared media type ONLY.
//! It does not authorize users or attest to content safety. Never expose an
//! R2 operation without a server-resolved session, object metadata and policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StorageArea {
    Documents,
    Exports,
    QualityWorkbooks,
    NaraUploads,
}

impl StorageArea {
    pub(crate) fn from_bucket(bucket: &str) -> Option<Self> {
        match bucket {
            "aureka-documents" => Some(Self::Documents),
            "aureka-exports" => Some(Self::Exports),
            "aureka-quality-source-workbooks" => Some(Self::QualityWorkbooks),
            "nara-uploads" => Some(Self::NaraUploads),
            _ => None,
        }
    }

    pub(crate) fn namespace(self) -> &'static str {
        match self {
            Self::Documents => "aureka-documents",
            Self::Exports => "aureka-exports",
            Self::QualityWorkbooks => "aureka-quality-source-workbooks",
            Self::NaraUploads => "nara-uploads",
        }
    }

    pub(crate) fn max_bytes(self) -> u64 {
        match self {
            Self::Documents => 25 * 1024 * 1024,
            Self::Exports => 50 * 1024 * 1024,
            Self::QualityWorkbooks => 15 * 1024 * 1024,
            Self::NaraUploads => 5 * 1024 * 1024,
        }
    }

    pub(crate) fn accepts_upload(self, size: u64, mime: &str) -> bool {
        if size == 0 || size > self.max_bytes() {
            return false;
        }
        const XLSX: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
        const XLS: &str = "application/vnd.ms-excel";
        const DOCX: &str =
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
        const PDF: &str = "application/pdf";
        const CSV: &str = "text/csv";
        match self {
            Self::Documents => matches!(
                mime,
                PDF | DOCX | XLSX | XLS | "image/png" | "image/jpeg" | CSV
            ),
            Self::Exports => matches!(mime, XLSX | XLS | CSV | PDF),
            Self::QualityWorkbooks => mime == XLSX,
            Self::NaraUploads => matches!(
                mime,
                CSV | "text/tab-separated-values" | "text/plain" | "application/json" | XLSX | PDF
            ),
        }
    }

    // The caller supplies a newly minted immutable opaque UUID after
    // authorizing the operation. Never use filenames, room ids, clinical ids,
    // or an untrusted client-supplied R2 path as the physical object key.
    pub(crate) fn object_key(self, id: &str) -> Option<String> {
        if !valid_uuid(id) {
            return None;
        }
        Some(format!("{}/{}", self.namespace(), id))
    }
}

fn valid_uuid(id: &str) -> bool {
    let b = id.as_bytes();
    b.len() == 36
        && b.iter().enumerate().all(|(i, c)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                *c == b'-'
            } else {
                c.is_ascii_digit() || matches!(*c, b'a'..=b'f')
            }
        })
        && matches!(b[14], b'1'..=b'8')
        && matches!(b[19], b'8' | b'9' | b'a' | b'b')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn namespace_allowlist_and_opaque_keys() {
        let id = "12345678-1234-4234-8234-123456789abc";
        for area in [
            StorageArea::Documents,
            StorageArea::Exports,
            StorageArea::QualityWorkbooks,
            StorageArea::NaraUploads,
        ] {
            assert_eq!(StorageArea::from_bucket(area.namespace()), Some(area));
            assert_eq!(
                area.object_key(id),
                Some(format!("{}/{id}", area.namespace()))
            );
        }
        for bad in [
            "",
            "../secret",
            "global",
            "_aureka_synthetic_probe",
            "%2f",
            "unknown",
        ] {
            assert!(StorageArea::from_bucket(bad).is_none());
            assert!(StorageArea::Documents.object_key(bad).is_none());
        }
        for bad in [
            "12345678-1234-0234-8234-123456789abc",
            "12345678-1234-4234-7234-123456789abc",
            "12345678-1234-4234-8234-123456789abC",
            "12345678-1234-4234-8234-123456789abc/",
        ] {
            assert!(StorageArea::Documents.object_key(bad).is_none());
        }
    }

    #[test]
    fn exact_legacy_limits_and_mime_allowlists() {
        let cases = [
            (StorageArea::Documents, 25, "application/pdf"),
            (StorageArea::Exports, 50, "text/csv"),
            (
                StorageArea::QualityWorkbooks,
                15,
                "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            ),
            (StorageArea::NaraUploads, 5, "application/json"),
        ];
        for (area, mib, mime) in cases {
            assert_eq!(area.max_bytes(), mib * 1024 * 1024);
            assert!(area.accepts_upload(area.max_bytes(), mime));
            assert!(!area.accepts_upload(0, mime));
            assert!(!area.accepts_upload(area.max_bytes() + 1, mime));
            assert!(!area.accepts_upload(u64::MAX, mime));
            assert!(!area.accepts_upload(1, "text/html"));
            assert!(!area.accepts_upload(1, "application/octet-stream"));
        }
        assert!(!StorageArea::QualityWorkbooks.accepts_upload(1, "application/pdf"));
        assert!(!StorageArea::Exports.accepts_upload(1, "image/png"));
        assert!(!StorageArea::Documents.accepts_upload(1, "application/json"));
        assert!(!StorageArea::NaraUploads.accepts_upload(1, "image/jpeg"));
    }
}
