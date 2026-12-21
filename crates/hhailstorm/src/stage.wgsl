// WGSL Variant A blend-mode per-key RGB underglow shader for Husky Hailstorm 65% ABNT2.
// Evaluates normalized (0..1) 69-key SDFs (including 2-rect SDF union for ISO Enter)
// over the embedded 2080x1170 studio photograph.

struct Uniforms {
    stage_uv: vec4<f32>,
    params: vec4<f32>,
    extra: vec4<f32>,
};

struct GpuKey {
    rect: vec4<f32>,
    color: vec4<f32>,
};

struct KeyBuffer {
    keys: array<GpuKey, 70>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var<uniform> key_buf: KeyBuffer;
@group(0) @binding(2) var photo_tex: texture_2d<f32>;
@group(0) @binding(3) var photo_sampler: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0,  1.0),
        vec2<f32>( 3.0,  1.0),
        vec2<f32>(-1.0, -3.0),
    );
    var uvs = array<vec2<f32>, 3>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(2.0, 0.0),
        vec2<f32>(0.0, 2.0),
    );
    var out: VsOut;
    out.pos = vec4<f32>(positions[idx], 0.0, 1.0);
    out.uv = uvs[idx];
    return out;
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let safe_c = max(c, vec3<f32>(0.0));
    let lo = safe_c / 12.92;
    let hi = pow((safe_c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, safe_c <= vec3<f32>(0.04045));
}

fn sd_box_aspect(p: vec2<f32>, r: vec4<f32>, aspect: f32) -> f32 {
    let c = vec2<f32>((r.x + r.z) * 0.5, (r.y + r.w) * 0.5);
    let half_ext = vec2<f32>((r.z - r.x) * 0.5, (r.w - r.y) * 0.5);
    let d = (abs(p - c) - half_ext) * vec2<f32>(aspect, 1.0);
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let bg_srgb = vec3<f32>(5.0 / 255.0, 5.0 / 255.0, 7.0 / 255.0); // #050507 ag-stage

    let center_d = length((in.uv - vec2<f32>(0.5, 0.54)) * vec2<f32>(1.15, 1.85));
    let studio_aura = smoothstep(0.95, 0.0, center_d) * 0.055;
    var out_rgb = bg_srgb + vec3<f32>(studio_aura);

    let puv = (in.uv - u.stage_uv.xy) / u.stage_uv.zw;
    let in_photo = puv.x >= 0.0 && puv.x <= 1.0 && puv.y >= 0.0 && puv.y <= 1.0;

    let clamped_puv = clamp(puv, vec2<f32>(0.0), vec2<f32>(1.0));
    let photo = textureSample(photo_tex, photo_sampler, clamped_puv);
    let shadow_uv = puv - vec2<f32>(0.0, 0.016);
    let in_shadow = shadow_uv.x >= 0.0 && shadow_uv.x <= 1.0 && shadow_uv.y >= 0.0 && shadow_uv.y <= 1.0;
    let shadow_sample = textureSample(photo_tex, photo_sampler, clamp(shadow_uv, vec2<f32>(0.0), vec2<f32>(1.0)));

    if (!in_photo) {
        let final_rgb = select(out_rgb, srgb_to_linear(out_rgb), u.params.z > 0.5);
        return vec4<f32>(final_rgb, 1.0);
    }

    let alpha = photo.a;
    let shadow_a = select(0.0, shadow_sample.a * 0.45, in_shadow);
    out_rgb = mix(out_rgb, vec3<f32>(0.0), shadow_a * (1.0 - alpha));

    if (alpha < 0.004) {
        let final_rgb = select(out_rgb, srgb_to_linear(out_rgb), u.params.z > 0.5);
        return vec4<f32>(final_rgb, 1.0);
    }

    let brightness = u.params.y;
    let aspect = u.params.w;

    let lum = dot(photo.rgb, vec3<f32>(0.299, 0.587, 0.114));
    let in_well =
        puv.x > 0.106 && puv.x < 0.938 &&
        puv.y > 0.350 && puv.y < 0.822;

    var key_rgb = photo.rgb;

    if (in_well && brightness > 0.001) {
        var face_color = vec3<f32>(0.0);
        var face_weight = 0.0;
        var halo_color = vec3<f32>(0.0);
        var halo_weight = 0.0;

        for (var i: u32 = 0u; i < 68u; i = i + 1u) {
            let k = key_buf.keys[i];
            let inten = k.color.w;
            if (inten > 0.001) {
                let d = sd_box_aspect(puv, k.rect, aspect);
                if (d <= 0.048) {
                    let col = k.color.rgb;
                    let inside = 1.0 - smoothstep(-0.0025, 0.0025, d);
                    face_color = face_color + col * (inside * inten);
                    face_weight = face_weight + inside * inten;

                    let halo = exp(-max(d, 0.0) * 62.0) * inten;
                    halo_color = halo_color + col * halo;
                    halo_weight = halo_weight + halo;
                }
            }
        }

        // ISO Enter seamless 2-rect SDF union (entries 68 & 69)
        let kt = key_buf.keys[68u];
        let kb = key_buf.keys[69u];
        if (kt.color.w > 0.001) {
            let inten = kt.color.w;
            let d = min(
                sd_box_aspect(puv, kt.rect, aspect),
                sd_box_aspect(puv, kb.rect, aspect),
            );
            if (d <= 0.048) {
                let col = kt.color.rgb;
                let inside = 1.0 - smoothstep(-0.0025, 0.0025, d);
                face_color = face_color + col * (inside * inten);
                face_weight = face_weight + inside * inten;

                let halo = exp(-max(d, 0.0) * 62.0) * inten;
                halo_color = halo_color + col * halo;
                halo_weight = halo_weight + halo;
            }
        }

        let crevice = smoothstep(0.84, 0.30, lum);

        if (face_weight > 0.001) {
            let c = clamp(face_color / max(face_weight, 1.0), vec3<f32>(0.0), vec3<f32>(1.0));
            let w = clamp(face_weight, 0.0, 1.0) * brightness;
            let mult = key_rgb * mix(vec3<f32>(1.0), mix(vec3<f32>(1.0), c, 0.42), w);
            key_rgb = 1.0 - (1.0 - mult) * (1.0 - c * (0.12 * w));
        }
        if (halo_weight > 0.001) {
            let hc = clamp(halo_color / max(halo_weight, 1.0), vec3<f32>(0.0), vec3<f32>(1.0));
            let hw = clamp(halo_weight, 0.0, 1.35) * brightness;
            let underglow = hc * (crevice * hw * 0.92);
            key_rgb = 1.0 - (1.0 - key_rgb) * (1.0 - clamp(underglow, vec3<f32>(0.0), vec3<f32>(0.95)));
        }
    }

    let composited = mix(out_rgb, clamp(key_rgb, vec3<f32>(0.0), vec3<f32>(1.0)), alpha);
    let final_rgb = select(composited, srgb_to_linear(composited), u.params.z > 0.5);
    return vec4<f32>(final_rgb, 1.0);
}
