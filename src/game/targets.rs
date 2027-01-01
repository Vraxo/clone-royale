use super::math::hypot;
use super::types::{Tower, Unit, UnitTransform};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl From<UnitTransform> for Point {
    fn from(transform: UnitTransform) -> Point {
        Point {
            x: transform.x,
            y: transform.y,
        }
    }
}

impl From<&UnitTransform> for Point {
    fn from(transform: &UnitTransform) -> Point {
        Point {
            x: transform.x,
            y: transform.y,
        }
    }
}

impl From<&Tower> for Point {
    fn from(tower: &Tower) -> Point {
        Point {
            x: tower.x,
            y: tower.y,
        }
    }
}

impl From<Tower> for Point {
    fn from(tower: Tower) -> Point {
        Point {
            x: tower.x,
            y: tower.y,
        }
    }
}

/// Units and towers share the same circular footprint, stored in different shapes.
pub trait CircularTarget {
    fn target_radius(&self) -> f64;
}

impl CircularTarget for Unit {
    fn target_radius(&self) -> f64 {
        self.collision.radius
    }
}

impl CircularTarget for Tower {
    fn target_radius(&self) -> f64 {
        self.radius
    }
}

#[must_use]
pub fn target_radius(target: &impl CircularTarget) -> f64 {
    target.target_radius()
}

#[must_use]
pub fn distance_between(first: impl Into<Point>, second: impl Into<Point>) -> f64 {
    let first = first.into();
    let second = second.into();
    hypot(first.x - second.x, first.y - second.y)
}

/// A unit is in play while it has hit points left.
#[must_use]
pub fn is_live_unit(unit: &Unit) -> bool {
    unit.health.hp > 0.0
}

/// Units that are still in their pre-landing delay cannot be targeted or hit.
#[must_use]
pub fn has_appeared(unit: &Unit) -> bool {
    unit.deployment.appearance_delay <= 0.0
}
