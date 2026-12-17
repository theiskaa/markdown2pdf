//! Schema, theme preset, merge, and error-handling tests for the
//! configuration overhaul. End-to-end byte-level renderer regressions
//! live in `tests/render_fonts.rs`.

use markdown2pdf::config::{ConfigSource, load_config_strict};
use markdown2pdf::styling::{
    Color, DocumentConfig, FontStyleVariant, FontWeight, PageSize, ResolveError, ResolvedStyle,
    Sides, TextAlignment, available_theme_names, load_theme_preset, merge_documents, resolve,
};

#[test]
fn bundled_themes_all_load_cleanly() {
    for name in available_theme_names() {
        let cfg = load_theme_preset(name)
            .unwrap_or_else(|e| panic!("preset `{}` failed to load: {}", name, e));
        let _resolved: ResolvedStyle = resolve(cfg, None)
            .unwrap_or_else(|e| panic!("preset `{}` failed to resolve: {}", name, e));
    }
}

#[test]
fn default_theme_round_trips_into_resolved_style() {
    let style = ResolvedStyle::default();
    assert_eq!(style.paragraph.font_size_pt, 8.0);
    assert_eq!(style.headings[0].font_size_pt, 14.0);
    assert_eq!(style.headings[5].font_size_pt, 8.0);
    assert_eq!(style.page.size, PageSize::A4);
    assert!(matches!(style.page.size, PageSize::A4));
}

#[test]
fn color_deserializes_from_hex_struct_and_array() {
    let hex = r##"[paragraph]
        text_color = "#FF8800""##;
    let s = load_config_strict(ConfigSource::Embedded(hex), None).unwrap();
    assert_eq!(s.paragraph.text_color, Color::rgb(0xFF, 0x88, 0x00));

    let short = r##"[paragraph]
        text_color = "#F80""##;
    let s = load_config_strict(ConfigSource::Embedded(short), None).unwrap();
    assert_eq!(s.paragraph.text_color, Color::rgb(0xFF, 0x88, 0x00));

    let strukt = r#"[paragraph]
        text_color = { r = 10, g = 20, b = 30 }"#;
    let s = load_config_strict(ConfigSource::Embedded(strukt), None).unwrap();
    assert_eq!(s.paragraph.text_color, Color::rgb(10, 20, 30));

    let array = r#"[paragraph]
        text_color = [10, 20, 30]"#;
    let s = load_config_strict(ConfigSource::Embedded(array), None).unwrap();
    assert_eq!(s.paragraph.text_color, Color::rgb(10, 20, 30));
}

#[test]
fn sides_accepts_scalar_pair_quad_and_struct() {
    let scalar = r#"[paragraph]
        padding = 4.0"#;
    let s = load_config_strict(ConfigSource::Embedded(scalar), None).unwrap();
    assert_eq!(
        s.paragraph.padding,
        Sides {
            top: 4.0,
            right: 4.0,
            bottom: 4.0,
            left: 4.0
        }
    );

    let pair = r#"[paragraph]
        padding = [2.0, 6.0]"#;
    let s = load_config_strict(ConfigSource::Embedded(pair), None).unwrap();
    assert_eq!(
        s.paragraph.padding,
        Sides {
            top: 2.0,
            right: 6.0,
            bottom: 2.0,
            left: 6.0
        }
    );

    let quad = r#"[paragraph]
        padding = [1.0, 2.0, 3.0, 4.0]"#;
    let s = load_config_strict(ConfigSource::Embedded(quad), None).unwrap();
    assert_eq!(
        s.paragraph.padding,
        Sides {
            top: 1.0,
            right: 2.0,
            bottom: 3.0,
            left: 4.0
        }
    );

    let strukt = r#"[paragraph]
        padding = { top = 1.0, right = 2.0, bottom = 3.0, left = 4.0 }"#;
    let s = load_config_strict(ConfigSource::Embedded(strukt), None).unwrap();
    assert_eq!(
        s.paragraph.padding,
        Sides {
            top: 1.0,
            right: 2.0,
            bottom: 3.0,
            left: 4.0
        }
    );
}

