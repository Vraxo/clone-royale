//! `document.body.dataset`: the handful of page-wide flags the original keeps
//! on the `<body>` element and reads back from several modules.

/// Which top-level screen is showing (`data-screen`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum GameScreen {
    #[default]
    Home,
    Battle,
    /// The replay library page (`replayLibrary.ts` sets `data-screen="replays"`).
    Replays,
}

impl GameScreen {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            GameScreen::Home => "home",
            GameScreen::Battle => "battle",
            GameScreen::Replays => "replays",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct BodyDataset {
    /// `data-replay-available`: a finished battle's replay can be watched.
    pub replay_available: bool,
    /// `data-replaying`: a replay is on screen instead of the live battle.
    pub replaying: bool,
    /// `data-online`: the battle is an online match.
    pub online: bool,
    /// `data-mode="developer"`: the developer tools are showing.
    pub developer: bool,
    /// `data-controls-open`: the game menu is open.
    pub controls_open: bool,
    /// `data-preparing-battle`: the loading overlay is showing.
    pub preparing_battle: bool,
    /// `data-screen`.
    pub screen: GameScreen,
}
