//! Local worksheet display. Keep the CLI's serializable Report free of cell data.
use calamine::DataRef;
use std::collections::BTreeMap;

type Row = BTreeMap<u32, String>;
type Rows = BTreeMap<u32, Row>;
pub const LIMIT: &str =
    "Tampilan melebihi batas 8 MiB atau 4.096 byte per sel. Perkecil berkas lalu coba lagi.";

pub fn read(
    filename: &str,
    bytes: Vec<u8>,
    room: u32,
) -> Result<(super::Report, Vec<Table>), &'static str> {
    super::scan(filename, bytes, room, true)
}

pub(super) fn push(
    rows: &mut Rows,
    row: u32,
    col: u32,
    value: &DataRef<'_>,
    remaining: &mut usize,
) -> Result<(), &'static str> {
    let text = match value {
        DataRef::Empty => return Ok(()),
        DataRef::Int(n) => n.to_string(),
        DataRef::Float(n) => n.to_string(),
        DataRef::Bool(b) => if *b { "TRUE" } else { "FALSE" }.into(),
        DataRef::Error(e) => e.to_string(),
        DataRef::DateTime(v) if !v.is_duration() && (1.0..2_958_466.0).contains(&v.as_f64()) => {
            let (y, m, d, h, min, sec, ms) = v.to_ymd_hms_milli();
            let mut result = format!("{d:02}/{m:02}/{y:04}");
            if (h, min, sec, ms) != (0, 0, 0, 0) {
                result.push_str(&format!(" {h:02}:{min:02}:{sec:02}"));
                if ms != 0 {
                    result.push_str(&format!(".{ms:03}"));
                }
            }
            result
        }
        DataRef::DateTime(v) => v.as_f64().to_string(),
        DataRef::String(s) | DataRef::DurationIso(s) | DataRef::DateTimeIso(s) => s.clone(),
        DataRef::SharedString(s) => s.to_string(),
    };
    if text.len() > 4096 {
        return Err(LIMIT);
    }
    *remaining = remaining.checked_sub(text.len()).ok_or(LIMIT)?;
    if !text.trim().is_empty() && rows.entry(row).or_default().insert(col, text).is_some() {
        return Err("Duplicate cell");
    }
    Ok(())
}

// Sparse rows avoid allocating a rectangle for distant Excel coordinates.
pub struct Table {
    pub name: String,
    pub errors: usize,
    rows: Vec<(u32, Row)>,
    first_col: u32,
    last_col: u32,
}

impl Table {
    pub(super) fn from_rows(name: &str, rows: Rows, errors: usize) -> Option<Self> {
        let first_col = rows
            .values()
            .filter_map(|r| r.keys().next())
            .min()
            .copied()?;
        let last_col = rows
            .values()
            .filter_map(|r| r.keys().next_back())
            .max()
            .copied()?;
        Some(Self {
            name: name.into(),
            errors,
            rows: rows.into_iter().collect(),
            first_col,
            last_col,
        })
    }
    pub fn first_row(&self) -> u32 {
        self.rows[0].0
    }
    pub fn data_start(&self, header: u32) -> Result<usize, &'static str> {
        if self.last_col - self.first_col >= 128 {
            return Err("Pilih lembar dengan rentang maksimal 128 kolom.");
        }
        let start = self
            .rows
            .binary_search_by_key(&header, |r| r.0)
            .map_err(|_| "Pilih nomor baris Excel yang berisi judul kolom.")?
            + 1;
        if start == self.rows.len() {
            return Err("Tidak ada data di bawah judul. Pilih baris atau lembar lain.");
        }
        Ok(start)
    }
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }
    pub fn width(&self) -> u32 {
        self.last_col - self.first_col + 1
    }
    pub fn cells(&self, index: usize) -> impl Iterator<Item = Option<&str>> {
        (self.first_col..=self.last_col)
            .map(move |c| self.rows[index].1.get(&c).map(String::as_str))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coordinates_headers_and_empty_cells() {
        let mut rows = Rows::new();
        let mut budget = 256;
        for (r, c, v) in [
            (2, 3, DataRef::SharedString("Laporan")),
            (5, 3, DataRef::SharedString("Unit")),
            (5, 5, DataRef::SharedString("Nilai")),
            (6, 3, DataRef::SharedString("001")),
            (6, 5, DataRef::Int(0)),
            (1048576, 4, DataRef::Bool(false)),
        ] {
            push(&mut rows, r, c, &v, &mut budget).unwrap();
        }
        let t = Table::from_rows("Uji", rows, 0).unwrap();
        assert_eq!(t.first_row(), 2);
        assert_eq!(t.data_start(5), Ok(2));
        assert!(t.data_start(4).is_err());
        assert!(t.data_start(1048576).is_err());
        assert_eq!(
            t.cells(2).collect::<Vec<_>>(),
            [Some("001"), None, Some("0")]
        );
        assert_eq!(t.cells(3).collect::<Vec<_>>(), [None, Some("FALSE"), None]);
    }
    #[test]
    fn rejects_excessive_or_ambiguous_tables() {
        let mut rows = Rows::new();
        let mut budget = 3;
        let v = DataRef::Int(1);
        push(&mut rows, 1, 0, &v, &mut budget).unwrap();
        push(&mut rows, 2, 128, &v, &mut budget).unwrap();
        assert_eq!(
            push(&mut rows, 2, 128, &v, &mut budget),
            Err("Duplicate cell")
        );
        assert_eq!(push(&mut rows, 3, 0, &v, &mut budget), Err(LIMIT));
        assert!(
            Table::from_rows("Uji", rows, 0)
                .unwrap()
                .data_start(1)
                .is_err()
        );
    }
}
