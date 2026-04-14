# LocQR

A Rust app that takes coordinates in any common format and generates a QR code linking to the location on Google Maps. Ships with both a GUI and a CLI.

![LocQR Screenshot](screenshots/screenshot.png)

## Download

Grab the latest Windows executable from the [Releases page](https://github.com/CoDeR-Code2026/LocQR/releases/latest) — no installation or Rust toolchain required.

## Features

- Parses multiple coordinate formats automatically
- Generates a PNG QR code that opens Google Maps when scanned
- Animated GUI with reverse geocoding, RTL/Unicode text support, and clipboard copy
- CLI for scripting and automation

## Supported Coordinate Formats

| Format | Example |
|---|---|
| Decimal degrees | `40.7128, -74.0060` |
| Decimal (space-separated) | `40.7128 -74.0060` |
| DMS with symbols | `40°42'46.1"N 74°0'21.6"W` |
| DMS with spaces | `40 42 46.1 N 74 0 21.6 W` |
| Cardinal prefix | `N40.7128 W74.0060` |
| Cardinal suffix | `40.7128N 74.0060W` |

## Build

```bash
cargo build --release
```

Produces two binaries in `target/release/`:
- `locqr` — GUI app (default)
- `locqr-cli` — command-line tool

## GUI Usage

```bash
locqr
```

1. Paste or type coordinates in any format
2. Press **Generate QR** (or hit Enter)
3. QR code appears inline with a clickable Google Maps link
4. Click **Save PNG** to export

## CLI Usage

```bash
# Basic — generates location_qr.png (default)
locqr-cli "40.7128, -74.0060"

# DMS format
locqr-cli "40°42'46.1\"N 74°0'21.6\"W"

# Custom output file and size
locqr-cli "N40.7128 W74.0060" -o my_location.png -s 1024
```

### CLI Options

| Flag | Description | Default |
|---|---|---|
| `-o, --output` | Output PNG file path | `location_qr.png` |
| `-s, --size` | QR image size in pixels | `512` |
| `-h, --help` | Show help | — |