#[test]
fn page_size_accepts_named_and_custom() {
    let named = r#"[page]
        size = "Letter""#;
    let s = load_config_strict(ConfigSource::Embedded(named), None).unwrap();
    assert_eq!(s.page.size, PageSize::Letter);

    let custom = r#"[page]
        size = { width_mm = 100.0, height_mm = 150.0 }"#;
    let s = load_config_strict(ConfigSource::Embedded(custom), None).unwrap();
    assert_eq!(
        s.page.size,
        PageSize::Custom {
            width_mm: 100.0,
            height_mm: 150.0
        }
    );
}

#[test]
fn font_weight_accepts_string_and_numeric() {
    let bold = r#"[paragraph]
        font_weight = "bold""#;
    let s = load_config_strict(ConfigSource::Embedded(bold), None).unwrap();
    assert_eq!(s.paragraph.font_weight, FontWeight::Bold);

    let numeric = r#"[paragraph]
        font_weight = 700"#;
    let s = load_config_strict(ConfigSource::Embedded(numeric), None).unwrap();
    assert_eq!(s.paragraph.font_weight, FontWeight::Numeric(700));
    assert!(s.paragraph.is_bold(), "700 must count as bold");

    let normal = r#"[paragraph]
        font_weight = 400"#;
    let s = load_config_strict(ConfigSource::Embedded(normal), None).unwrap();
    assert!(!s.paragraph.is_bold(), "400 must not count as bold");
}

#[test]
fn named_weight_aliases_resolve_and_round_trip() {
    for (name, expected) in [
        ("hairline", 100),
        ("ultralight", 200),
        ("extralight", 200),
        ("ultra-light", 200),
        ("regular", 400),
        ("semi-bold", 600),
        ("demibold", 600),
        ("demi-bold", 600),
        ("extrabold", 800),
        ("ultra-bold", 800),
        ("ultrabold", 800),
        ("heavy", 900),
    ] {
        let cfg = format!("[paragraph]\nfont_weight = \"{name}\"");
        let style = load_config_strict(ConfigSource::Embedded(&cfg), None).unwrap();
        assert_eq!(style.paragraph.font_weight.numeric(), expected, "{name}");
        let weight =
            std::collections::BTreeMap::from([("font_weight", style.paragraph.font_weight)]);
        let serialized = format!("[paragraph]\n{}", toml::to_string(&weight).unwrap());
        let round_trip: ResolvedStyle =
            load_config_strict(ConfigSource::Embedded(&serialized), None).unwrap();
        assert_eq!(round_trip.paragraph.font_weight.numeric(), expected);
    }
}

#[test]
fn invalid_font_weights_are_rejected() {
    for value in ["99", "901", "-1", "400.5", "\"lighter\""] {
        let cfg = format!("[paragraph]\nfont_weight = {value}");
        assert!(
            load_config_strict(ConfigSource::Embedded(&cfg), None).is_err(),
            "{value}"
        );
    }
}

#[test]
fn inherits_resolves_recursively() {
    // `github` inherits from `default`; check that fields not set in
    // github.toml (e.g. h6) come through from default.toml.
    let cfg = load_theme_preset("github").unwrap();
    let resolved = resolve(cfg, None).unwrap();
    // GitHub theme sets h6 to 10.5pt; default would have set 8.0pt.
    // Confirms inheritance respected the override.
    assert_eq!(resolved.headings[5].font_size_pt, 10.5);
}

#[test]
fn user_config_overrides_preset_field_by_field() {
    let user = r#"theme = "github"
        [paragraph]
        font_size_pt = 13.0"#;
    let s = load_config_strict(ConfigSource::Embedded(user), None).unwrap();
    // The github preset sets paragraph 10pt; user overrides to 13.
    assert_eq!(s.paragraph.font_size_pt, 13.0);
    // But unrelated github fields stick: h1 still 22pt.
    assert_eq!(s.headings[0].font_size_pt, 22.0);
}

