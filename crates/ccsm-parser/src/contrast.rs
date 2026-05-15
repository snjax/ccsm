//! WCAG contrast computation utilities for verifying syntax theme readability.

/// Computes relative luminance for an sRGB color.
pub fn relative_luminance(rgb: [f32; 3]) -> f32 {
    let [r, g, b] = rgb.map(gamma_expand);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Computes the WCAG contrast ratio between two sRGB colors.
pub fn contrast_ratio(a: [f32; 3], b: [f32; 3]) -> f32 {
    let a = relative_luminance(a);
    let b = relative_luminance(b);
    let lighter = a.max(b);
    let darker = a.min(b);

    (lighter + 0.05) / (darker + 0.05)
}

/// Parses a hex color into normalized sRGB channels.
pub fn parse_hex(hex: &str) -> Option<[f32; 3]> {
    let hex = hex.strip_prefix('#').unwrap_or(hex);
    let channels = match hex.len() {
        3 => {
            let mut expanded = String::with_capacity(6);
            for char in hex.chars() {
                expanded.push(char);
                expanded.push(char);
            }
            expanded
        }
        6 => hex.to_owned(),
        _ => return None,
    };

    let red = u8::from_str_radix(&channels[0..2], 16).ok()?;
    let green = u8::from_str_radix(&channels[2..4], 16).ok()?;
    let blue = u8::from_str_radix(&channels[4..6], 16).ok()?;

    Some([
        f32::from(red) / 255.0,
        f32::from(green) / 255.0,
        f32::from(blue) / 255.0,
    ])
}

fn gamma_expand(channel: f32) -> f32 {
    if channel <= 0.03928 {
        channel / 12.92
    } else {
        ((channel + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx_eq(actual: f32, expected: f32, tolerance: f32) {
        assert!(
            (actual - expected).abs() <= tolerance,
            "expected {actual} to be within {tolerance} of {expected}"
        );
    }

    #[test]
    fn white_vs_black_is_21_to_1() {
        approx_eq(contrast_ratio([1.0, 1.0, 1.0], [0.0, 0.0, 0.0]), 21.0, 0.01);
    }

    #[test]
    fn same_color_is_1_to_1() {
        approx_eq(contrast_ratio([0.2, 0.4, 0.6], [0.2, 0.4, 0.6]), 1.0, 0.01);
    }

    #[test]
    fn known_pair_matches_expected_ratio() {
        let white = parse_hex("#ffffff").unwrap();
        let gray = parse_hex("#767676").unwrap();

        approx_eq(contrast_ratio(white, gray), 4.54, 0.02);
    }

    #[test]
    fn parse_hex_expands_shorthand() {
        assert_eq!(
            parse_hex("#abc"),
            Some([
                f32::from(0xaa_u8) / 255.0,
                f32::from(0xbb_u8) / 255.0,
                f32::from(0xcc_u8) / 255.0,
            ])
        );
    }
}
