//! Back and forward history of the visited editor tabs, with its buttons and mouse bindings.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Back,
    Forward,
}

#[derive(Debug)]
pub struct TabHistory<T> {
    back: Vec<T>,
    forward: Vec<T>,
    current: Option<T>,
    /// A step that was asked for and has not reached the screen yet.
    pending: Option<(Step, T)>,
}

impl<T> Default for TabHistory<T> {
    fn default() -> Self {
        Self {
            back: Vec::new(),
            forward: Vec::new(),
            current: None,
            pending: None,
        }
    }
}

impl<T: Copy + PartialEq> TabHistory<T> {
    /// The back and forward buttons. Returns the tab to show when one is clicked.
    pub fn buttons(&mut self, ui: &mut egui::Ui, font_size: f32) -> Option<T> {
        let mut requested = None;
        for (step, label, hint) in [
            (Step::Back, "<", "Back (mouse button 4)"),
            (Step::Forward, ">", "Forward (mouse button 5)"),
        ] {
            let enabled = self.target(step).is_some();
            let button = egui::Button::new(egui::RichText::new(label).size(font_size));
            if ui.add_enabled(enabled, button).on_hover_text(hint).clicked() {
                requested = self.request(step);
            }
        }
        requested
    }

    /// Mouse buttons 4 and 5. Returns the tab to show, and nothing while a modal popup is open.
    pub fn mouse(&mut self, ctx: &egui::Context) -> Option<T> {
        let (back, forward) = ctx.input(|input| {
            (
                input.pointer.button_pressed(egui::PointerButton::Extra1),
                input.pointer.button_pressed(egui::PointerButton::Extra2),
            )
        });
        if !(back || forward) || ctx.memory(|memory| memory.top_modal_layer().is_some()) {
            return None;
        }
        self.request(if back { Step::Back } else { Step::Forward })
    }

    pub fn target(&self, step: Step) -> Option<T> {
        match step {
            Step::Back => self.back.last().copied(),
            Step::Forward => self.forward.last().copied(),
        }
    }

    pub fn request(&mut self, step: Step) -> Option<T> {
        let tab = self.target(step)?;
        self.pending = Some((step, tab));
        Some(tab)
    }

    /// Record the tab that is showing. `waiting` is true while a confirmation may still apply a requested step.
    pub fn observe(&mut self, tab: T, waiting: bool) {
        if self.current == Some(tab) {
            if !waiting {
                self.pending = None;
            }
            return;
        }
        let previous = self.current.replace(tab);
        let pending = self.pending.take();
        let Some(previous) = previous else {
            return;
        };
        match pending {
            Some((Step::Back, target)) if target == tab => {
                self.back.pop();
                self.forward.push(previous);
            }
            Some((Step::Forward, target)) if target == tab => {
                self.forward.pop();
                self.back.push(previous);
            }
            _ => {
                self.back.push(previous);
                self.forward.clear();
            }
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Tab {
        Manager,
        Items,
        Monsters,
        PresetInfo,
    }

    #[test]
    fn steps_move_between_both_stacks_and_a_new_tab_drops_forward() {
        let mut history = TabHistory::default();
        for tab in [Tab::Manager, Tab::Items, Tab::Monsters] {
            history.observe(tab, false);
        }
        assert_eq!(history.request(Step::Back), Some(Tab::Items));
        history.observe(Tab::Items, false);
        assert_eq!(history.target(Step::Forward), Some(Tab::Monsters));
        assert_eq!(history.request(Step::Forward), Some(Tab::Monsters));
        history.observe(Tab::Monsters, false);
        assert_eq!(history.target(Step::Back), Some(Tab::Items));
        assert_eq!(history.target(Step::Forward), None);

        history.request(Step::Back);
        history.observe(Tab::Items, false);
        history.observe(Tab::PresetInfo, false);
        assert_eq!(history.target(Step::Forward), None);
        assert_eq!(history.target(Step::Back), Some(Tab::Items));
    }

    #[test]
    fn a_step_survives_a_confirmation_and_a_cancelled_one_is_forgotten() {
        let mut history = TabHistory::default();
        history.observe(Tab::Items, false);
        history.observe(Tab::Manager, false);
        history.request(Step::Back);
        history.observe(Tab::Manager, true);
        history.observe(Tab::Items, false);
        assert_eq!(history.target(Step::Forward), Some(Tab::Manager));

        history.request(Step::Forward);
        history.observe(Tab::Items, false);
        history.observe(Tab::Manager, false);
        assert_eq!(history.target(Step::Forward), None);
        assert_eq!(history.target(Step::Back), Some(Tab::Items));
    }
}
