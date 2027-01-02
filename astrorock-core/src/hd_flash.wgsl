// The scene batches use synthetic depth slices. Project back to the
// playfield so overlapping models receive the same short-range flash.
fn blast_light(v:VOut,n:vec3<f32>,view:vec3<f32>,half_size:vec2<f32>,ship:bool)->vec3<f32>{
    if(u.model_effects[0].w<=0.0){return vec3<f32>(0.0);}
    let projected=u.view_proj*vec4<f32>(v.world,1.0);
    let point=projected.xy*half_size/projected.w;
    var light=vec3<f32>(0.0);
    for(var i=0u;i<4u;i++){
        let src=u.model_effects[i];
        if(src.w<=0.0){break;}
        var d=src.xy-point;
        if(src.z<0.0){d-=round(d/(2.0*half_size))*(2.0*half_size);}
        let r=abs(src.z);
        let falloff=max(0.0,1.0-dot(d,d)/(r*r));
        var l=vec3<f32>(d.x,-0.21*r,d.y);
        if(ship){
            l=vec3<f32>(l.x,0.717*l.z+0.697*l.y,0.717*l.y*(-1.0)+0.697*l.z);
        }
        let ray=normalize(l);
        let diffuse=max(0.0,dot(n,ray));
        let glint=pow(max(0.0,dot(n,normalize(ray+view))),24.0);
        light+=src.w*falloff*falloff*(vec3<f32>(1.0,0.32,0.054)*(0.09+1.8*diffuse)
            +vec3<f32>(1.0,0.76,0.43)*glint*2.3);
    }
    return light;
}
