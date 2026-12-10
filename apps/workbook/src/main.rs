#![forbid(unsafe_code)]
//! Offline, metadata-only XLSX inspection. Never uploads or imports records.
use aureka_engine::workbook_routing::{classify, standard};
use calamine::{DataRef, Reader, Xlsx, open_workbook_from_rs};
use serde::Serialize;
use std::{
    fs::File,
    io::{Cursor, Read},
    path::Path,
    process::ExitCode,
};

const MAX_FILE: u64 = 5 * 1024 * 1024;
const MAX_EXPANDED: u64 = 64 * 1024 * 1024;
const MAX_ENTRIES: usize = 512;
const MAX_CELLS: usize = 250_000;

#[derive(Serialize)]
struct Sheet {
    index: usize,
    used_cells: usize,
    rows: u32,
    columns: u32,
    error_cells: usize,
}
#[derive(Serialize)]
struct Report {
    sheets: Vec<Sheet>,
    hint: Option<aureka_engine::workbook_routing::Hint>,
    standard_for_selected_room: bool,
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

fn inspect(path: &Path, room: u32) -> Result<Report, &'static str> {
    let filename = path
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("Invalid filename")?;
    if !filename.to_ascii_lowercase().ends_with(".xlsx") {
        return Err("Only XLSX is accepted");
    }
    let file = File::open(path).map_err(|_| "Cannot open workbook")?;
    if !file
        .metadata()
        .map_err(|_| "Cannot inspect file")?
        .is_file()
    {
        return Err("Regular files only");
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Cannot read workbook")?;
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
    let mut total = 0usize;
    for (index, name) in names.iter().enumerate() {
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
                sheet.used_cells += 1;
                sheet.rows = sheet.rows.max(r + 1);
                sheet.columns = sheet.columns.max(c + 1);
                if matches!(cell.get_value(), DataRef::Error(_)) {
                    sheet.error_cells += 1;
                }
            }
        }
        sheets.push(sheet);
    }
    let hint = classify(filename);
    let standard_for_selected_room = standard(hint.as_ref(), room, &names);
    Ok(Report {
        sheets,
        hint,
        standard_for_selected_room,
    })
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 2 {
        eprintln!("Usage: aureka-workbook <local.xlsx> <selected-room-id>");
        return ExitCode::FAILURE;
    }
    let Some(room) = args[1]
        .to_str()
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|n| *n > 0)
    else {
        eprintln!("Invalid selected room");
        return ExitCode::FAILURE;
    };
    match inspect(Path::new(&args[0]), room) {
        Ok(report) => match serde_json::to_string_pretty(&report) {
            Ok(text) => {
                println!("{text}");
                ExitCode::SUCCESS
            }
            Err(_) => ExitCode::FAILURE,
        },
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_non_zip() {
        assert!(preflight(b"not an archive").is_err());
    }
}