#[test]
fn theme_override_arg_beats_user_theme_field() {
    let user = r#"theme = "default""#;
    let s = load_config_strict(ConfigSource::Embedded(user), Some("compact")).unwrap();
    // Compact theme: paragraph 9pt, not default's 8pt.
    assert_eq!(s.paragraph.font_size_pt, 9.0);
}

#[test]
fn defaults_block_cascades_into_unset_block_fields() {
    let user = r#"
        [defaults]
        font_family = "Times"
        [paragraph]
        font_size_pt = 12.0
    "#;
    let s = load_config_strict(ConfigSource::Embedded(user), None).unwrap();
    assert_eq!(s.paragraph.font_family.as_deref(), Some("Times"));
    assert_eq!(s.paragraph.font_size_pt, 12.0);
}

#[test]
fn unknown_field_raises_typed_error() {
    let err = load_config_strict(
        ConfigSource::Embedded(
            r##"[paragraph]
            texcolor = "#000000""##,
        ),
        None,
    );
    assert!(matches!(err, Err(ResolveError::BadToml { .. })));
}

#[test]
fn unknown_theme_raises_typed_error() {
    let err = load_config_strict(ConfigSource::Default, Some("notarealtheme"));
    match err {
        Err(ResolveError::UnknownTheme { name, .. }) => assert_eq!(name, "notarealtheme"),
        other => panic!("expected UnknownTheme, got {:?}", other),
    }
}

#[test]
fn merge_documents_overlay_wins_on_some_for_block_fields() {
    let base: DocumentConfig = toml::from_str(
        r#"
        [paragraph]
        font_size_pt = 8.0
        font_weight = "normal"
    "#,
    )
    .unwrap();
    let overlay: DocumentConfig = toml::from_str(
        r#"
        [paragraph]
        font_size_pt = 12.0
    "#,
    )
    .unwrap();
    let merged = merge_documents(base, overlay);
    let p = merged.paragraph.unwrap();
    assert_eq!(p.font_size_pt, Some(12.0));
    // font_weight survives because overlay didn't touch it.
    assert_eq!(p.font_weight, Some(FontWeight::Normal));
}

#[test]
fn text_align_and_font_style_round_trip() {
    let cfg = r#"[paragraph]
        text_align = "justify"
        font_style = "italic""#;
    let s = load_config_strict(ConfigSource::Embedded(cfg), None).unwrap();
    assert_eq!(s.paragraph.text_align, TextAlignment::Justify);
    assert_eq!(s.paragraph.font_style, FontStyleVariant::Italic);
    assert!(s.paragraph.is_italic());
}

/// Renderer-shape snapshot of a resolved style. `ResolvedStyle`
/// serializes every field it holds, so two equal snapshots mean the
/// renderer sees the same style.
fn snapshot(style: &ResolvedStyle) -> String {
    toml::to_string(style).expect("serialize resolved style")
}

/// Print `style` the way `--print-effective-config` does, load the text
/// back as a config file (resolved against `theme`), and require the
/// same style.
fn assert_round_trips(style: &ResolvedStyle, theme: Option<&str>, what: &str) {
    let printed = style.to_config_toml().expect("serialize effective config");
    let reloaded = load_config_strict(ConfigSource::Embedded(&printed), theme)
        .unwrap_or_else(|e| panic!("{what}: printed config failed to load: {e}\n{printed}"));
    assert_eq!(
        snapshot(style),
        snapshot(&reloaded),
        "{what}: printed config resolved to a different style"
    );
    assert_eq!(
        printed,
        reloaded.to_config_toml().unwrap(),
        "{what}: printing the reloaded style changed the output"
    );
}

