//! Bounded, local-only CSV structure inspection. No record values in receipts.
use crate::MAX_FILE;
use aureka_engine::tabular::exact_header;
use serde::Serialize;
use std::collections::BTreeSet;

const MAX_ROWS: usize = 100_000;
const MAX_COLUMNS: usize = 256;
const MAX_FIELD_BYTES: usize = 16_384;
const MAX_ERRORS: usize = 20;

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Receipt {
    pub columns: usize,
    pub records: usize,
    pub valid_width: usize,
    pub rejected_width: usize,
    pub rejected_record_numbers: Vec<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Start,
    Unquoted,
    Quoted,
    Closed,
}

struct Inspector {
    receipt: Receipt,
    headers: BTreeSet<String>,
    field: String,
    field_bytes: usize,
    width: usize,
    header: bool,
}

impl Inspector {
    fn character(&mut self, c: char) -> Result<(), &'static str> {
        self.field_bytes += c.len_utf8();
        if self.field_bytes > MAX_FIELD_BYTES {
            return Err("field_limit");
        }
        if self.header {
            self.field.push(c);
        }
        Ok(())
    }

    fn end_field(&mut self) -> Result<(), &'static str> {
        self.width += 1;
        if self.width > MAX_COLUMNS {
            return Err("column_limit");
        }
        if self.header {
            let key = exact_header(&self.field);
            if key.is_empty() || !self.headers.insert(key) {
                return Err("invalid_header");
            }
        }
        self.field.clear();
        self.field_bytes = 0;
        Ok(())
    }

    fn end_record(&mut self) -> Result<(), &'static str> {
        self.end_field()?;
        if self.header {
            self.receipt.columns = self.width;
            self.header = false;
        } else {
            self.receipt.records += 1;
            if self.receipt.records > MAX_ROWS {
                return Err("row_limit");
            }
            if self.width == self.receipt.columns {
                self.receipt.valid_width += 1;
            } else {
                self.receipt.rejected_width += 1;
                if self.receipt.rejected_record_numbers.len() < MAX_ERRORS {
                    self.receipt
                        .rejected_record_numbers
                        .push(self.receipt.records + 1);
                }
            }
        }
        self.width = 0;
        Ok(())
    }
}

/// Explicit delimiter; UTF-8 only. A record number counts logical CSV records,
/// not physical lines. Valid width is structural, never permission to import.
pub fn inspect(bytes: &[u8], delimiter: char) -> Result<Receipt, &'static str> {
    if bytes.is_empty() || bytes.len() as u64 > MAX_FILE {
        return Err("file_limit");
    }
    if !matches!(delimiter, ',' | ';' | '\t') {
        return Err("invalid_delimiter");
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "invalid_encoding")?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if text.is_empty() || text.contains('\0') {
        return Err("invalid_text");
    }
    let mut inspector = Inspector {
        receipt: Receipt {
            columns: 0,
            records: 0,
            valid_width: 0,
            rejected_width: 0,
            rejected_record_numbers: Vec::new(),
        },
        headers: BTreeSet::new(),
        field: String::new(),
        field_bytes: 0,
        width: 0,
        header: true,
    };
    let mut state = State::Start;
    let mut chars = text.chars().peekable();
    let mut pending = false;
    while let Some(c) = chars.next() {
        pending = true;
        if state == State::Quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    inspector.character('"')?;
                } else {
                    state = State::Closed;
                }
            } else {
                inspector.character(c)?;
            }
        } else if c == delimiter {
            inspector.end_field()?;
            state = State::Start;
        } else if matches!(c, '\r' | '\n') {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            inspector.end_record()?;
            state = State::Start;
            pending = false;
        } else if c == '"' && state == State::Start {
            state = State::Quoted;
        } else if c == '"' || state == State::Closed {
            return Err("invalid_quote");
        } else {
            state = State::Unquoted;
            inspector.character(c)?;
        }
    }
    if state == State::Quoted {
        return Err("invalid_quote");
    }
    if pending {
        inspector.end_record()?;
    }
    if inspector.header || inspector.receipt.records == 0 {
        return Err("missing_records");
    }
    Ok(inspector.receipt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_large_records() {
        for size in [10_000, 100_000] {
            let text = format!("Code;Value\n{}", "A;0\n".repeat(size));
            let result = inspect(text.as_bytes(), ';').unwrap();
            assert_eq!(result.records, size);
            assert_eq!(result.valid_width, size);
            assert_eq!(result.rejected_width, 0);
        }
        let text = format!("Code;Value\n{}", "A;0\n".repeat(MAX_ROWS + 1));
        assert_eq!(inspect(text.as_bytes(), ';'), Err("row_limit"));
    }

    #[test]
    fn quotes_bom_and_logical_record_numbers() {
        let text = "\u{feff}Code,Value\r\n\"A,B\",\"x\nz\"\r\nC\r\nD,0\r\n";
        let result = inspect(text.as_bytes(), ',').unwrap();
        assert_eq!(result.columns, 2);
        assert_eq!(result.records, 3);
        assert_eq!(result.valid_width, 2);
        assert_eq!(result.rejected_width, 1);
        assert_eq!(result.rejected_record_numbers, vec![3]);
    }

    #[test]
    fn fail_closed_on_ambiguous_headers_and_malformed_csv() {
        for text in ["A,a\n1,2", "A,\n1,2", "A,B\n\"x", "A,B\nx\"y,2"] {
            assert!(inspect(text.as_bytes(), ',').is_err());
        }
        assert!(inspect(b"A,B\n\"x\"z,2", ',').is_err());
        assert!(inspect(b"A,B\n", ',').is_err());
        assert!(inspect(b"A,B\n\0,2", ',').is_err());
        assert!(inspect(&[0xff], ',').is_err());
    }

    #[test]
    fn receipts_are_bounded_and_do_not_contain_source_values() {
        let text = format!("Private,Value\n{}", "secret\n".repeat(25));
        let receipt = inspect(text.as_bytes(), ',').unwrap();
        assert_eq!(receipt.rejected_width, 25);
        assert_eq!(receipt.rejected_record_numbers.len(), MAX_ERRORS);
        assert!(!serde_json::to_string(&receipt).unwrap().contains("secret"));
        let oversized = format!("A,B\n{},0", "x".repeat(MAX_FIELD_BYTES + 1));
        assert_eq!(inspect(oversized.as_bytes(), ','), Err("field_limit"));
    }
}
