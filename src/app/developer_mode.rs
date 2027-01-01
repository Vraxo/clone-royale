//! The switch between player mode and developer tools
//! (`src/app/developerMode.ts`).
//!
//! The original looks for a `#mode-toggle` button. Its page no longer has one,
//! so there the function returns at once and developer mode is only reached
//! with `?mode=dev`. The logic is kept for whoever adds the button back.

use super::battle_controller::BattleController;

/// `#mode-toggle`'s text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeveloperMode {
    pub button: String,
}

fn label(enabled: bool) -> String {
    if enabled {
        "Player mode"
    } else {
        "Developer tools"
    }
    .to_string()
}

#[must_use]
pub fn initialize_developer_mode(enabled: bool) -> DeveloperMode {
    DeveloperMode {
        button: label(enabled),
    }
}

impl DeveloperMode {
    /// The button was clicked.
    pub fn click(&mut self, battle: &mut BattleController) {
        let next_enabled = !battle.body.developer;
        if next_enabled {
            battle.enable_debug_tools();
        }
        battle.body.developer = next_enabled;
        self.button = label(next_enabled);
    }
}
