#![forbid(unsafe_code)]
use aureka_workbook::{MAX_FILE, Report, inspect_bytes};
use std::{fs::File, io::Read, path::Path, process::ExitCode};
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
    inspect_bytes(filename, bytes, room)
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
