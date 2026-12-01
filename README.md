# LogLyzer

A fast, streaming analyzer for JSONL log files, built in Rust.

LogLyzer scans directories of `.log` / `.log.gz` files, filters records with
[JMESPath](https://jmespath.org/) expressions, and returns results in the order
they happened — sorted, if you ask for it, across every file it read.

## Why

Classic log tools force a choice: `grep` is fast but treats logs as flat text,
`jq` understands JSON but handles one stream at a time. LogLyzer does the
boring middle part: *many* files, *structured* records, *one* command.

- **Structure-aware filtering.** `--filter 'level == `30` && msg ~= "timeout"'`
  instead of regex archaeology over escaped JSON.
- **Chronological order across files.** Logs rotate; time doesn't.
  `--sort-by time` interleaves rotated chunks back into one timeline.
- **Parallel by default.** Records are parsed in parallel across CPU cores;
  filtered results are kept in memory, so a filtered run over a 380 MB file
  stays at ~14 MB RSS.
- **Compressed logs are first-class.** `.log.gz` files are decoded and filtered
  in the same pass.

## Install

```bash
git clone https://github.com/igorslepenkov/loglyzer
cd loglyzer
cargo build --release
```

The binary lands in `target/release/loglyzer`.

## Usage

```bash
# Every error for a request, in chronological order, across a log directory
loglyzer -d logs/ --filter 'level == `50` && requestId == "abc-123"' --sort-by time

# Compact output (one record per line, safe for pipes) into another tool
loglyzer -d logs/ --filter 'msg ~= "SELECT"' -c | jq -r '.message'

# Slowest requests, last hour, top of the output
loglyzer -d logs/ --sort-by time --filter 'responseTime > `1000`'
```

### Flags

| Flag | Meaning |
|---|---|
| `-d, --dirs` | One or more directories or files to scan (repeatable) |
| `--filter` | JMESPath expression that must evaluate to `true` for a record to pass |
| `--sort-by` | JMESPath expression used to sort the output |
| `-j, --jobs` | Number of worker threads (default: available parallelism) |
| `-c, --compact` | One record per line, no colors — the pipe-friendly mode |
| `-q, --quiet` | Run without printing results (useful for benchmarking) |
| `-f, --from` / `-t, --to` | Only files created in the given date range (`YYYY-MM-DD`) |

## Output

By default records are pretty-printed with colors for the terminal. When the
output is piped, use `-c` for stable line-per-record output — the mode that
plays well with `jq`, `wc`, `grep`, and friends.

## Notes and limitations

- **One JSON value per line.** Files are read as JSONL; a record that spans
  multiple physical lines is not supported.
- **JMESPath literals.** Numbers in expressions must be JSON literals in
  backticks: `level == `30`` works, `level == 30` is a parse error.
- **Sorting of strings is lexicographic.** For ISO 8601 timestamps with a
  consistent format this equals chronological order; mixed formats sort by
  their textual form.
- **Malformed lines are counted, not fatal.** Lines that fail to parse are
  reported to stderr and skipped, so one broken export doesn't hide the rest
  of the data.
- **`.gz` decoding is sequential.** Compression defeats random access, so
  decompression runs in a single stream while parsing is parallel.

## Benchmarks

Measured on a laptop (i7-13700H, WSL2) over a 380 MB / 578k-line production
JSONL log with a selective filter:

| Mode | Wall time |
|---|---|
| 1 worker | 3.8 s |
| 2 workers | 2.0 s |
| 4 workers | 1.4 s |

Pure file reading (no parsing) runs at ~1 GB/s and does not benefit from
parallelism — the win comes from parsing, which is CPU-bound.

## Roadmap

- External sorting: sort datasets that don't fit in RAM by spilling runs to disk
- Streaming output for sorted results (k-way merge)
- An MCP server so coding agents can query logs directly

## License

MIT
