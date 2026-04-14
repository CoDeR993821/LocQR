use regex::Regex;

/// Parse a coordinate string in various formats and return (latitude, longitude).
///
/// Supported formats:
///   - Decimal degrees: `40.7128, -74.0060` or `40.7128 -74.0060`
///   - DMS with symbols: `40°42'46.1"N 74°0'21.6"W`
///   - DMS with spaces: `40 42 46.1 N 74 0 21.6 W`
///   - Cardinal prefix:  `N40.7128 W74.0060`
///   - Cardinal suffix:  `40.7128N 74.0060W`
///   - Mixed:            `N40°42'46.1" W74°0'21.6"`
pub fn parse_coordinates(input: &str) -> Result<(f64, f64), String> {
    let input = input.trim();

    if input.is_empty() {
        return Err("Empty input".into());
    }

    if let Some(result) = try_dms_with_direction(input) {
        return validate(result);
    }

    if let Some(result) = try_decimal_with_direction(input) {
        return validate(result);
    }

    if let Some(result) = try_plain_decimal(input) {
        return validate(result);
    }

    Err(format!("Could not parse coordinates from: \"{input}\""))
}

fn validate((lat, lon): (f64, f64)) -> Result<(f64, f64), String> {
    if !(-90.0..=90.0).contains(&lat) {
        return Err(format!("Latitude {lat} is out of range [-90, 90]"));
    }
    if !(-180.0..=180.0).contains(&lon) {
        return Err(format!("Longitude {lon} is out of range [-180, 180]"));
    }
    Ok((lat, lon))
}

/// Plain decimal: `40.7128, -74.0060` or `40.7128 -74.0060`
fn try_plain_decimal(input: &str) -> Option<(f64, f64)> {
    let re = Regex::new(
        r"(?x)
        ^
        \s*([+-]?\d+(?:\.\d+)?)\s*[,;\s]\s*([+-]?\d+(?:\.\d+)?)\s*
        $"
    ).ok()?;

    let caps = re.captures(input)?;
    let lat: f64 = caps[1].parse().ok()?;
    let lon: f64 = caps[2].parse().ok()?;
    Some((lat, lon))
}

/// Decimal degrees with cardinal direction prefix or suffix:
///   `N40.7128 W74.0060`, `40.7128N 74.0060W`, `N 40.7128 W 74.0060`
fn try_decimal_with_direction(input: &str) -> Option<(f64, f64)> {
    let re = Regex::new(
        r"(?xi)
        ^
        \s*([NSEW])?\s*([+-]?\d+(?:\.\d+)?)\s*([NSEW])?\s*
        [,;\s]+
        \s*([NSEW])?\s*([+-]?\d+(?:\.\d+)?)\s*([NSEW])?\s*
        $"
    ).ok()?;

    let caps = re.captures(input)?;

    let dir1 = caps.get(1).or_else(|| caps.get(3)).map(|m| m.as_str().to_uppercase());
    let val1: f64 = caps[2].parse().ok()?;

    let dir2 = caps.get(4).or_else(|| caps.get(6)).map(|m| m.as_str().to_uppercase());
    let val2: f64 = caps[5].parse().ok()?;

    // Need at least one direction letter to distinguish from plain decimal
    if dir1.is_none() && dir2.is_none() {
        return None;
    }

    let (lat, lon) = resolve_lat_lon(val1, dir1.as_deref(), val2, dir2.as_deref())?;
    Some((lat, lon))
}

