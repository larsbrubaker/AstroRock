fn shield_finish(v:VOut,ndl:f32,spec:f32)->vec3<f32>{
    let piece=u32(round(v.uv.x));
    if (piece==0u) {
        return vec3<f32>(1.0,0.002,0.003)*(0.06+0.82*ndl)+spec*vec3<f32>(0.72,0.24,0.19);
    }
    if (piece==1u) {
        return vec3<f32>(0.84,0.87,1.0)*(0.026+0.27*ndl+spec);
    }
    if (piece<=4u) {
        return vec3<f32>(1.0,0.78,0.36)+vec3<f32>(0.0,0.21,0.64)*max(0.0,-v.normal.y);
    }
    let t=clamp(v.local.x/12.8,0.0,1.0);
    return vec3<f32>(1.0,0.99,0.001)*(1.0-0.37*t)+vec3<f32>(0.0,0.07,0.67)*pow(1.0-t,4.0);
}

// The roughness, metallic fraction and pigment all come from the mesh.
// A broad white key and two environment strips give curved steel a moving reflection.
fn surface(v: VOut, n: vec3<f32>, view: vec3<f32>, spec: f32, ndl: f32, metal: f32) -> vec3<f32> {
    let code=u32(round(v.color.r));
    let piece=u32(round(v.uv.x));
    if(code==15u){return u.sun.rgb*shield_finish(v,ndl,spec);}
    let r=reflect(-view,n);
    let top=smoothstep(-0.25,0.65,n.z);
    let strip=exp(-55.0*(r.z-0.48)*(r.z-0.48));
    let bounce=exp(-110.0*(r.z+0.62)*(r.z+0.62));
    let rim=pow(1.0-max(0.0,dot(n,view)),3.0);
    let studio=0.1+0.16*top+0.44*ndl+metal*(0.18*strip+0.11*bounce);
    var tint=vec3<f32>(1.0);
    var pigment=m.base.rgb;
    let red= pigment.r>0.9 && pigment.g<0.025;
    if(code==10u && !red){
        if(v.color.b==1.0){tint=vec3<f32>(1.45,0.045,0.04);}
        if(v.color.b==2.0){tint=vec3<f32>(1.2,0.27,1.15);}
    }
    if(code==11u && !red){
        if(v.color.b==1.0){tint=vec3<f32>(1.35,1.17,0.055);}
        if(v.color.b==2.0){tint=vec3<f32>(0.08,0.78,1.15);}
    }
    if(code<=12u && red){
        let core=pow(max(0.0,-n.y),5.0);
        return u.sun.rgb*(pigment*(0.16+0.42*ndl+0.81*core)+0.26*spec);
    }
    if(code>=10u && code<=12u){
        // The originals have a dark horizon between two moving white reflections.
        let horizon=exp(-25.0*r.z*r.z);
        let key=pow(max(0.0,dot(r,normalize(vec3<f32>(-0.52,-0.78,0.35)))),24.0);
        if(pigment.r<0.02){
            if(code==10u){
                return u.sun.rgb*(vec3<f32>(0.028,0.028,0.033)*(0.45+top)
                    +0.083*strip+0.07*rim+0.21*key+0.17*spec);
            }
            return u.sun.rgb*(pigment*(0.24+0.57*top)+vec3<f32>(0.2,0.26,0.43)
                *(0.17*strip+0.055*bounce+0.16*rim+0.65*key+0.32*spec));
        }
        let light=studio+metal*(0.19*strip+0.14*bounce-0.10*horizon);
        let level=select(0.84,0.68,code==10u);
        return u.sun.rgb*level*(pigment*tint*(light+0.09*rim)+
            (spec+0.28*key)*mix(vec3<f32>(1.0),pigment,metal));
    }
    if(code==20u){
        if(piece==0u){
            let spark=pow(abs(sin(v.local.x*2.5+sin(v.local.y*3.0))*cos(v.local.z*3.4)),4.0);
            return u.sun.rgb*(vec3<f32>(0.016,0.002,0.045)+vec3<f32>(0.34,0.09,0.84)*spark);
        }
        if(v.color.b==1.0){tint=vec3<f32>(1.0,0.85,0.18);}
        if(v.color.b==2.0){tint=vec3<f32>(1.0,0.39,0.12);}
        tint*=1.43;
    }
    if(code==17u){
        // Warm lacquer and a narrow studio reflection across the polished face.
        let key=max(0.0,dot(n,vec3<f32>(-0.47,-0.46,0.753)));
        let shine=pow(max(0.0,dot(n,vec3<f32>(-0.4,-0.77,0.495))),42.0);
        if(pigment.r>0.8 && pigment.g<0.3){
            let end=select(smoothstep(8.0,23.0,-v.local.x),0.63,v.local.x>0.0);
            let amber=mix(vec3<f32>(1.36,0.94,0.017),vec3<f32>(0.79,0.015,0.002),end);
            return u.sun.rgb*(amber*(0.065+0.36*key+0.046*pow(abs(n.y),7.0))+vec3<f32>(0.31,0.14,0.06)*shine);
        }
        if(pigment.r>0.9 && pigment.b<0.14){
            return u.sun.rgb*(vec3<f32>(0.88,0.76,0.006)*(0.061+0.24*key)+0.045*shine);
        }
        return u.sun.rgb*(pigment*(0.068+0.27*key)+vec3<f32>(0.52,0.28,0.27)*shine+0.24*spec);
    }
    if(code==16u){return u.sun.rgb*speaker_light(v,n,r,ndl,spec,piece);}
    let colored=code==13u || code==14u;
    if(colored && piece>0u){return u.sun.rgb*(pigment*(0.33+0.68*ndl)+0.86*spec);}
    var level=select(1.0,0.6,colored || code==18u || code==19u);
    if(code==16u){level=1.18;}
    return u.sun.rgb*(pigment*tint*(studio+0.075*rim)+spec*mix(vec3<f32>(1.0),pigment,metal))*level;
}
