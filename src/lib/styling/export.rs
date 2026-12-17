//! `ResolvedStyle` → `DocumentConfig`: the inverse of the lowering in
//! `super::merge`, used by `--print-effective-config`.
//!
//! `ResolvedStyle` is shaped for the renderer (`headings` is an array,
//! list flavors are flat, admonition and list blocks are nested under
//! `block`), so serializing it directly yields TOML the config parser
//! rejects. This module rebuilds the user-facing schema instead, with
//! every concrete value written out, so the printed config loads back
//! to the same style.
//!
//! Fields the resolved style leaves unset (`None`) are omitted: TOML
//! can't express "unset", and an omitted field inherits from the preset
//! the file is resolved against. Every bundled theme inherits from
//! `default`, so a style resolved from them leaves unset only what
//! `default` leaves unset, and the file reproduces it when loaded on its
//! own (`-c file`). Layered under a different `--theme`, that theme
//! fills the unset fields, like any other partial config. A style that
//! can't be reproduced over `default` (a library caller cleared a value
//! the preset sets, or `image_root` isn't UTF-8) is an error rather than
//! a file that silently resolves to something else.

use super::resolved::{
    ResolvedAdmonition, ResolvedAdmonitionKind, ResolvedBlock, ResolvedBorder, ResolvedBorderSide,
    ResolvedInline, ResolvedList, ResolvedPageFurniture, ResolvedStyle,
};
use super::schema::*;

type ExportError = toml::ser::Error;

fn export_error(msg: String) -> ExportError {
    <ExportError as serde::ser::Error>::custom(msg)
}

impl ResolvedStyle {
    /// Serialize the style as a config file that `-c` / `ConfigSource`
    /// accepts and that resolves back to this style over the bundled
    /// `default` theme. This is what `--print-effective-config` prints.
    ///
    /// Every field the style sets is written out. Fails when the file
    /// would resolve to a different style: a field is unset here but set
    /// by the `default` theme (TOML can't express "unset"), a value is
    /// outside the range loading accepts and would be clamped, or
    /// `security.image_root` is not valid UTF-8.
    pub fn to_config_toml(&self) -> Result<String, ExportError> {
        let text = toml::to_string_pretty(&self.to_document_config()?)?;
        let reloaded: DocumentConfig = toml::from_str(&text)
            .map_err(|e| export_error(format!("exported config does not parse back: {}", e)))?;
        let reloaded = super::merge::resolve(reloaded, None)
            .map_err(|e| export_error(format!("exported config does not resolve back: {}", e)))?;
        let (expected, actual) = (
            toml::Value::try_from(self)?,
            toml::Value::try_from(&reloaded)?,
        );
        if let Some((path, cause)) = first_difference(&expected, &actual, String::new()) {
            let cause = match cause {
                Mismatch::Unset => "it is unset here, but the default theme sets it",
                Mismatch::Value => "loading changes its value (out-of-range values are clamped)",
            };
            return Err(export_error(format!(
                "style can't be written as a config file: `{}` would not load back, \
                 because {}",
                path, cause
            )));
        }
        Ok(text)
    }

