# akari-cli

A command-line tool for browsing and downloading manga from the [Akari](https://akarimanga.dpdns.org/) API.

## Installation

```bash
cargo build --release
```

The binary is output to `target/release/akari`.

## Usage

```
akari manga <COMMAND>
```

### Commands

| Command                                       | Description                        |
| --------------------------------------------- | ---------------------------------- |
| `akari manga list`                            | List all available manga           |
| `akari manga search <QUERY>`                  | Search manga by title              |
| `akari manga <ID>`                            | Fetch details for a specific manga |
| `akari manga <ID> chapters`                   | List chapters for a manga          |
| `akari manga <ID> chapters download <NUMBER>` | Download one or more chapters      |

### Pagination

The `list`, `search`, and `chapters` commands accept optional pagination flags:

| Flag                  | Description              |
| --------------------- | ------------------------ |
| `-p, --page <N>`      | Page number (1-based)    |
| `-s, --page-size <N>` | Number of items per page |

### Output format

By default, fetched data is shown as a compact table. Use `--output-format json` when you want the raw JSON response instead:

```bash
akari --output-format json manga list
```

### Downloading chapters

The `download` command accepts a single chapter number or a range:

```bash
# Single chapter
akari manga abc123 chapters download 5

# Decimal chapter
akari manga abc123 chapters download 5.1

# Range
akari manga abc123 chapters download 1-10
```

Images are saved to `./<manga title>/<chapter title>/` relative to the current directory.

## Examples

```bash
# List all manga, page 2
akari manga list -p 2 -s 20

# Search for a title
akari manga search "one piece"

# View manga details
akari manga abc123

# List chapters
akari manga abc123 chapters

# Download chapters 1 through 5
akari manga abc123 chapters download 1-5
```
