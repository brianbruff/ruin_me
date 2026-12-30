//! The scope: the panadapter and the waterfall, the frequencies between them, and a cursor over them both.

use super::{dotted, fill, find, inside, labels, place, rect, write};
use ruin::{Document, NodeId, User};
use sdr_engine::View;

pub struct Scope {
    pub node: NodeId,
    ticks: Vec<NodeId>,
    cursor: NodeId,
    cursor_text: NodeId,
}

impl Scope {
    pub fn find(doc: &mut Document) -> Result<Scope, String> {
        Ok(Scope {
            node: find(doc, "scope")?,
            ticks: labels(doc, "axis", "tick", 12)?,
            cursor: find(doc, "cursor")?,
            cursor_text: find(doc, "cursor-text")?,
        })
    }

    pub fn width(&self, doc: &Document) -> f32 {
        rect(doc, self.node).w
    }

    /// How far across the page's `x` is, from 0 to 1.
    pub fn across(&self, doc: &Document, x: f32) -> f64 {
        let scope = rect(doc, self.node);
        f64::from((x - scope.x) / scope.w).clamp(0.0, 1.0)
    }

    /// The frequencies there's room to label.
    pub fn ticks(&self, doc: &Document, view: View) -> Vec<f64> {
        view.ticks(f64::from(self.width(doc) / 75.0).min(10.0)).collect()
    }

    pub fn draw(&self, doc: &mut Document, view: View) {
        let ticks = self.ticks(doc, view);
        fill(doc, &self.ticks, ticks, |doc, label, freq| {
            write(doc, label, &format!("{:.1}", freq / 1e3));
            place(doc, label, &[("left", view.x(freq))]);
        });
    }

    /// Where the pointer is on the page, while it's over the scope.
    pub fn pointer(&self, doc: &Document) -> Option<(f32, f32)> {
        let pointer = doc.pointer(User::FIRST)?;
        inside(rect(doc, self.node), pointer.x, pointer.y).then_some((pointer.x, pointer.y))
    }

    /// Puts the cursor at the page's `x`, with the frequency there and `reading`, or takes it away.
    pub fn point(&self, doc: &mut Document, view: View, at: Option<(f32, String)>) {
        doc.set_class(self.cursor, "off", at.is_none());
        let Some((x, reading)) = at else { return };
        let across = self.across(doc, x);
        place(doc, self.cursor, &[("left", across)]);
        doc.set_class(self.cursor, "flip", across > 0.8);
        write(doc, self.cursor_text, format!("{}   {reading}", dotted(view.freq(across))).trim_end());
    }
}
