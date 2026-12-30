//! The window's components. Each has its markup, its style and the code that fills it in, side by side: `meter.html`,
//! `meter.css` and `meter.rs` are the `<sdr-meter>` in `page.html`.

mod bench;
mod carbon;
mod color;
mod dial;
mod embers;
mod graph;
mod meter;
mod panadapter;
mod scope;
mod setup;
mod waterfall;

pub use bench::Bench;
pub use dial::Dial;
pub use meter::Meter;
pub use panadapter::Panadapter;
pub use scope::Scope;
pub use setup::{Settings, Setup, controls};
pub use waterfall::Waterfall;

use ruin::document::ElementDef;
use ruin::image::Image;
use ruin::{Document, NodeId, Rect};
use std::sync::Arc;

macro_rules! component {
    ($name:literal) => {
        (concat!("sdr-", $name), include_str!(concat!($name, ".html")), include_str!(concat!($name, ".css")))
    };
}

/// Each component's element, markup and style.
const COMPONENTS: [(&str, &str, &str); 7] = [
    component!("scope"),
    component!("panadapter"),
    component!("waterfall"),
    component!("meter"),
    component!("dial"),
    component!("bench"),
    component!("setup"),
];

const SHELL: &str = r#"<!doctype html><html lang="en"><title>SDR waterfall</title><body id="body"></body></html>"#;

/// Everything in the window.
pub struct Ui {
    pub scope: Scope,
    pub panadapter: Panadapter,
    pub waterfall: Waterfall,
    pub meter: Meter,
    pub dial: Dial,
    pub bench: Bench,
    pub setup: Setup,
}

impl Ui {
    /// The window's page, and its components, or what's wrong with them.
    pub fn new() -> Result<(Document, Ui), String> {
        let mut doc = Document::from_html("page", SHELL);
        doc.set_stylesheet("theme.css", include_str!("theme.css"));
        for (name, html, css) in COMPONENTS {
            // Not `ElementDef::css`, which the theme's rules would win over.
            doc.set_stylesheet(name, css);
            doc.define_element(name, ElementDef::new().template(html)).map_err(|e| e.to_string())?;
        }
        // Now that they're defined: Ruin 0.220.1 doesn't show the images of components that were in the page before.
        let body = find(&doc, "body")?;
        doc.insert_html(body, None, include_str!("page.html")).map_err(|e| e.to_string())?;
        show(&mut doc, "app://carbon", (carbon::TILE, carbon::TILE), carbon::tile());
        let ui = Ui {
            scope: Scope::find(&mut doc)?,
            panadapter: Panadapter::find(&mut doc)?,
            waterfall: Waterfall::find(&doc)?,
            meter: Meter::find(&doc)?,
            dial: Dial::find(&doc)?,
            bench: Bench::find(&doc)?,
            setup: Setup::find(&doc)?,
        };
        Ok((doc, ui))
    }
}

fn find(doc: &Document, id: &str) -> Result<NodeId, String> {
    doc.element_by_id(id).ok_or_else(|| format!("the page has no #{id}"))
}

/// Adds `count` labels to the element `parent`, for the app to show and place as it needs them.
fn labels(doc: &mut Document, parent: &str, class: &str, count: usize) -> Result<Vec<NodeId>, String> {
    let parent = find(doc, parent)?;
    let mut label = || {
        let label = doc.create_element(parent, None, "div", &[("class", &format!("{class} off"))])?;
        doc.create_text(label, None, "0")?;
        Ok(label)
    };
    (0..count).map(|_| label()).collect::<Result<_, ruin::document::EditError>>().map_err(|e| e.to_string())
}

/// Shows each of `labels` that `items` has something for, as `draw` does, and hides the rest.
fn fill<T>(
    doc: &mut Document,
    labels: &[NodeId],
    items: impl IntoIterator<Item = T>,
    draw: impl Fn(&mut Document, NodeId, T),
) {
    let mut items = items.into_iter();
    for &label in labels {
        let item = items.next();
        doc.set_class(label, "off", item.is_none());
        if let Some(item) = item {
            draw(doc, label, item);
        }
    }
}

/// Replaces the text of `node`, which has to have some in the page: `Document::set_text` adds none to an empty element.
fn write(doc: &mut Document, node: NodeId, text: &str) {
    debug_assert!(doc.tree().children(node).next().is_some(), "an element with no text to replace");
    doc.set_text(node, text);
}

/// Sets properties of `node`'s place, each as a part of the box it's in.
fn place(doc: &mut Document, node: NodeId, parts: &[(&str, f64)]) {
    let style: String = parts.iter().map(|(name, part)| format!("{name}: {:.3}%;", part * 100.0)).collect();
    doc.set_attr(node, "style", Some(&style));
}

/// Shows `pixels`, RGBA, wherever the page has the image `src`.
fn show(doc: &mut Document, src: &str, (width, height): (usize, usize), pixels: Vec<u8>) {
    let image = Image::from_rgba8(width as u32, height as u32, pixels).expect("4 bytes for each pixel");
    doc.set_image(src, Arc::new(image));
}

/// Where `node` is in the window. It's never narrower than a pixel, so that widths can be divided by.
fn rect(doc: &Document, node: NodeId) -> Rect {
    let mut rect = doc.element_rect(node).unwrap_or_default();
    rect.w = rect.w.max(1.0);
    rect
}

fn inside(rect: Rect, x: f32, y: f32) -> bool {
    (rect.x..rect.x + rect.w).contains(&x) && (rect.y..rect.y + rect.h).contains(&y)
}

/// `14074000.0` as `14.074.000`, as radios show it.
fn dotted(freq: f64) -> String {
    let hz = freq.round() as u64;
    format!("{}.{:03}.{:03}", hz / 1_000_000, hz / 1000 % 1000, hz % 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frequencies_read_as_on_a_radio() {
        assert_eq!(dotted(14_074_000.4), "14.074.000");
        assert_eq!(dotted(7_005_020.0), "7.005.020");
    }
}
