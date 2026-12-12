// Resolve the enlarged MSAA image at the physical size of the viewport.
// Opposing depth samples cancel slopes, leaving contact shading in creases.
@group(0) @binding(0) var lit: texture_2d<f32>;
@group(0) @binding(1) var depth: texture_depth_multisampled_2d;
@vertex
fn fullscreen(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32(i & 1u)*4.0-1.0, f32(i & 2u)*2.0-1.0,0.0,1.0);
}
fn contribution(z:f32,p:vec2i,limit:vec2i) -> f32 {
    let dz = z-textureLoad(depth,clamp(p,vec2i(0),limit),0);
    return clamp(dz*760.0,-1.0,1.0)*(1.0-smoothstep(0.009,0.05,abs(dz)));
}
fn resolve(p:vec2i,factor:i32) -> vec4f {
    let limit = vec2i(textureDimensions(lit))-1;
    let q = p*factor;
    var c = textureLoad(lit,q,0).rgb;
    if factor==2 {
        c = (c + textureLoad(lit,q+vec2i(1,0),0).rgb + textureLoad(lit,q+vec2i(0,1),0).rgb + textureLoad(lit,q+vec2i(1,1),0).rgb)*0.25;
    }
    let z = textureLoad(depth,q,0);
    var shade = 0.0;
    if z<0.999 {
        let disk = array<vec2i,8>(vec2i(1,0),vec2i(0,1),vec2i(2,2),vec2i(2,-2),vec2i(4,1),vec2i(-1,4),vec2i(4,6),vec2i(6,-4));
        for(var i=0u;i<8u;i++){
            let delta = disk[i]*factor;
            shade += max(0.0,contribution(z,q+delta,limit)+contribution(z,q-delta,limit)-0.07);
        }
    }
    return vec4f(c*max(0.42,1.0-shade*0.063),1.0);
}
@fragment fn one(@builtin(position) p:vec4f) -> @location(0) vec4f {
    return resolve(vec2i(p.xy),1);
}
@fragment fn two(@builtin(position) p:vec4f) -> @location(0) vec4f {
    return resolve(vec2i(p.xy),2);
}
