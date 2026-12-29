use super::*;
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen]
impl Desktop {
    pub fn garage_event(&mut self, select_car: bool, index: i32) {
        if self.lock.active || self.menu != 0 || !self.wm.visible(GARAGE) {
            return;
        }
        if self.wm.front != GARAGE {
            self.launch(GARAGE);
        }
        // A press on the viewport can raise a tile without changing its camera.
        if index < -1 {
            self.invalidate();
            return;
        }
        self.dispatch(
            GARAGE,
            if select_car { abi::OPEN } else { abi::PAGE },
            index,
        );
        self.invalidate();
    }
    // Same visibility contract as the native Studio surface.
    pub fn garage_surface(&self) -> Vec<f32> {
        let Some((pid, ..)) = self.kernel.info(GARAGE) else {
            return vec![];
        };
        if self.lock.active
            || self.menu != 0
            || !self.wm.visible(GARAGE)
            || self.reveal[GARAGE] < 1.
            || (!self.wm.tiled && self.wm.front != GARAGE)
            || (self.wm.front == READER && self.reading.focus && !self.notes.index)
            || (self.wm.front == GALLERY && self.gallery.view.full)
        {
            return vec![0.];
        }
        let a = self.wm.windows[GARAGE].pos;
        let pad = if a.w < 540. { 7. } else { 12. };
        // The desktop expands its logical viewport on short screens. The
        // embedded viewer is positioned in CSS pixels, outside that canvas.
        let fit = self.canvas.scale / self.diagnostics.dpr;
        vec![
            (a.x + pad) * fit,
            (a.y + 46. + pad) * fit,
            (a.w - 2. * pad) * fit,
            (a.h - 46. - 2. * pad) * fit,
            pid as f32,
            self.garage.0 as f32,
            self.garage.1 as f32,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn landscape_viewer_fits_the_visible_window() {
        let mut os = Desktop::new("/garage/", &[], true);
        os.resize(844., 390., 2.);
        let surface = os.garage_surface();
        assert!(surface[0] + surface[2] <= 844.);
        assert!(surface[1] + surface[3] <= 390.);
    }

    #[test]
    fn car_selection_resets_camera_mode_and_hides_with_window() {
        let mut os = Desktop::new("/garage/", &[], true);
        os.resize(1200., 800., 1.);
        assert_eq!(os.address(), "/garage/");
        assert_eq!(os.garage, (-1, -1));
        os.garage_event(true, 2);
        os.garage_event(false, 3);
        assert_eq!(os.garage, (2, 3));
        os.garage_event(true, 1);
        assert_eq!(os.garage, (1, -1));
        os.garage_event(true, -1);
        assert_eq!(os.garage, (-1, -1));
        os.wm.hide(GARAGE, false);
        assert_eq!(os.garage_surface(), vec![0.]);
        os.stop(GARAGE);
        assert!(os.garage_surface().is_empty());
    }
}
