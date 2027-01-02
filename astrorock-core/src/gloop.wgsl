// Each lobe contributes exp(-distance²/radius²). All centers sit on the
// equator so density decreases monotonically on a ray towards the viewer.
fn gel(v: VOut) -> vec3<f32> {
    // Uneven flow, independent of the original 30-frame loop. The two
    // frequencies keep the next pass through the keys from repeating.
    let clock = v.color.g;
    let flow = clock + 2.9*sin(clock*0.143) + 1.6*sin(clock*0.079);
    let phase = fract(flow/30.0)*30.0;
    let i = u32(phase);
    var prev = gloop_key((i+29u)%30u);
    var a = gloop_key(i);
    var b = gloop_key((i+1u)%30u);
    var next = gloop_key((i+2u)%30u);
    let t = fract(phase);
    let p = v.local.xy*24.0;
    var kernels: array<vec4<f32>,9>;
    var density = 0.0;
    for (var j=0u; j<9u; j++) {
        let ball = mix(a[j],b[j],t*t*(3.0-2.0*t)) +
            0.5*t*(1.0-t)*((1.0-t)*(b[j]-prev[j])-t*(next[j]-a[j]));
        let seed = f32(j)*2.399963;
        let drift = vec2<f32>(sin(clock*0.177+seed),cos(clock*0.119+seed*1.7));
        let radius = ball.z*(1.0+0.097*sin(clock*0.214+seed+drift.y));
        let q = p-ball.xy-1.42*drift;
        let inv = 1.0/(radius*radius);
        let weight = exp(-dot(q,q)*inv);
        kernels[j] = vec4<f32>(q,inv,weight);
        density += weight;
    }
    if (density < 0.5) { discard; }
    var lo = 0.0;
    var hi = 26.0;
    for (var step=0; step<9; step++) {
        let z = (lo+hi)*0.5;
        var sum = 0.0;
        for (var j=0u; j<9u; j++) {
            let k = kernels[j];
            sum += k.w*exp(-z*z*k.z);
        }
        if (sum > 0.5) { lo=z; } else { hi=z; }
    }
    var gradient = vec3<f32>(0.0);
    for (var j=0u; j<9u; j++) {
        let k = kernels[j];
        gradient += vec3<f32>(k.xy,lo)*(k.z*k.w*exp(-lo*lo*k.z));
    }
    let n = normalize(gradient);
    let light = normalize(vec3<f32>(-0.62,0.50,0.62));
    let gloss = max(0.0,dot(n,normalize(light+vec3<f32>(0.0,0.0,1.0))));
    var tint = vec3<f32>(0.018,0.46,0.003);
    if (v.color.b == 1.0) { tint=vec3<f32>(1.0,0.32,0.015); }
    if (v.color.b == 2.0) { tint=vec3<f32>(0.97,0.01,0.009); }
    let body = 0.067+0.68*max(0.0,dot(light,n))+0.09*lo/12.0;
    return u.sun.rgb*(tint*body*0.87+
        vec3<f32>(0.84,0.94,0.47)*(0.11*pow(gloss,9.0)+0.48*pow(gloss,42.0)));
}