#[test]
fn print_effective_config_round_trips_every_theme() {
    // Issue #128: the printed config used the renderer's shape
    // (`[[headings]]`, `[admonition.note.block]`, top-level
    // `fallback_fonts`) and failed to load with `unknown field`.
    for name in available_theme_names() {
        let style = load_config_strict(ConfigSource::Default, Some(name)).unwrap();
        // Loaded on its own (as `-c printed.toml`), the file resolves
        // over `default`; with `--theme` it resolves over that preset.
        // Both must reproduce the style exactly.
        assert_round_trips(&style, None, name);
        assert_round_trips(&style, Some(name), name);
    }
}

#[test]
fn print_effective_config_round_trips_every_section() {
    // Exercise the optional sections the bundled presets leave unset.
    let cfg = r##"
        theme = "github"
        [page]
        size = { width_mm = 200.0, height_mm = 250.0 }
        orientation = "landscape"
        margins = [10.0, 15.0]
        columns = 2
        [defaults]
        fallback_fonts = ["Noto Sans", "Noto Color Emoji"]
        [headings.h2]
        font_weight = 600
        border = { all = { width_pt = 1.0, color = "#112233", style = "dashed" } }
        [admonition]
        background_color = "#FAFAFA"
        [admonition.tip]
        label = "HINT"
        [list.common]
        bullet = "-"
        [table]
        alternating_row_background = "#EEEEEE"
        [metadata]
        title = "T"
        keywords = ["a", "b"]
        language = "en"
        [header]
        left = "{title}"
        show_on_first_page = false
        [footer]
        center = "{page} / {total_pages}"
        [title_page]
        title = "Cover"
        subtitle = "Sub"
        [toc]
        enabled = true
        max_depth = 2
        [security]
        image_root = "assets"
        allow_remote_images = false
    "##;
    let style = load_config_strict(ConfigSource::Embedded(cfg), None).unwrap();
    assert!(style.header.is_some() && style.footer.is_some());
    assert!(style.title_page.is_some() && style.toc.is_some());
    assert_round_trips(&style, None, "every section");
    assert_round_trips(&style, Some("minimal"), "every section over minimal");
}

#[test]
fn print_effective_config_round_trips_reference_config() {
    const REFERENCE: &str = include_str!("../docs/config.toml");
    let style = load_config_strict(ConfigSource::Embedded(REFERENCE), None).unwrap();
    assert_round_trips(&style, None, "docs/config.toml");
}

#[test]
fn print_effective_config_keeps_a_disabled_toc_disabled() {
    // A preset or earlier layer that enables the TOC must not switch it
    // back on when the printed config is layered over it.
    let style = ResolvedStyle::default();
    assert!(style.toc.is_none());
    let printed = style.to_config_toml().unwrap();
    let reloaded = load_config_strict(ConfigSource::Embedded(&printed), None).unwrap();
    assert!(reloaded.toc.is_none());
    let over_enabled = markdown2pdf::config::load_config_strict_with_overrides(
        ConfigSource::Embedded("[toc]\nenabled = true\n"),
        None,
        Some(&printed),
    )
    .unwrap();
    assert!(over_enabled.toc.is_none());
}

#[test]
fn print_effective_config_refuses_a_style_it_cannot_reproduce() {
    // `default` gives code_block a background. A library caller that
    // clears it can't express that in TOML, so exporting must fail
    // rather than print a file that brings the background back.
    let mut style = ResolvedStyle::default();
    assert!(style.code_block.background_color.is_some());
    style.code_block.background_color = None;
    let err = style.to_config_toml().unwrap_err().to_string();
    assert!(
        err.contains("code_block.background_color") && err.contains("unset"),
        "error should name the field and the cause: {err}"
    );
}

#[test]
fn print_effective_config_names_a_value_loading_would_clamp() {
    // A library caller can set a font size that loading clamps (0 ->
    // 1pt). The error must say the value changes, not that it's unset.
    let mut style = ResolvedStyle::default();
    style.paragraph.font_size_pt = 0.0;
    let err = style.to_config_toml().unwrap_err().to_string();
    assert!(err.contains("paragraph.font_size_pt"), "{err}");
    assert!(err.contains("clamped") && !err.contains("unset"), "{err}");
}