    /// Rebuild the user-facing [`DocumentConfig`] for this style. `theme`
    /// is left unset.
    fn to_document_config(&self) -> Result<DocumentConfig, ExportError> {
        let image_root = match &self.security.image_root {
            Some(p) => Some(
                p.to_str()
                    .ok_or_else(|| {
                        export_error(format!(
                            "security.image_root `{}` is not valid UTF-8",
                            p.display()
                        ))
                    })?
                    .to_string(),
            ),
            None => None,
        };
        let [h1, h2, h3, h4, h5, h6] = &self.headings;
        Ok(DocumentConfig {
            theme: None,
            inherits: None,
            page: Some(PageConfig {
                size: Some(self.page.size),
                orientation: Some(self.page.orientation),
                margins: Some(self.page.margins_mm),
                columns: Some(self.page.columns),
                column_gap_mm: Some(self.page.column_gap_mm),
            }),
            // Only `fallback_fonts` is read from `[defaults]` once every
            // block below carries its own values.
            defaults: Some(BlockConfig {
                fallback_fonts: Some(self.fallback_fonts.clone()),
                ..BlockConfig::default()
            }),
            headings: Some(HeadingsConfig {
                h1: Some(block(h1)),
                h2: Some(block(h2)),
                h3: Some(block(h3)),
                h4: Some(block(h4)),
                h5: Some(block(h5)),
                h6: Some(block(h6)),
            }),
            paragraph: Some(block(&self.paragraph)),
            code_block: Some(block(&self.code_block)),
            code_inline: Some(inline(&self.code_inline)),
            blockquote: Some(block(&self.blockquote)),
            admonition: Some(admonition(&self.admonition)),
            list: Some(ListsConfig {
                ordered: Some(list(&self.list_ordered)),
                unordered: Some(list(&self.list_unordered)),
                task: Some(list(&self.list_task)),
                common: None,
            }),
            table: Some(TableConfig {
                header: Some(block(&self.table.header)),
                cell: Some(block(&self.table.cell)),
                border: border(&self.table.border),
                alternating_row_background: self.table.alternating_row_background,
                cell_padding: Some(self.table.cell_padding),
                row_gap_pt: Some(self.table.row_gap_pt),
                margin_before_pt: Some(self.table.margin_before_pt),
                margin_after_pt: Some(self.table.margin_after_pt),
            }),
            image: Some(ImageConfig {
                max_width_pct: Some(self.image.max_width_pct),
                align: Some(self.image.align),
                caption: Some(block(&self.image.caption)),
                margin_before_pt: Some(self.image.margin_before_pt),
                margin_after_pt: Some(self.image.margin_after_pt),
            }),
            link: Some(inline(&self.link)),
            mark: Some(inline(&self.mark)),
            horizontal_rule: Some(RuleConfig {
                color: Some(self.horizontal_rule.color),
                thickness_pt: Some(self.horizontal_rule.thickness_pt),
                style: Some(self.horizontal_rule.style),
                width_pct: Some(self.horizontal_rule.width_pct),
                margin_before_pt: Some(self.horizontal_rule.margin_before_pt),
                margin_after_pt: Some(self.horizontal_rule.margin_after_pt),
            }),
            math: Some(MathConfig {
                align: Some(self.math.align),
                scale: Some(self.math.scale),
                color: Some(self.math.color),
                margin_before_pt: Some(self.math.margin_before_pt),
                margin_after_pt: Some(self.math.margin_after_pt),
            }),
            metadata: Some(MetadataConfig {
                title: self.metadata.title.clone(),
                author: self.metadata.author.clone(),
                subject: self.metadata.subject.clone(),
                keywords: Some(self.metadata.keywords.clone()),
                creator: self.metadata.creator.clone(),
                language: self.metadata.language.clone(),
            }),
            header: self.header.as_ref().map(furniture),
            footer: self.footer.as_ref().map(furniture),
            title_page: self.title_page.as_ref().map(|t| TitlePageConfig {
                title: Some(t.title.clone()),
                subtitle: t.subtitle.clone(),
                author: t.author.clone(),
                date: t.date.clone(),
                cover_image_path: t.cover_image_path.clone(),
                style: Some(block(&t.style)),
            }),
            // A disabled TOC resolves to `None`; say so explicitly so a
            // preset that enables it can't switch it back on.
            toc: Some(match &self.toc {
                Some(t) => TocConfig {
                    enabled: Some(true),
                    title: Some(t.title.clone()),
                    max_depth: Some(t.max_depth),
                    style: Some(block(&t.style)),
                },
                None => TocConfig {
                    enabled: Some(false),
                    ..TocConfig::default()
                },
            }),
            security: Some(SecurityConfig {
                image_root,
                allow_absolute_image_paths: Some(self.security.allow_absolute_image_paths),
                allow_remote_images: Some(self.security.allow_remote_images),
            }),
        })
    }
}

/// Why a field of the exported style would not load back.
enum Mismatch {
    /// Missing from the style, but present once reloaded.
    Unset,
    /// Present on both sides with different values.
    Value,
}

