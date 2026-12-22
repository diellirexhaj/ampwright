//! The pickups of a guitar side by side, to see at a glance which of them are on.

use crate::Window;
use crate::theme::{self, SHEET_QUIET};
use ampwright_engine::model::{Pickup, PickupPosition};
use ampwright_session::Guitar;
use egui::{Align2, Color32, Mesh, Rect, Sense, Shape, Ui, pos2, vec2};

const PLACES: [PickupPosition; 3] = [
    PickupPosition::Neck,
    PickupPosition::Middle,
    PickupPosition::Bridge,
];
const LABEL: f32 = 20.0;

/// Whether a selector position uses the pickup in this place.
fn uses(position: PickupPosition, place: PickupPosition) -> bool {
    use PickupPosition::*;
    match position {
        NeckMiddle => matches!(place, Neck | Middle),
        MiddleBridge => matches!(place, Middle | Bridge),
        Both => matches!(place, Neck | Bridge),
        single => single == place,
    }
}

/// What sits in each place of the guitar. One pickup can have several voices, such as a
/// humbucker that can be split; then it is the one that has been chosen.
fn seats(guitar: &Guitar, chosen: Option<Pickup>) -> Vec<(PickupPosition, Pickup)> {
    let voices = || guitar.voices.iter().map(|v| v.pickup());
    let seat = |place| {
        chosen
            .filter(|p| p.position == place)
            .or_else(|| voices().find(|p| p.position == place))
            .or_else(|| voices().find(|p| uses(p.position, place)))
            .map(|p| (place, p))
    };
    PLACES.into_iter().filter_map(seat).collect()
}

impl Window {
    /// Shows all pickups, with those of one voice lit, or all of them for `None`.
    pub(crate) fn pickups(&mut self, ui: &mut Ui, guitar: &Guitar, voice: Option<usize>) {
        let chosen = voice.and_then(|i| guitar.voices.get(i)).map(|v| v.pickup());
        let seats = seats(guitar, chosen);
        let picture = |p: Pickup| format!("pickup/{}", p.kind.id());
        let known = |p: &Pickup| self.assets.manifest.object(&picture(*p)).is_some();
        if !seats.iter().all(|s| known(&s.1)) {
            return;
        }
        let width = (ui.available_width() / 3.0).min(167.0);
        let height = width * 188.0 / 334.0;
        let size = vec2(width * seats.len() as f32, height + LABEL);
        let (row, _) = ui.allocate_exact_size(size, Sense::hover());
        for (i, (place, pickup)) in seats.into_iter().enumerate() {
            let cell =
                Rect::from_min_size(row.min + vec2(i as f32 * width, 0.0), vec2(width, height));
            let lit = chosen.is_none_or(|c| uses(c.position, place));
            let Some(object) = self.assets.manifest.object(&picture(pickup)) else {
                continue;
            };
            // The picture has its margin on the right, for the shadow.
            let body = object.body.map(|x| x * width / object.size[0]);
            let file = object.room.clone();
            if let Some(texture) = self.assets.picture(&file) {
                let mut mesh = Mesh::with_texture(texture.id());
                let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                let tint = Color32::WHITE.gamma_multiply(if lit { 1.0 } else { 0.28 });
                mesh.add_rect_with_uv(cell, uv, tint);
                ui.painter().add(Shape::mesh(mesh));
            }
            ui.painter().text(
                pos2(
                    cell.left() + body[0] + body[2] / 2.0,
                    cell.bottom() + LABEL / 2.0,
                ),
                Align2::CENTER_CENTER,
                place.label(),
                theme::text(12.5),
                SHEET_QUIET,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ampwright_engine::model::PickupType;
    use ampwright_session::Layout;

    #[test]
    fn every_layout_has_its_pickups_in_place() {
        for layout in Layout::ALL {
            let guitar = Guitar::new("Test", layout);
            let count = seats(&guitar, None).len();
            assert!((1..=3).contains(&count), "{layout:?}: {count}");
        }
        let guitar = Guitar::new("Test", Layout::ThreeSingles);
        assert_eq!(seats(&guitar, None).len(), 3);
    }

    #[test]
    fn a_split_humbucker_is_shown_split() {
        let guitar = Guitar::new("Test", Layout::HumbuckersWithSplit);
        let split = Pickup::new(PickupType::SplitCoil, PickupPosition::Bridge);
        let bridge = |chosen| seats(&guitar, chosen).last().unwrap().1.kind;
        assert_eq!(bridge(Some(split)), PickupType::SplitCoil);
        assert_eq!(bridge(None), PickupType::Humbucker);
    }
}