#[cfg(unix)]
#[test]
fn print_effective_config_refuses_a_non_utf8_image_root() {
    use std::os::unix::ffi::OsStrExt;
    let mut style = ResolvedStyle::default();
    style.security.image_root = Some(std::path::PathBuf::from(std::ffi::OsStr::from_bytes(
        b"/srv/img-\xff",
    )));
    let err = style.to_config_toml().unwrap_err().to_string();
    assert!(err.contains("image_root"), "unexpected error: {err}");
}

#[test]
fn print_effective_config_round_trips_nan() {
    // Unclamped fields accept `nan`; the round-trip check must not trip
    // over NaN != NaN.
    let style = load_config_strict(
        ConfigSource::Embedded("[image]\nmax_width_pct = nan\n"),
        None,
    )
    .unwrap();
    assert!(style.image.max_width_pct.is_nan());
    let printed = style.to_config_toml().expect("nan exports");
    let reloaded = load_config_strict(ConfigSource::Embedded(&printed), None).unwrap();
    assert!(reloaded.image.max_width_pct.is_nan());
}

#[test]
fn print_effective_config_cli_output_loads_back() {
    // End to end through the binary: print, load the file with `-c`,
    // print again, and render a document with it.
    let dir = std::env::temp_dir().join(format!(
        "markdown2pdf-effective-config-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let run = |args: &[&std::ffi::OsStr]| {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_markdown2pdf"))
            .current_dir(&dir)
            .args(args)
            .output()
            .expect("markdown2pdf runs");
        assert!(
            out.status.success(),
            "markdown2pdf {:?} failed: {}",
            args,
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    let empty = dir.join("empty.toml");
    std::fs::write(&empty, "").unwrap();
    let printed_path = dir.join("printed.toml");
    for theme in available_theme_names() {
        let printed = run(&[
            "-c".as_ref(),
            empty.as_os_str(),
            "--theme".as_ref(),
            theme.as_ref(),
            "--print-effective-config".as_ref(),
        ]);
        std::fs::write(&printed_path, &printed).unwrap();
        let reprinted = run(&[
            "-c".as_ref(),
            printed_path.as_os_str(),
            "--print-effective-config".as_ref(),
        ]);
        assert_eq!(printed, reprinted, "{theme}: reprinted config differs");
    }
    let pdf = dir.join("out.pdf");
    run(&[
        "-c".as_ref(),
        printed_path.as_os_str(),
        "-s".as_ref(),
        "# Title\n\n!!! note\n    body\n\n- item\n".as_ref(),
        "-o".as_ref(),
        pdf.as_os_str(),
    ]);
    assert!(std::fs::read(&pdf).unwrap().starts_with(b"%PDF"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn maintained_reference_config_parses() {
    // `docs/config.toml` is the maintained, human-facing reference config
    // (linked from the crate-level rustdoc and README). Pin it against
    // `deny_unknown_fields` so it can never silently rot.
    const REFERENCE: &str = include_str!("../docs/config.toml");
    let result = load_config_strict(ConfigSource::Embedded(REFERENCE), None);
    assert!(
        result.is_ok(),
        "docs/config.toml failed to parse: {:?}",
        result.err()
    );
}

/// Pull every ```toml fenced block out of a `//!` doc-comment source
/// file, stripping the `//! ` (or bare `//!` for blank lines) prefix
/// from each line so the result is plain TOML text.
fn extract_toml_fences(source: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    for piece in source.split("```toml").skip(1) {
        let Some(end) = piece.find("```") else {
            continue;
        };
        let fenced = &piece[..end];
        let mut toml_text = String::new();
        for line in fenced.lines() {
            let stripped = line
                .strip_prefix("//! ")
                .or_else(|| line.strip_prefix("//!"))
                .unwrap_or(line);
            toml_text.push_str(stripped);
            toml_text.push('\n');
        }
        blocks.push(toml_text);
    }
    blocks
}

#[test]
fn rustdoc_crate_level_examples_parse() {
    // Extract directly from the real source rather than a hand-typed
    // copy, so this test guards the TOML that actually ships on
    // docs.rs — a bad key introduced into the crate-level `//!` docs
    // fails here, against the same `deny_unknown_fields` schema.
    const SOURCE: &str = include_str!("../src/lib/lib.rs");
    let blocks = extract_toml_fences(SOURCE);
    assert!(
        !blocks.is_empty(),
        "found no ```toml fenced blocks in src/lib/lib.rs; \
         did the crate-level doc examples move, get renamed, or get removed? \
         this test only guards docs that still exist"
    );
    for block in &blocks {
        let result = load_config_strict(ConfigSource::Embedded(block), None);
        assert!(
            result.is_ok(),
            "a ```toml example in the crate-level rustdoc (src/lib/lib.rs) failed to parse: {:?}\n---\n{}",
            result.err(),
            block
        );
    }
}

#[test]
fn math_block_round_trips_and_defaults() {
    // Explicit overrides land on `style.math`.
    let cfg = r##"[math]
        align = "left"
        scale = 1.5
        color = "#1133CC"
        margin_before_pt = 14
        margin_after_pt = 6"##;
    let s = load_config_strict(ConfigSource::Embedded(cfg), None).unwrap();
    assert_eq!(s.math.align, TextAlignment::Left);
    assert_eq!(s.math.scale, 1.5);
    assert_eq!(s.math.color, Color::rgb(0x11, 0x33, 0xCC));
    assert_eq!(s.math.margin_before_pt, 14.0);
    assert_eq!(s.math.margin_after_pt, 6.0);

    // With no `[math]`, display math centers, scales 1.08, and
    // inherits the paragraph ink + spacing.
    let d = load_config_strict(ConfigSource::Embedded(""), None).unwrap();
    assert_eq!(d.math.align, TextAlignment::Center);
    assert_eq!(d.math.scale, 1.08);
    assert_eq!(d.math.color, d.paragraph.text_color);
    assert_eq!(d.math.margin_before_pt, d.paragraph.margin_before_pt);
}

#[test]
fn security_block_round_trips_and_defaults() {
    // Explicit overrides land on `style.security`.
    let cfg = r#"[security]
        image_root = "/srv/uploads"
        allow_absolute_image_paths = false
        allow_remote_images = false"#;
    let s = load_config_strict(ConfigSource::Embedded(cfg), None).unwrap();
    assert_eq!(
        s.security.image_root.as_deref(),
        Some(std::path::Path::new("/srv/uploads"))
    );
    assert!(!s.security.allow_absolute_image_paths);
    assert!(!s.security.allow_remote_images);

    // With no `[security]` block at all, the defaults must preserve
    // the historical, unconfined behavior: no root, absolute paths
    // allowed, remote images allowed. This is the backward-
    // compatibility contract the whole plan hinges on.
    let d = load_config_strict(ConfigSource::Embedded(""), None).unwrap();
    assert_eq!(d.security.image_root, None);
    assert!(d.security.allow_absolute_image_paths);
    assert!(d.security.allow_remote_images);
}

#[test]
fn security_merge_overlay_wins_on_some() {
    let base: DocumentConfig = toml::from_str(
        r#"
        [security]
        image_root = "/base/root"
        allow_remote_images = false
    "#,
    )
    .unwrap();
    let overlay: DocumentConfig = toml::from_str(
        r#"
        [security]
        allow_remote_images = true
    "#,
    )
    .unwrap();
    let merged = merge_documents(base, overlay);
    let security = merged.security.unwrap();
    // Overlay didn't set image_root, so base's value survives.
    assert_eq!(security.image_root.as_deref(), Some("/base/root"));
    // Overlay's allow_remote_images wins.
    assert_eq!(security.allow_remote_images, Some(true));
}
