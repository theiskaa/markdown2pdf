//! Justified text (`Tw` on built-in fonts, `TJ` offsets on embedded
//! Identity-H fonts) and hard line breaks inside table cells.

use super::common::*;
use markdown2pdf::config::ConfigSource;
use markdown2pdf::fonts::FontConfig;
use markdown2pdf::parse_into_bytes;

const JUSTIFY: &str = "[paragraph]\ntext_align = \"justify\"\n";

const PARAGRAPH: &str = "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do \
    eiusmod tempor incididunt ut labore et dolore magna aliqua. Ut enim ad minim veniam, quis \
    nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo consequat. Duis aute \
    irure dolor in reprehenderit in voluptate velit esse cillum dolore eu fugiat nulla.";

fn content(bytes: &[u8]) -> String {
    String::from_utf8_lossy(&scan(bytes)).into_owned()
}

/// The non-zero `Tw` operands of the content stream.
fn word_spacings(s: &str) -> Vec<f32> {
    s.lines()
        .filter_map(|l| l.trim().strip_suffix(" Tw"))
        .filter_map(|v| v.parse::<f32>().ok())
        .filter(|v| *v != 0.0)
        .collect()
}

#[test]
fn justified_builtin_text_sets_word_spacing() {
    let s = content(&render(PARAGRAPH, JUSTIFY));
    assert!(
        !word_spacings(&s).is_empty(),
        "a justified paragraph in a built-in font must stretch its spaces with Tw"
    );
}

#[test]
fn left_aligned_text_sets_no_word_spacing() {
    let s = content(&render(PARAGRAPH, ""));
    assert!(word_spacings(&s).is_empty());
}

#[test]
fn justified_embedded_text_carries_tj_offsets() {
    // Readers apply `Tw` to the single-byte code 32 only, never to an
    // Identity-H font: the slack must travel as TJ offsets.
    let font = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/fonts/STIXTwoMath.otf");
    let cfg = FontConfig::new().with_default_font(font);
    let bytes = parse_into_bytes(
        PARAGRAPH.to_string(),
        ConfigSource::Embedded(JUSTIFY),
        Some(&cfg),
    )
    .expect("render must succeed");
    let s = content(&bytes);
    let stretched = s
        .lines()
        .filter(|l| l.trim().ends_with("] TJ") && l.contains("> -"))
        .count();
    assert!(
        stretched >= 2,
        "every line but the last should be a TJ with negative offsets, got {stretched}"
    );
}

#[test]
fn justified_synthetic_bold_italic_keeps_its_stroke_and_slant() {
    // STIX Two Math ships a regular face only, so `***…***` is drawn
    // with synthetic bold (stroked outlines) and italic (sheared text
    // matrix). The stretch must ride along as TJ offsets inside the
    // stroked runs.
    let font = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/fonts/STIXTwoMath.otf");
    let cfg = FontConfig::new().with_default_font(font);
    let bytes = parse_into_bytes(
        format!("***{PARAGRAPH}***"),
        ConfigSource::Embedded(JUSTIFY),
        Some(&cfg),
    )
    .expect("render must succeed");
    let s = content(&bytes);
    let lines: Vec<&str> = s.lines().map(str::trim).collect();
    assert!(
        lines
            .iter()
            .any(|l| l.ends_with(" Tm") && l.contains("0.2126")),
        "synthetic italic shears the text matrix"
    );
    let mut stroking = false;
    let mut spaced_runs = 0;
    for l in &lines {
        match *l {
            "2 Tr" => stroking = true,
            "0 Tr" => stroking = false,
            _ if l.ends_with("] TJ") && l.contains("> -") => {
                assert!(stroking, "a stretched run lost its stroke: {l}");
                spaced_runs += 1;
            }
            _ => {}
        }
    }
    assert!(
        spaced_runs >= 2,
        "every line but the last should be stretched with TJ offsets, got {spaced_runs}"
    );
}

#[test]
fn br_in_a_table_cell_breaks_the_line_and_grows_the_row() {
    let row = |cell: &str| format!("| A | B |\n|---|---|\n| {cell} | x |\n\nAfter.\n");
    let lines = show_text_lines_of(&render(&row("one<br>two<br><br>three"), ""));
    for word in ["one", "two", "three"] {
        assert!(
            lines.contains(&word.to_string()),
            "{word} on a line of its own: {lines:?}"
        );
    }
    // Each `<br>` adds one line to the row, consecutive ones included.
    let plain = after_baseline(&render(&row("anchor"), ""));
    let one = after_baseline(&render(&row("anchor<br>"), ""));
    let six = after_baseline(&render(&row("anchor<br><br><br><br><br><br>"), ""));
    let line = plain - one;
    assert!(line > 5.0, "one <br> adds a line, moved {line}");
    assert!(
        ((plain - six) - 6.0 * line).abs() < 0.01,
        "six <br> add six lines"
    );
}

fn show_text_lines_of(bytes: &[u8]) -> Vec<String> {
    content(bytes)
        .lines()
        .map(|l| l.trim())
        .filter(|l| l.starts_with('(') && l.ends_with(") Tj"))
        .map(|l| l[1..l.len() - 4].to_string())
        .collect()
}

/// The `y` of the `Td` placing the paragraph after the table: the last
/// absolute text position on the page.
fn after_baseline(bytes: &[u8]) -> f32 {
    content(bytes)
        .lines()
        .filter_map(|l| l.trim().strip_suffix(" Td"))
        .filter_map(|v| v.split_whitespace().nth(1)?.parse::<f32>().ok())
        .next_back()
        .expect("a Td")
}
