use std::io::Write;
use std::process::ExitCode;

use hexview::{diff_ranges, dump, find_all, parse_hex};

const USAGE: &str = "\
hexview - look at bytes without changing them

USAGE:
    hexview <file> [--skip N] [--length N] [--width N]
    hexview search <file> (--text STR | --hex BYTES)
    hexview diff <left> <right>

OPTIONS:
    --skip N     start N bytes into the file
    --length N   stop after N bytes
    --width N    bytes per line (default 16)
    --text STR   search for a literal string
    --hex BYTES  search for bytes: \"de ad be ef\" or \"deadbeef\"

EXIT STATUS:
    dump      0, or 1 when the file cannot be read
    search    0 when found, 1 when not found
    diff      0 when identical, 1 when they differ
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "-h" || args[0] == "--help" {
        print!("{USAGE}");
        return ExitCode::SUCCESS;
    }

    match args[0].as_str() {
        "search" => search(&args[1..]),
        "diff" => diff(&args[1..]),
        _ => dump_command(&args),
    }
}

struct Options {
    positional: Vec<String>,
    skip: usize,
    length: Option<usize>,
    width: usize,
    text: Option<String>,
    hex: Option<String>,
}

fn parse_options(args: &[String]) -> Result<Options, String> {
    let mut options = Options {
        positional: Vec::new(),
        skip: 0,
        length: None,
        width: 16,
        text: None,
        hex: None,
    };

    let mut index = 0;
    while index < args.len() {
        let value = |at: usize, flag: &str| -> Result<String, String> {
            args.get(at + 1)
                .cloned()
                .ok_or_else(|| format!("{flag} needs a value"))
        };
        match args[index].as_str() {
            "--skip" => {
                options.skip = value(index, "--skip")?
                    .parse()
                    .map_err(|_| "--skip needs a number".to_string())?;
                index += 2;
            }
            "--length" => {
                options.length = Some(
                    value(index, "--length")?
                        .parse()
                        .map_err(|_| "--length needs a number".to_string())?,
                );
                index += 2;
            }
            "--width" => {
                options.width = value(index, "--width")?
                    .parse()
                    .map_err(|_| "--width needs a number".to_string())?;
                index += 2;
            }
            "--text" => {
                options.text = Some(value(index, "--text")?);
                index += 2;
            }
            "--hex" => {
                options.hex = Some(value(index, "--hex")?);
                index += 2;
            }
            flag if flag.starts_with("--") => return Err(format!("unknown option {flag}")),
            path => {
                options.positional.push(path.to_string());
                index += 1;
            }
        }
    }
    Ok(options)
}

fn read(path: &str) -> Result<Vec<u8>, ExitCode> {
    std::fs::read(path).map_err(|error| {
        eprintln!("hexview: cannot read {path}: {error}");
        ExitCode::FAILURE
    })
}

fn dump_command(args: &[String]) -> ExitCode {
    let options = match parse_options(args) {
        Ok(options) => options,
        Err(message) => return fail(&message),
    };
    let Some(path) = options.positional.first() else {
        return fail("no file given");
    };

    let bytes = match read(path) {
        Ok(bytes) => bytes,
        Err(code) => return code,
    };

    let start = options.skip.min(bytes.len());
    let end = match options.length {
        Some(length) => (start + length).min(bytes.len()),
        None => bytes.len(),
    };

    for line in dump(&bytes[start..end], start as u64, options.width) {
        emit(&line);
    }
    ExitCode::SUCCESS
}

fn search(args: &[String]) -> ExitCode {
    let options = match parse_options(args) {
        Ok(options) => options,
        Err(message) => return fail(&message),
    };
    let Some(path) = options.positional.first() else {
        return fail("no file given");
    };

    let needle = match (&options.text, &options.hex) {
        (Some(text), None) => text.as_bytes().to_vec(),
        (None, Some(hex)) => match parse_hex(hex) {
            Ok(bytes) => bytes,
            Err(message) => return fail(&message),
        },
        (Some(_), Some(_)) => return fail("give --text or --hex, not both"),
        (None, None) => return fail("nothing to search for: use --text or --hex"),
    };

    let bytes = match read(path) {
        Ok(bytes) => bytes,
        Err(code) => return code,
    };

    let hits = find_all(&bytes, &needle);
    if hits.is_empty() {
        eprintln!("hexview: no match for {} bytes", needle.len());
        return ExitCode::FAILURE;
    }

    for offset in &hits {
        emit(&format!("0x{offset:08x}"));
    }
    eprintln!("{} match(es)", hits.len());
    ExitCode::SUCCESS
}

fn diff(args: &[String]) -> ExitCode {
    let options = match parse_options(args) {
        Ok(options) => options,
        Err(message) => return fail(&message),
    };
    let (Some(left_path), Some(right_path)) =
        (options.positional.first(), options.positional.get(1))
    else {
        return fail("diff needs two files");
    };

    let left = match read(left_path) {
        Ok(bytes) => bytes,
        Err(code) => return code,
    };
    let right = match read(right_path) {
        Ok(bytes) => bytes,
        Err(code) => return code,
    };

    let ranges = diff_ranges(&left, &right);
    if ranges.is_empty() {
        emit("identical");
        return ExitCode::SUCCESS;
    }

    let differing: usize = ranges.iter().map(|(start, end)| end - start).sum();
    emit(&format!(
        "{} range(s), {differing} byte(s) differ",
        ranges.len()
    ));
    for (start, end) in ranges {
        emit(&format!(
            "  [{start:#010x}..{end:#010x})  {} byte(s)",
            end - start
        ));
        emit(&format!("    left   {}", preview(&left, start, end)));
        emit(&format!("    right  {}", preview(&right, start, end)));
    }
    ExitCode::from(1)
}

/// First bytes of a range, hex and printable, short enough for one line.
fn preview(bytes: &[u8], start: usize, end: usize) -> String {
    let slice = bytes.get(start..end.min(start + 8)).unwrap_or(&[]);
    if slice.is_empty() {
        return "(nothing)".to_string();
    }
    let hex: Vec<String> = slice.iter().map(|byte| format!("{byte:02x}")).collect();
    let text: String = slice
        .iter()
        .map(|&byte| match byte {
            0x20..=0x7e => byte as char,
            _ => '.',
        })
        .collect();
    let more = if end - start > slice.len() {
        " ..."
    } else {
        ""
    };
    format!("{}{more}  |{text}|", hex.join(" "))
}

fn fail(message: &str) -> ExitCode {
    eprintln!("hexview: {message}");
    eprintln!("try: hexview --help");
    ExitCode::FAILURE
}

fn emit(text: &str) {
    let mut stdout = std::io::stdout().lock();
    if let Err(error) = writeln!(stdout, "{text}") {
        if error.kind() == std::io::ErrorKind::BrokenPipe {
            std::process::exit(0);
        }
    }
}
