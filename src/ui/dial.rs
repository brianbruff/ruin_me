//! The dial: the frequency tuned, and the mode and filter it's heard with.

use super::{dotted, find, write};
use ruin::{Document, NodeId};

/// The mode keys: each one's mode, and the filter that comes with it, in hertz.
const MODES: [(&str, &str, &str); 5] = [
    ("key-lsb", "lsb", "2700"),
    ("key-usb", "usb", "2700"),
    ("key-cw", "cw", "500"),
    ("key-am", "am", "6000"),
    ("key-digu", "digu", "3000"),
];

pub struct Dial {
    tuned: NodeId,
    keys: Vec<NodeId>,
    /// Hidden: the keys show it, and it's what is read and saved.
    mode: NodeId,
    filter: NodeId,
}

impl Dial {
    pub fn find(doc: &Document) -> Result<Dial, String> {
        Ok(Dial {
            tuned: find(doc, "tuned")?,
            keys: MODES.iter().map(|m| find(doc, m.0)).collect::<Result<_, _>>()?,
            mode: find(doc, "mode")?,
            filter: find(doc, "filter")?,
        })
    }

    pub fn draw(&self, doc: &mut Document, tuned: f64) {
        write(doc, self.tuned, &dotted(tuned));
    }

    pub fn set(&self, doc: &mut Document, mode: &str, filter: &str) {
        doc.set_value(self.mode, mode);
        doc.set_value(self.filter, filter);
    }

    /// Sets the mode of the key `node`, if it's one.
    pub fn press(&self, doc: &mut Document, node: NodeId) -> bool {
        let Some(key) = self.keys.iter().position(|&key| key == node) else { return false };
        let (_, mode, filter) = MODES[key];
        self.set(doc, mode, filter);
        true
    }

    /// Lights the key of the mode that's set.
    pub fn light(&self, doc: &mut Document) {
        let set = doc.value(self.mode).unwrap_or_default().to_string();
        for (&key, (_, mode, _)) in self.keys.iter().zip(MODES) {
            doc.set_attr(key, "aria-pressed", Some(if mode == set { "true" } else { "false" }));
        }
    }
}
