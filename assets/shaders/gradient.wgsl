// A CSS `linear-gradient(<angle>, <from>, [<middle> <at>, [<middle> <at>,]] <to>)`
// background, with the element's rounded corners and its border.
//
// Colours arrive as the sRGB numbers of the style sheet and are mixed the way
// a browser mixes them (premultiplied, in sRGB), then converted for output.

#import bevy_ui::ui_vertex_output::UiVertexOutput

struct Gradient {
    from_color: vec4<f32>,
    middle_color: vec4<f32>,
    second_middle_color: vec4<f32>,
    to_color: vec4<f32>,
    border_color: vec4<f32>,
    // x: the angle in radians (0 points up, growing clockwise), y: where the
    // first middle stop is (0 when there is none), z: the border's width in
    // pixels, w: the element's opacity.
    values: vec4<f32>,
    // x: where the second middle stop is (0 when there is none).
    more_values: vec4<f32>,
}

@group(1) @binding(0) var<uniform> gradient: Gradient;

fn premultiplied(color: vec4<f32>) -> vec4<f32> {
    return vec4<f32>(color.rgb * color.a, color.a);
}

fn to_linear(value: vec3<f32>) -> vec3<f32> {
    let low = value / 12.92;
    let high = pow((value + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
    return select(high, low, value <= vec3<f32>(0.04045));
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let point = (in.uv - vec2<f32>(0.5)) * in.size;

    // Distance to the rounded outline: negative inside.
    let radius = min(in.border_radius.x, min(in.size.x, in.size.y) * 0.5);
    let corner = abs(point) - in.size * 0.5 + vec2<f32>(radius);
    let distance = length(max(corner, vec2<f32>(0.0))) + min(max(corner.x, corner.y), 0.0) - radius;
    let inside = clamp(0.5 - distance, 0.0, 1.0);

    // The gradient line runs through the centre; its length is what CSS prescribes.
    let angle = gradient.values.x;
    let direction = vec2<f32>(sin(angle), -cos(angle));
    let span = abs(in.size.x * direction.x) + abs(in.size.y * direction.y);
    let position = clamp(dot(point, direction) / max(span, 0.001) + 0.5, 0.0, 1.0);

    let first = premultiplied(gradient.from_color);
    let last = premultiplied(gradient.to_color);
    let stop = gradient.values.y;
    let second_stop = gradient.more_values.x;
    var color = mix(first, last, position);
    if stop > 0.0 {
        let middle = premultiplied(gradient.middle_color);
        // Without a second middle stop the last stretch runs to the end.
        var next = last;
        var next_stop = 1.0;
        if second_stop > 0.0 {
            next = premultiplied(gradient.second_middle_color);
            next_stop = second_stop;
        }
        if position < stop {
            color = mix(first, middle, position / stop);
        } else if position < next_stop {
            color = mix(middle, next, (position - stop) / max(next_stop - stop, 0.001));
        } else {
            color = mix(next, last, (position - next_stop) / max(1.0 - next_stop, 0.001));
        }
    }

    let border_width = gradient.values.z;
    if border_width > 0.0 {
        let ring = clamp(distance + border_width + 0.5, 0.0, 1.0);
        color = mix(color, premultiplied(gradient.border_color), ring);
    }

    var alpha = color.a;
    let rgb = color.rgb / max(alpha, 0.0001);
    // A dark veil darkens more in a browser than the same alpha does here (see `browser_alpha` in page.rs).
    if max(rgb.r, max(rgb.g, rgb.b)) <= 0.376 {
        alpha = 1.0 - pow(1.0 - alpha, 2.2);
    }
    return vec4<f32>(to_linear(rgb), alpha * gradient.values.w * inside);
}
