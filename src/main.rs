mod coords;
mod qr;

use clap::Parser;
use coords::parse_coordinates;
use qr::generate_qr;

#[derive(Parser)]
#[command(name = "locqr", about = "Generate a QR code linking to Google Maps from coordinates")]
struct Cli {
    /// Coordinates in any common format.
    /// Examples:
    ///   "40.7128, -74.0060"
    ///   "40°42'46.1\"N 74°0'21.6\"W"
    ///   "40 42 46.1 N 74 0 21.6 W"
    ///   "N40.7128 W74.0060"
    #[arg(required = true, num_args = 1..)]
    coordinates: Vec<String>,

    /// Output file path for the QR code image (PNG)
    #[arg(short, long, default_value = "location_qr.png")]
    output: String,

    /// Size of the QR code image in pixels
    #[arg(short, long, default_value_t = 512)]
    size: u32,
}

fn main() {
    let cli = Cli::parse();

    let input = cli.coordinates.join(" ");
    let (lat, lon) = match parse_coordinates(&input) {
        Ok(coords) => coords,
        Err(e) => {
            eprintln!("Error parsing coordinates: {e}");
            eprintln!();
            eprintln!("Supported formats:");
            eprintln!("  Decimal degrees:    40.7128, -74.0060");
            eprintln!("  DMS (symbols):      40°42'46.1\"N 74°0'21.6\"W");
            eprintln!("  DMS (spaces):       40 42 46.1 N 74 0 21.6 W");
            eprintln!("  Prefix cardinal:    N40.7128 W74.0060");
            eprintln!("  Suffix cardinal:    40.7128N 74.0060W");
            std::process::exit(1);
        }
    };

    let url = format!("https://www.google.com/maps?q={lat},{lon}");

    println!("Parsed coordinates: {lat}, {lon}");
    println!("Google Maps URL:    {url}");

    match generate_qr(&url, &cli.output, cli.size) {
        Ok(()) => println!("QR code saved to:   {}", cli.output),
        Err(e) => {
            eprintln!("Error generating QR code: {e}");
            std::process::exit(1);
        }
    }
}
