//! The materials shared by everything in the scene
//! (`battleArenaMaterials.ts` and the table in `battleScene.ts`).

/// A `THREE.MeshStandardMaterial`'s settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BattleMaterial {
    /// The name the scene refers to the material by.
    pub name: &'static str,
    pub color: &'static str,
    pub roughness: f64,
    pub metalness: f64,
    pub emissive: Option<&'static str>,
    pub emissive_intensity: f64,
}

const fn material(
    name: &'static str,
    color: &'static str,
    roughness: f64,
    metalness: f64,
) -> BattleMaterial {
    BattleMaterial {
        name,
        color,
        roughness,
        metalness,
        emissive: None,
        emissive_intensity: 1.0,
    }
}

/// Roughness defaults to 1 and metalness to 0 where the original does not set them.
pub const BATTLE_MATERIALS: [BattleMaterial; 15] = [
    material("grass", "#7faf50", 1.0, 0.0),
    material("grassLight", "#94be69", 1.0, 0.0),
    material("earth", "#8b6845", 0.96, 0.0),
    material("stone", "#c8b997", 0.92, 0.0),
    material("stoneDark", "#6c6658", 1.0, 0.0),
    material("water", "#36b4ce", 0.24, 0.06),
    material("wood", "#926039", 0.9, 0.0),
    material("blue", "#4f9ad0", 0.72, 0.0),
    material("red", "#d65a48", 0.72, 0.0),
    material("gold", "#edc76d", 0.55, 0.18),
    material("dark", "#4d5146", 0.96, 0.0),
    material("skin", "#d9b58a", 0.86, 0.0),
    material("metal", "#aeb8bb", 0.38, 0.62),
    material("dragon", "#6b9e69", 0.76, 0.0),
    BattleMaterial {
        name: "projectile",
        color: "#f6b34b",
        roughness: 1.0,
        metalness: 0.0,
        emissive: Some("#b94d18"),
        emissive_intensity: 0.8,
    },
];

/// Parses `#rrggbb` into red, green and blue in `0..=1` (sRGB, as written).
#[must_use]
pub fn parse_hex_color(hex: &str) -> [f64; 3] {
    let digits = hex.trim_start_matches('#');
    let channel = |index: usize| {
        digits
            .get(index..index + 2)
            .and_then(|pair| u8::from_str_radix(pair, 16).ok())
            .map_or(0.0, |value| f64::from(value) / 255.0)
    };
    [channel(0), channel(2), channel(4)]
}
