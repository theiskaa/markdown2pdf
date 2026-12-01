//! Integration tests for the renderer. Each `mod` here is a file in
//! `tests/render/`; collectively they exercise every renderer feature
//! through the public `parse_into_bytes` API.
//!
//! `tests/render.rs` is treated by Cargo as the crate root for this
//! integration-test target, so `mod foo;` would resolve relative to
//! `tests/` rather than `tests/render/`. We use `#[path = ...]` to keep
//! the test files grouped under `tests/render/`.
//!
//! Shared helper code (the `render` helper used by nearly every file)
//! lives in `tests/render/common.rs`, mirroring the lexer tests'
//! `tests/markdown/common.rs` layout.

#[path = "render/common.rs"]
mod common;

#[path = "render/fonts.rs"]
mod fonts;

#[path = "render/styling.rs"]
mod styling;

#[path = "render/golden.rs"]
mod golden;

#[path = "render/adversarial.rs"]
mod adversarial;

#[path = "render/structure.rs"]
mod structure;

#[path = "render/config_validation.rs"]
mod config_validation;

#[path = "render/whitespace.rs"]
mod whitespace;

#[path = "render/image_pipeline.rs"]
mod image_pipeline;

#[path = "render/wikilink.rs"]
mod wikilink;

#[path = "render/highlight.rs"]
mod highlight;

#[path = "render/math.rs"]
mod math;

#[path = "render/html_blocks_and_links.rs"]
mod html_blocks_and_links;

#[path = "render/admonition.rs"]
mod admonition;

#[path = "render/_showcase_inspect.rs"]
mod _showcase_inspect;

#[path = "render/_admonition_showcase.rs"]
mod _admonition_showcase;

#[path = "render/_pdf_size_audit.rs"]
mod _pdf_size_audit;

#[path = "render/config_fidelity.rs"]
mod config_fidelity;

#[path = "render/columns.rs"]
mod columns;

#[path = "render/widow_orphan.rs"]
mod widow_orphan;

#[path = "render/net_guard.rs"]
mod net_guard;

#[path = "render/justify_and_cell_breaks.rs"]
mod justify_and_cell_breaks;
