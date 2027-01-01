// The shade over a card that cannot be afforded yet (`.cr3d-card::before` in
// the original's HUD style sheet):
//
//   conic-gradient(from 0deg, transparent 0turn var(--charge-progress),
//                  rgba(8,11,20,.62) var(--charge-progress) 1turn)
//
// A pie that shrinks clockwise from the top as elixir fills up.

#import bevy_ui::ui_vertex_output::UiVertexOutput

struct CardCharge {
    // x: the part of the card's cost that is paid for, from 0 to 1.
    values: vec4<f32>,
}

@group(1) @binding(0) var<uniform> charge: CardCharge;

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let point = (in.uv - vec2<f32>(0.5)) * in.size;

    // The box has rounded corners (`border-radius: 7px`).
    let radius = in.border_radius.x;
    let corner = abs(point) - in.size * 0.5 + vec2<f32>(radius);
    let distance = length(max(corner, vec2<f32>(0.0))) + min(max(corner.x, corner.y), 0.0) - radius;
    let inside = clamp(0.5 - distance, 0.0, 1.0);

    // The angle is zero at the top and grows clockwise, in turns.
    let turn = fract(atan2(point.x, -point.y) / 6.28318530718 + 1.0);
    let shaded = step(charge.values.x, turn);

    // rgba(8, 11, 20, .62) in linear colour.
    // Alpha .62 in a browser, which mixes in sRGB; 1 - (1 - .62)^2.2 gives the same darkness here.
    return vec4<f32>(0.00243, 0.00335, 0.00700, 0.881 * shaded * inside);
}