/// Dotted path of the first value that differs between the exported
/// style `a` and its reload `b`, with the cause, or `None` when they
/// match. NaN equals NaN here: a config can set a field to `nan`, and it
/// survives the round trip unchanged.
fn first_difference(a: &toml::Value, b: &toml::Value, path: String) -> Option<(String, Mismatch)> {
    use toml::Value;
    let join = |key: &str| {
        if path.is_empty() {
            key.to_string()
        } else {
            format!("{}.{}", path, key)
        }
    };
    match (a, b) {
        (Value::Float(x), Value::Float(y)) if x == y || (x.is_nan() && y.is_nan()) => None,
        (Value::Table(x), Value::Table(y)) => x
            .keys()
            .chain(y.keys().filter(|k| !x.contains_key(*k)))
            .find_map(|k| match (x.get(k), y.get(k)) {
                (Some(va), Some(vb)) => first_difference(va, vb, join(k)),
                (None, _) => Some((join(k), Mismatch::Unset)),
                _ => Some((join(k), Mismatch::Value)),
            }),
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => x
            .iter()
            .zip(y)
            .enumerate()
            .find_map(|(i, (va, vb))| first_difference(va, vb, format!("{}[{}]", path, i))),
        _ if a == b => None,
        _ => Some((path, Mismatch::Value)),
    }
}

fn block(b: &ResolvedBlock) -> BlockConfig {
    BlockConfig {
        font_family: b.font_family.clone(),
        font_size_pt: Some(b.font_size_pt),
        font_weight: Some(b.font_weight),
        font_style: Some(b.font_style),
        text_color: Some(b.text_color),
        background_color: b.background_color,
        line_height: Some(b.line_height),
        text_align: Some(b.text_align),
        border: border(&b.border),
        padding: Some(b.padding),
        margin_before_pt: Some(b.margin_before_pt),
        margin_after_pt: Some(b.margin_after_pt),
        indent_pt: Some(b.indent_pt),
        letter_spacing_pt: Some(b.letter_spacing_pt),
        strikethrough: Some(b.strikethrough),
        underline: Some(b.underline),
        small_caps: Some(b.small_caps),
        fallback_fonts: None,
    }
}

fn inline(i: &ResolvedInline) -> InlineConfig {
    InlineConfig {
        font_family: i.font_family.clone(),
        font_size_pt: Some(i.font_size_pt),
        font_weight: Some(i.font_weight),
        font_style: Some(i.font_style),
        text_color: Some(i.text_color),
        background_color: i.background_color,
        padding: Some(i.padding),
        strikethrough: Some(i.strikethrough),
        underline: Some(i.underline),
    }
}

/// `None` when no side is drawn, so borderless blocks don't print an
/// empty `[...border]` table.
fn border(b: &ResolvedBorder) -> Option<BorderConfig> {
    if b.top.is_none() && b.right.is_none() && b.bottom.is_none() && b.left.is_none() {
        return None;
    }
    Some(BorderConfig {
        all: None,
        top: b.top.map(border_side),
        right: b.right.map(border_side),
        bottom: b.bottom.map(border_side),
        left: b.left.map(border_side),
    })
}

fn border_side(s: ResolvedBorderSide) -> BorderSide {
    BorderSide {
        width_pt: s.width_pt,
        color: s.color,
        style: s.style,
    }
}

fn admonition(a: &ResolvedAdmonition) -> AdmonitionConfig {
    let kind = |k: &ResolvedAdmonitionKind| AdmonitionKindConfig {
        block: block(&k.block),
        accent_color: Some(k.accent_color),
        label: Some(k.label.clone()),
    };
    AdmonitionConfig {
        defaults: BlockConfig::default(),
        note: Some(kind(&a.note)),
        info: Some(kind(&a.info)),
        tip: Some(kind(&a.tip)),
        warning: Some(kind(&a.warning)),
        danger: Some(kind(&a.danger)),
        generic: Some(kind(&a.generic)),
    }
}

fn list(l: &ResolvedList) -> ListStyleConfig {
    ListStyleConfig {
        block: block(&l.block),
        bullet: Some(l.bullet.clone()),
        indent_per_level_pt: Some(l.indent_per_level_pt),
        item_spacing_tight_pt: Some(l.item_spacing_tight_pt),
        item_spacing_loose_pt: Some(l.item_spacing_loose_pt),
        bullet_gap_pt: Some(l.bullet_gap_pt),
    }
}

fn furniture(f: &ResolvedPageFurniture) -> PageFurnitureConfig {
    PageFurnitureConfig {
        left: f.left.clone(),
        center: f.center.clone(),
        right: f.right.clone(),
        style: Some(block(&f.style)),
        show_on_first_page: Some(f.show_on_first_page),
        gap_pt: Some(f.gap_pt),
    }
}
