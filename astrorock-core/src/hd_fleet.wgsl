// Curved chrome reflects a soft upper strip and a narrow second glint.
fn model_light(v: VOut, n: vec3<f32>, view: vec3<f32>, albedo: vec3<f32>,
               ao: f32, rough: f32, metal: f32) -> vec3<f32> {
    let color=fleet_light(v,n,view,albedo,ao,rough,metal);
    return color+u.sun.rgb*blast_light(v,n,view,vec2<f32>(320.,240.),false);
}

fn fleet_light(v: VOut, n: vec3<f32>, view: vec3<f32>, albedo: vec3<f32>,
               ao: f32, rough: f32, metal: f32) -> vec3<f32> {
    if (v.color.r > 99.0) { return gel(v); }
    if (v.color.r>89.0){
        let d=dot(v.local.xy,v.local.xy);
        if(d>1.0){discard;}
        return u.sun.rgb*vec3<f32>(0.004,0.005,0.019)*(1.0+0.7*d);
    }
    // The incoming Fast Death coalesces in the shimmer. Fade by
    // coverage so stars and other models remain visible through the gaps.
    if (v.color.r == 12.0 && v.color.b > 0.0) {
        let grain = fract(52.982 * fract(dot(floor(v.clip.xy),vec2<f32>(0.06711,0.00584))));
        if (grain < (101.0-v.color.b)*0.01) { discard; }
    }
    let l = u.sun_dir.xyz;
    let ndl = max(dot(n,l),0.0);
    let r = reflect(-view,n);
    let h = max(0.0,dot(n,normalize(l+view)));
    let strip = exp(-32.0*(r.z-0.38)*(r.z-0.38));
    let glint = pow(h, 65.0) + 0.32*pow(h, 14.0);
    let edge = pow(1.0-clamp(dot(view,n),0.0,1.0),3.0);
    let sky = mix(u.ground.rgb,u.sky.rgb,0.5+0.5*n.z);
    let diffuse = albedo * (sky * 0.58 + u.sun.rgb * (0.02 + 0.60*ndl));
    let spec = (0.13*strip + 0.95*glint + 0.07*edge) * (1.0 - rough);
    if (v.color.r > 9.5) { return surface(v,normalize(v.normal),view,spec,ndl,metal); }
    return diffuse + u.sun.rgb * spec * mix(vec3<f32>(1.0), albedo, metal);
}

// The original extra life is a tiny ship encased in blue glass. Sample the
// sphere analytically on a transparent quad, in front of the miniature.
@fragment fn fs_aura(v: VOut) -> @location(0) vec4<f32> {
    let p = v.local.xy;
    let r = length(p);
    var light = vec3<f32>(0.0);
    if (v.color.r > 0.5) {
        let surface = vec3<f32>(p, sqrt(max(0.0, 0.91-r*r)));
        let reflection = max(0.0, dot(surface, normalize(vec3<f32>(-0.38,0.54,0.79)))/0.954);
        let edge = exp(-340.0*(r-0.918)*(r-0.918));
        let glint = exp(-145.0*dot(p-vec2<f32>(0.50,-0.42),p-vec2<f32>(0.50,-0.42)));
        let film = (0.024 + 0.095*r*r + 0.09*edge) * (1.0-smoothstep(0.92,0.97,r));
        light = vec3<f32>(0.45,0.48,0.88)*film + vec3<f32>(0.07,0.78,1.0)*glint
                + vec3<f32>(0.86,0.93,1.0)*pow(reflection,85.0);
    } else {
        let f=fract(v.color.g/8.0)*8.0;
        for(var i=0u;i<3u;i++){
            let spot=shield_pose(vec3<f32>(0.0),i+2u,f);
            let delta=p-spot.xy/25.0;
            light+=vec3<f32>(1.0,0.57,0.18)*exp(-51.0*dot(delta,delta))*0.37*smoothstep(-15.0,-5.0,spot.z);
        }
        light+=vec3<f32>(0.18,0.008,0.006)*exp(-24.0*r*r);
    }
    return vec4<f32>(light*v.color.b,0.0);
}
