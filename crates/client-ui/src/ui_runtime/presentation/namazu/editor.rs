//! The layout editor `/namazu` opens: drag an element to move it, its corner to resize it. The
//! button in the middle opens the module list.

use super::{
    Drag, Hit, NamazuState,
    config::{Element, Placement, SCALE_RANGE},
    labels::Labels,
    paint::{ACCENT, BORDER, DIM_TEXT, FILL, Painter, TEXT},
};

/// The toolbar's natural size.
const TOOLBAR: [f32; 2] = [236.0, 58.0];
/// The module button's natural size.
const MODULES: [f32; 2] = [124.0, 28.0];
/// Half the size of the drawn resize corner, and of the area that grabs it.
const CORNER: f32 = 3.0;
const CORNER_REACH: f32 = 9.0;
/// How near the screen's middle an element's own middle snaps to it.
const SNAP: f32 = 3.0;
/// One size button press.
const SCALE_STEP: f32 = 0.1;

fn overlaps(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

pub(super) fn contains(area: [f32; 4], point: [f32; 2]) -> bool {
    (0..2).all(|axis| point[axis] >= area[axis] && point[axis] < area[axis] + area[axis + 2])
}

/// The bottom right corner that resizes `area`.
fn corner(area: [f32; 4]) -> [f32; 2] {
    [area[0] + area[2], area[1] + area[3]]
}

fn centred(at: [f32; 2], reach: f32) -> [f32; 4] {
    [at[0] - reach, at[1] - reach, reach * 2.0, reach * 2.0]
}

/// Shares of the free height a centred box tries, in order.
const MODULE_PLACES: [f32; 5] = [0.5, 0.42, 0.58, 0.34, 0.66];
const TOOLBAR_PLACES: [f32; 6] = [0.78, 0.7, 0.22, 0.88, 0.12, 0.64];

impl NamazuState {
    /// The first of `shares` where a centred box of `size` is clear of every element and `taken`.
    fn clear_place(
        &self,
        size: [f32; 2],
        viewport: [f32; 2],
        shares: &[f32],
        taken: Option<[f32; 4]>,
    ) -> [f32; 2] {
        let free = [viewport[0] - size[0], viewport[1] - size[1]];
        let at = |share: f32| [free[0] / 2.0, free[1] * share];
        let area = |share: f32| [at(share)[0], at(share)[1], size[0], size[1]];
        let clear_of_taken = |share: f32| taken.is_none_or(|taken| !overlaps(area(share), taken));
        let clear = |share: &f32| {
            clear_of_taken(*share)
                && self
                    .areas
                    .iter()
                    .flatten()
                    .all(|element| !overlaps(area(*share), *element))
        };
        let share = shares
            .iter()
            .copied()
            .find(clear)
            .or_else(|| shares.iter().copied().find(|share| clear_of_taken(*share)))
            .unwrap_or(shares[0]);
        at(share)
    }

    /// Outlines the elements the HUD just drew and shows the toolbar.
    pub(super) fn draw_editor(
        &mut self,
        labels: &Labels,
        painter: &mut Painter<'_>,
        viewport: [f32; 2],
    ) {
        painter.place([0.0; 2], 1.0);
        for element in Element::ALL {
            let Some(area) = self.areas[element.index()] else {
                continue;
            };
            let selected = self.selected == Some(element);
            let color = if selected {
                ACCENT
            } else {
                [0xff, 0xff, 0xff, 0x90]
            };
            let [x, y, width, height] = area;
            painter.solid([x - 1.0, y - 1.0, width + 2.0, 1.0], color);
            painter.solid([x - 1.0, y + height, width + 2.0, 1.0], color);
            painter.solid([x - 1.0, y, 1.0, height], color);
            painter.solid([x + width, y, 1.0, height], color);
            let mark = centred(corner(area), CORNER);
            painter.framed(mark, 1, 1.0, color, BORDER);
        }
        if matches!(self.drag, Some(Drag::Move { .. } | Drag::Resize { .. })) {
            // Out of the way while something moves.
            return;
        }
        let fit = ((viewport[0] - 8.0) / TOOLBAR[0])
            .min((viewport[1] - 8.0) / TOOLBAR[1])
            .clamp(0.25, 1.0);
        let size = MODULES.map(|extent| extent * fit);
        let at = self.clear_place(size, viewport, &MODULE_PLACES, None);
        painter.place(at, fit);
        let area = [0.0, 0.0, MODULES[0], MODULES[1]];
        painter.framed(area, 3, 2.0, FILL, BORDER);
        painter.label(
            [6.0, 0.0, MODULES[0] - 12.0, MODULES[1]],
            1.2,
            labels.modules,
            TEXT,
            true,
        );
        self.hits.push((painter.placed(area), Hit::OpenModules));
        let modules = Some([at[0], at[1], size[0], size[1]]);
        let at = self.clear_place(
            TOOLBAR.map(|extent| extent * fit),
            viewport,
            &TOOLBAR_PLACES,
            modules,
        );
        painter.place(at, fit);
        let area = [0.0, 0.0, TOOLBAR[0], TOOLBAR[1]];
        painter.framed(area, 3, 2.0, FILL, BORDER);
        // The toolbar takes its own presses, so none falls through to an element below it.
        self.hits.push((painter.placed(area), Hit::Nothing));
        painter.label(
            [8.0, 5.0, TOOLBAR[0] - 16.0, 10.0],
            0.8,
            labels.editor_hint,
            DIM_TEXT,
            false,
        );
        let title = self.selected.map_or_else(String::new, |element| {
            let percent = (self.config.layout.get(element).scale * 100.0).round();
            format!("{} {percent}%", labels.element(element))
        });
        painter.label([42.0, 17.0, 152.0, 15.0], 0.95, &title, TEXT, false);
        if self.selected.is_some() {
            self.button([22.0, 17.0, 16.0, 15.0], "-", Hit::Resize(-1), painter);
            self.button([198.0, 17.0, 16.0, 15.0], "+", Hit::Resize(1), painter);
        }
        let buttons = [
            (labels.undo, Hit::UndoLayout),
            (labels.reset_layout, Hit::ResetLayout),
            (labels.save, Hit::Close),
        ];
        for (index, (label, hit)) in buttons.into_iter().enumerate() {
            let x = 8.0 + index as f32 * 74.0;
            self.button([x, 35.0, 72.0, 17.0], label, hit, painter);
        }
        painter.place([0.0; 2], 1.0);
    }

    /// Takes hold of the element or corner under `point`.
    pub(super) fn grab(&mut self, point: [f32; 2]) {
        // A selected element's corner wins over whatever overlaps it.
        let selected = self.selected.into_iter();
        let corner_hit = selected.chain(Element::ALL).find(|element| {
            self.areas[element.index()]
                .is_some_and(|area| contains(centred(corner(area), CORNER_REACH), point))
        });
        let body_hit = || {
            // Of overlapping elements the smallest wins, or a large one would hide it for good.
            Element::ALL
                .into_iter()
                .filter_map(|element| Some((element, self.areas[element.index()]?)))
                .filter(|(_, area)| contains(*area, point))
                .min_by(|(_, a), (_, b)| (a[2] * a[3]).total_cmp(&(b[2] * b[3])))
                .map(|(element, _)| element)
        };
        // A small element's corner must not swallow the element itself.
        let resizing = corner_hit.filter(|element| {
            self.areas[element.index()].is_some_and(|area| {
                let [x, y] = corner(area);
                let near = (area[2].min(area[3]) / 3.0).min(CORNER_REACH);
                !contains(area, point) || (x - point[0] <= near && y - point[1] <= near)
            })
        });
        let element = resizing.or_else(body_hit);
        self.selected = element;
        self.drag = element.and_then(|element| {
            let area = self.areas[element.index()]?;
            Some(if resizing.is_some() {
                Drag::Resize {
                    element,
                    area,
                    scale: self.config.layout.get(element).scale,
                    from: point,
                }
            } else {
                Drag::Move {
                    element,
                    area,
                    grab: [point[0] - area[0], point[1] - area[1]],
                }
            })
        });
    }

    /// Follows a held pointer.
    pub(super) fn follow(&mut self, drag: Drag, point: [f32; 2]) {
        let viewport = self.viewport;
        match drag {
            Drag::Slider(area) => self.slide(area, point),
            Drag::Move {
                element,
                mut area,
                grab,
            } => {
                for axis in 0..2 {
                    let free = (viewport[axis] - area[axis + 2]).max(0.0);
                    let start = (point[axis] - grab[axis]).clamp(0.0, free);
                    area[axis] = if (start - free / 2.0).abs() <= SNAP {
                        free / 2.0
                    } else {
                        start.round()
                    };
                }
                let placement = self.config.layout.get_mut(element);
                *placement = Placement::at(area, viewport, placement.scale);
            }
            Drag::Resize {
                element,
                area,
                scale,
                from,
            } => {
                let reach = |point: [f32; 2]| (point[0] - area[0]) + (point[1] - area[1]);
                let wanted = scale * reach(point).max(1.0) / reach(from).max(1.0);
                self.set_scale(element, area, scale, wanted);
            }
        }
    }

    /// Resizes an element that measured `area` at `scale`, keeping its top left in place.
    fn set_scale(&mut self, element: Element, area: [f32; 4], scale: f32, wanted: f32) {
        let largest = (0..2)
            .map(|axis| self.viewport[axis] * scale / area[axis + 2].max(1.0))
            .fold(SCALE_RANGE[1], f32::min)
            .max(SCALE_RANGE[0]);
        // Steps of 5% keep text crisp and the shown percentage honest.
        let next = ((wanted * 20.0).round() / 20.0).clamp(SCALE_RANGE[0], largest);
        let size = [area[2], area[3]].map(|extent| extent * next / scale);
        let area = [area[0], area[1], size[0], size[1]];
        *self.config.layout.get_mut(element) = Placement::at(area, self.viewport, next);
    }

    /// Resizes the selected element by whole button steps.
    pub(super) fn resize_selected(&mut self, steps: i32) {
        if let Some(element) = self.selected
            && let Some(area) = self.areas[element.index()]
        {
            let scale = self.config.layout.get(element).scale;
            self.set_scale(element, area, scale, scale + steps as f32 * SCALE_STEP);
        }
    }
}
