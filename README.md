# hexview

[![CI](https://github.com/antonocik/hexview/actions/workflows/ci.yml/badge.svg)](https://github.com/antonocik/hexview/actions/workflows/ci.yml)

A read-only hex viewer with byte-pattern search and a byte-level diff of two files.

```
$ hexview /bin/ls --length 32
00000000  7f 45 4c 46 02 01 01 00  00 00 00 00 00 00 00 00  |.ELF............|
00000010  03 00 3e 00 01 00 00 00  60 67 00 00 00 00 00 00  |..>.....`g......|
```

Nothing in this tool writes to a file. It reads, prints, and exits.

## Install

```bash
cargo build --release
./target/release/hexview --help
```

## Usage

```bash
hexview <file> [--skip N] [--length N] [--width N]

hexview search <file> --text "GET /"        # literal string
hexview search <file> --hex "de ad be ef"   # bytes, spaces optional

hexview diff left.bin right.bin
```

Offsets keep the real position in the file even when you use `--skip`, so a slice
from the middle of a 2 MiB image still prints its true address.

### Search

```bash
$ hexview search firmware.bin --hex "de ad be ef"
0x000001a4
0x00002010
2 match(es)
```

Overlapping matches are reported, and a miss exits `1` so it works in `if` statements.

### Diff

```bash
$ hexview diff old.bin new.bin
1 range(s), 2 byte(s) differ
  [0x00000002..0x00000004)  2 byte(s)
    left   63 64  |cd|
    right  58 59  |XY|
```

Adjacent differing bytes are merged into one range. A file that is longer than the
other produces a trailing range, which is how append-only changes show up.

## Exit status

| Command | 0 | 1 |
| :--- | :--- | :--- |
| `hexview` | printed | file cannot be read |
| `search` | found | not found, or cannot read |
| `diff` | identical | differs, or cannot read |

## What it does not do

- **No editing.** There is no insert, patch or overwrite mode.
- **No smart diff.** It compares bytes, not lines or structures, so a one-byte
  insertion in the middle shows up as everything after it differing. Use `diff` or
  `bsdiff` for structured changes.
- **Search is a linear scan.** Fine for firmware-sized files, not tuned for
  multi-gigabyte images.
- **No entropy or structure view.** That is what `binpeek` does.

## Layout

```
src/lib.rs    dump rendering, hex parsing, search, diff ranges
src/main.rs   the three commands and their exit codes
tests/cli.rs  end-to-end runs against fixture files
```

## Tests

```bash
cargo test
```

21 tests. The library tests pin the exact dump layout (column alignment is easy to
break and annoying to notice), plus the edge cases: overlapping matches, odd-length
hex input, ranges that run to end of file, and a shorter left-hand file.

## License

MIT.
