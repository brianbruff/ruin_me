//! The Setup panel: every control there is, by section.

use super::parts::{button, checkbox, control_slider, faded, legend, picker};
use super::theme::{CREAM, PLATE_DEEP, din, rgb};
use crate::app::App;
use crate::controls::{Control, Kind, SETUP};
use rune::{Align, El, ScrollSpec, col, row, text};

pub fn view(app: &App) -> El {
    let section = |&(title, controls): &(&'static str, &'static [Control])| {
        col()
            .pt(16.0)
            .pb(6.0)
            .gap(10.0)
            .child(text(title).font(din(19.0)).color(rgb(CREAM)).mb(2.0))
            .children(controls.iter().map(|control| line(app, control)))
            .children(sharing(app).filter(|_| title == "Apple Watch").into_iter().flatten())
    };
    col()
        .key("panel")
        .role("complementary")
        .label("Setup")
        .w(316.0)
        .h_full()
        .px(20.0)
        .pt(4.0)
        .pb(10.0)
        .fill(rgb(PLATE_DEEP))
        .scroll(ScrollSpec::default())
        .children(SETUP.iter().map(section))
        .child(row().py(16.0).child(button("reset", "Reset to defaults", false, App::reset)))
}

/// What to type into the watch, or why it can't connect.
fn sharing(app: &App) -> Option<Vec<El>> {
    Some(match app.feed.as_ref()? {
        Ok(feed) => {
            let code = format!("Code {:04} {:04}", feed.code / 10_000, feed.code % 10_000);
            feed.addresses.iter().map(|at| faded(at)).chain([legend(&code)]).collect()
        }
        Err(problem) => vec![faded("Couldn't start sharing:"), faded(problem)],
    })
}

fn line(app: &App, control: &'static Control) -> El {
    let Control { id, label, kind } = control;
    let named = || row().gap(8.0).items_center().child(legend(label).w(88.0));
    match *kind {
        Kind::Check(_) => checkbox(app, id, label),
        Kind::Choice(..) => named().child(picker(app, id, label).grow(1.0)),
        Kind::Slider { min, max, step, unit, .. } => {
            let value = faded(&format!("{}{unit}", app.controls.number(id))).w(66.0).align(Align::End);
            named().child(control_slider(app, id, label, (min, max, step))).child(value)
        }
    }
}
