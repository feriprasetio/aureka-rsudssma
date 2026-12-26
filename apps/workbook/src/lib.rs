#![forbid(unsafe_code)]
//! Bounded XLSX inspection and opt-in in-memory table display. No uploads.
use aureka_engine::workbook_routing::{classify, standard};
use calamine::{DataRef, Reader, Xlsx, open_workbook_from_rs};
use serde::Serialize;
use std::io::{Cursor, Read};

pub mod csv_preflight;
pub mod display;

pub const MAX_FILE: u64 = 5 * 1024 * 1024;
const MAX_EXPANDED: u64 = 64 * 1024 * 1024;
const MAX_ENTRIES: usize = 512;
const MAX_CELLS: usize = 250_000;

#[derive(Serialize)]
pub struct Sheet {
    pub index: usize,
    pub used_cells: usize,
    pub rows: u32,
    pub columns: u32,
    pub error_cells: usize,
}
#[derive(Serialize)]
pub struct Report {
    pub sheets: Vec<Sheet>,
    pub hint: Option<aureka_engine::workbook_routing::Hint>,
    pub standard_for_selected_room: bool,
}

fn preflight(bytes: &[u8]) -> Result<(), &'static str> {
    let mut archive =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| "Invalid XLSX container")?;
    if archive.is_empty() || archive.len() > MAX_ENTRIES {
        return Err("Invalid archive entry count");
    }
    let mut total = 0u64;
    let mut names = std::collections::BTreeSet::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|_| "Invalid archive entry")?;
        let name = entry
            .name()
            .map_err(|_| "Invalid archive entry name")?
            .to_string();
        if entry.enclosed_name().is_none()
            || !names.insert(name.clone())
            || name.to_ascii_lowercase().contains("vbaproject")
            || name.starts_with("xl/externalLinks/")
        {
            return Err("Unsafe or unsupported archive content");
        }
        let declared = entry.size();
        if declared > MAX_EXPANDED.saturating_sub(total) {
            return Err("Expanded workbook limit exceeded");
        }
        let actual = std::io::copy(
            &mut entry.by_ref().take(MAX_EXPANDED.saturating_sub(total) + 1),
            &mut std::io::sink(),
        )
        .map_err(|_| "Invalid archive data")?;
        if actual != declared || actual > MAX_EXPANDED.saturating_sub(total) {
            return Err("Expanded workbook limit exceeded");
        }
        total += actual;
    }
    if !names.contains("[Content_Types].xml") || !names.contains("xl/workbook.xml") {
        return Err("Not an XLSX workbook");
    }
    Ok(())
}

pub fn inspect_bytes(filename: &str, bytes: Vec<u8>, room: u32) -> Result<Report, &'static str> {
    scan(filename, bytes, room, false).map(|(report, _)| report)
}

fn scan(
    filename: &str,
    bytes: Vec<u8>,
    room: u32,
    display: bool,
) -> Result<(Report, Vec<display::Table>), &'static str> {
    if room == 0 || !filename.to_ascii_lowercase().ends_with(".xlsx") {
        return Err("Only XLSX and a valid room are accepted");
    }
    if bytes.is_empty() || bytes.len() as u64 > MAX_FILE {
        return Err("Workbook must be 1 byte to 5 MiB");
    }
    preflight(&bytes)?;
    let mut book: Xlsx<_> =
        open_workbook_from_rs(Cursor::new(bytes)).map_err(|_| "Cannot parse XLSX workbook")?;
    let names = book.sheet_names();
    if names.len() > 64 {
        return Err("Too many sheets");
    }
    let mut sheets = Vec::new();
    let mut tables = Vec::new();
    let mut remaining = 8 * 1024 * 1024;
    let mut total = 0usize;
    for (index, name) in names.iter().enumerate() {
        let visible =
            display && book.sheets_metadata()[index].visible == calamine::SheetVisible::Visible;
        let mut rows = std::collections::BTreeMap::new();
        let mut stream = book
            .worksheet_cells_reader(name)
            .map_err(|_| "Cannot open worksheet")?;
        let mut sheet = Sheet {
            index: index + 1,
            used_cells: 0,
            rows: 0,
            columns: 0,
            error_cells: 0,
        };
        while let Some(cell) = stream.next_cell().map_err(|_| "Invalid worksheet cell")? {
            total += 1;
            if total > MAX_CELLS {
                return Err("Cell inspection limit exceeded");
            }
            let (r, c) = cell.get_position();
            if r >= 1_048_576 || c >= 16_384 {
                return Err("Invalid cell coordinates");
            }
            if !matches!(cell.get_value(), DataRef::Empty) {
                if visible {
                    display::push(&mut rows, r + 1, c, cell.get_value(), &mut remaining)?;
                }
                sheet.used_cells += 1;
                sheet.rows = sheet.rows.max(r + 1);
                sheet.columns = sheet.columns.max(c + 1);
                if matches!(cell.get_value(), DataRef::Error(_)) {
                    sheet.error_cells += 1;
                }
            }
        }
        if let Some(table) = display::Table::from_rows(name, rows, sheet.error_cells) {
            tables.push(table);
        }
        sheets.push(sheet);
    }
    let hint = classify(filename);
    let standard_for_selected_room = standard(hint.as_ref(), room, &names);
    Ok((
        Report {
            sheets,
            hint,
            standard_for_selected_room,
        },
        tables,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_non_zip() {
        assert!(preflight(b"not an archive").is_err());
    }
}
