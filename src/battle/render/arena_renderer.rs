//! The battle screen's drawing surface (`src/battle/render/arenaRenderer.ts`).
//!
//! The original owns a 3D scene and draws when told to. Here the scene belongs
//! to the windowed front end, which draws every frame on its own; this type is
//! what the rest of the game talks to. It keeps the latest requests (deployment
//! preview, events to animate, animation resets) for the scene to pick up, and
//! it answers "which arena point is under this screen position" through a
//! projection the scene installs.

use crate::game::targets::Point;
use crate::game::types::{CardId, GameEvent, Side};

/// Something asked of the scene, in the order it was asked.
#[derive(Clone, Debug, PartialEq)]
pub enum RenderRequest {
    SetActive(bool),
    SetUnitPreview {
        card_id: CardId,
        point: Point,
        side: Side,
    },
    ClearUnitPreview,
    ConsumeEvents {
        events: Vec<GameEvent>,
        time: f64,
    },
    ResetAnimations,
    /// The state changed and should be shown. The front end redraws every
    /// frame anyway; the request marks the moments the original drew.
    Render,
    Destroy,
}

/// Maps a screen position to a point on the arena floor, or `None` off the floor.
pub type ScreenProjection = Box<dyn Fn(f64, f64) -> Option<Point> + Send + Sync>;

#[derive(Default)]
pub struct ArenaRenderer {
    initialized: bool,
    projection: Option<ScreenProjection>,
    requests: Vec<RenderRequest>,
    preview: Option<(CardId, Point, Side)>,
    active: bool,
}

impl ArenaRenderer {
    #[must_use]
    pub fn new() -> ArenaRenderer {
        ArenaRenderer::default()
    }

    /// Marks the scene as built. Requests made before this are dropped, as in the original.
    pub fn initialize(&mut self) {
        self.initialized = true;
    }

    /// Installed by the scene: how screen positions map to the arena floor.
    pub fn set_screen_projection(&mut self, projection: ScreenProjection) {
        self.projection = Some(projection);
    }

    pub fn set_active(&mut self, active: bool) {
        if self.initialized {
            self.active = active;
            self.requests.push(RenderRequest::SetActive(active));
        }
    }

    #[must_use]
    pub fn is_active(&self) -> bool {
        self.active
    }

    #[must_use]
    pub fn screen_to_world(&self, client_x: f64, client_y: f64) -> Option<Point> {
        if !self.initialized {
            return None;
        }
        self.projection
            .as_ref()
            .and_then(|projection| projection(client_x, client_y))
    }

    /// `side` defaults to blue in the original.
    pub fn set_unit_preview(&mut self, card_id: Option<CardId>, point: Option<Point>, side: Side) {
        match (self.initialized, card_id, point) {
            (true, Some(card_id), Some(point)) => {
                self.preview = Some((card_id, point, side));
                self.requests.push(RenderRequest::SetUnitPreview {
                    card_id,
                    point,
                    side,
                });
            }
            _ => {
                self.preview = None;
                self.requests.push(RenderRequest::ClearUnitPreview);
            }
        }
    }

    pub fn clear_unit_preview(&mut self) {
        if self.initialized {
            self.preview = None;
            self.requests.push(RenderRequest::ClearUnitPreview);
        }
    }

    /// The deployment preview to draw, if any.
    #[must_use]
    pub fn unit_preview(&self) -> Option<(CardId, Point, Side)> {
        self.preview
    }

    pub fn consume_events(&mut self, events: &[GameEvent], time: f64) {
        if self.initialized {
            self.requests.push(RenderRequest::ConsumeEvents {
                events: events.to_vec(),
                time,
            });
        }
    }

    pub fn reset_animations(&mut self) {
        if self.initialized {
            self.requests.push(RenderRequest::ResetAnimations);
        }
    }

    pub fn render(&mut self) {
        if self.initialized {
            self.requests.push(RenderRequest::Render);
        }
    }

    pub fn destroy(&mut self) {
        if self.initialized {
            self.requests.push(RenderRequest::Destroy);
        }
        self.initialized = false;
    }

    /// The requests made since the last call, oldest first.
    pub fn take_requests(&mut self) -> Vec<RenderRequest> {
        std::mem::take(&mut self.requests)
    }
}