/// DMS with direction: `40°42'46.1"N 74°0'21.6"W` or `40 42 46.1 N 74 0 21.6 W`
fn try_dms_with_direction(input: &str) -> Option<(f64, f64)> {
    let re = Regex::new(
        r#"(?xi)
        ([NSEW])?\s*
        (\d+)\s*[°d:\s]\s*
        (\d+)\s*['''′m:\s]\s*
        (\d+(?:\.\d+)?)\s*(?:["""″s]?\s*)
        ([NSEW])?\s*
        [,;\s]+
        ([NSEW])?\s*
        (\d+)\s*[°d:\s]\s*
        (\d+)\s*['''′m:\s]\s*
        (\d+(?:\.\d+)?)\s*(?:["""″s]?\s*)
        ([NSEW])?
        "#
    ).ok()?;

    let caps = re.captures(input)?;

    let dir1 = caps.get(1).or_else(|| caps.get(5)).map(|m| m.as_str().to_uppercase());
    let d1: f64 = caps[2].parse().ok()?;
    let m1: f64 = caps[3].parse().ok()?;
    let s1: f64 = caps[4].parse().ok()?;
    let val1 = dms_to_decimal(d1, m1, s1);

    let dir2 = caps.get(6).or_else(|| caps.get(10)).map(|m| m.as_str().to_uppercase());
    let d2: f64 = caps[7].parse().ok()?;
    let m2: f64 = caps[8].parse().ok()?;
    let s2: f64 = caps[9].parse().ok()?;
    let val2 = dms_to_decimal(d2, m2, s2);

    let (lat, lon) = resolve_lat_lon(val1, dir1.as_deref(), val2, dir2.as_deref())?;
    Some((lat, lon))
}

fn dms_to_decimal(degrees: f64, minutes: f64, seconds: f64) -> f64 {
    degrees + minutes / 60.0 + seconds / 3600.0
}

/// Given two values with optional direction letters, figure out which is lat and lon.
fn resolve_lat_lon(
    val1: f64,
    dir1: Option<&str>,
    val2: f64,
    dir2: Option<&str>,
) -> Option<(f64, f64)> {
    let sign = |dir: Option<&str>, v: f64| -> f64 {
        match dir {
            Some("S") | Some("W") => -v.abs(),
            Some("N") | Some("E") => v.abs(),
            _ => v,
        }
    };

    let is_lat = |d: Option<&str>| matches!(d, Some("N") | Some("S"));
    let is_lon = |d: Option<&str>| matches!(d, Some("E") | Some("W"));

    // Both have directions: assign accordingly
    if is_lat(dir1) && is_lon(dir2) {
        return Some((sign(dir1, val1), sign(dir2, val2)));
    }
    if is_lon(dir1) && is_lat(dir2) {
        return Some((sign(dir2, val2), sign(dir1, val1)));
    }

    // Default: first = lat, second = lon
    Some((sign(dir1, val1), sign(dir2, val2)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() < 0.001
    }

    #[test]
    fn plain_decimal() {
        let (lat, lon) = parse_coordinates("40.7128, -74.0060").unwrap();
        assert!(approx(lat, 40.7128));
        assert!(approx(lon, -74.0060));
    }

    #[test]
    fn plain_decimal_space() {
        let (lat, lon) = parse_coordinates("40.7128 -74.0060").unwrap();
        assert!(approx(lat, 40.7128));
        assert!(approx(lon, -74.0060));
    }

    #[test]
    fn dms_symbols() {
        let (lat, lon) = parse_coordinates("40°42'46.1\"N 74°0'21.6\"W").unwrap();
        assert!(approx(lat, 40.7128));
        assert!(approx(lon, -74.006));
    }

    #[test]
    fn dms_spaces() {
        let (lat, lon) = parse_coordinates("40 42 46.1 N 74 0 21.6 W").unwrap();
        assert!(approx(lat, 40.7128));
        assert!(approx(lon, -74.006));
    }

    #[test]
    fn cardinal_prefix() {
        let (lat, lon) = parse_coordinates("N40.7128 W74.0060").unwrap();
        assert!(approx(lat, 40.7128));
        assert!(approx(lon, -74.006));
    }

    #[test]
    fn cardinal_suffix() {
        let (lat, lon) = parse_coordinates("40.7128N 74.0060W").unwrap();
        assert!(approx(lat, 40.7128));
        assert!(approx(lon, -74.006));
    }

    #[test]
    fn out_of_range_lat() {
        assert!(parse_coordinates("91.0, 0.0").is_err());
    }

    #[test]
    fn out_of_range_lon() {
        assert!(parse_coordinates("0.0, 181.0").is_err());
    }

    #[test]
    fn southern_hemisphere() {
        let (lat, lon) = parse_coordinates("33°51'54\"S 151°12'36\"E").unwrap();
        assert!(approx(lat, -33.865));
        assert!(approx(lon, 151.21));
    }
}
