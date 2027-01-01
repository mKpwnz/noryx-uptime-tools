struct Camera {
    rotation: mat3x3f,
    offset: vec4f,
    frame: vec4f,
    viewport: vec4f,
}
@group(0) @binding(0) var<uniform> camera: Camera;
@group(0) @binding(1) var albedo: texture_2d<f32>;
@group(0) @binding(2) var filtering: sampler;

struct Surface {
    @builtin(position) clip: vec4f,
    @location(0) position: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) color: vec4f,
    @location(4) params: vec4f,
}
@vertex
fn vertex(@location(0) p: vec3f, @location(1) n: vec3f, @location(2) uv: vec2f,
          @location(3) color: vec4f, @location(4) params: vec4f, @builtin(instance_index) slot: u32) -> Surface {
    let v = camera.offset.xyz + camera.rotation * (p + vec3f(0.0, f32(slot)*params.z, 0.0));
    let distance = 3.5 - v.z;
    let screen = 2.0 * (v.xy * camera.frame.xy + camera.frame.zw * distance);
    var clip = vec4f(screen, 1.6 * (distance - 2.0), distance);
    if params.y == 1.0 {
        clip = vec4f(p.xy, 1.0, 1.0);
    } else if params.y > 1.0 {
        clip = vec4f(screen + uv * 13.0 * camera.viewport.z * distance / camera.viewport.xy, clip.z - 0.016, distance);
    }
    return Surface(clip, v, camera.rotation * n, uv, color, params);
}
fn bell(p: vec2f) -> f32 { return exp(-dot(p,p)); }
fn studio(uv: vec2f) -> vec3f {
    let back = bell((uv - vec2f(0.64,0.31)) * vec2f(2.8,2.4));
    let floor = bell((uv - vec2f(0.43,0.78)) * vec2f(1.7,6.0));
    let shadow = bell((uv - vec2f(0.5,0.74)) * vec2f(3.1,10.0));
    return (vec3f(0.006,0.006,0.007) + vec3f(0.014,0.014,0.016) * back +
        vec3f(0.022,0.022,0.024) * floor) * (1.0 - 0.87 * shadow);
}
fn light(n:vec3f, v:vec3f, l:vec3f, base:vec3f, f0:vec3f, rough:f32) -> vec3f {
    let h = normalize(l+v);
    let nh = max(dot(n,h),0.0);
    let nl = max(dot(n,l),0.0);
    let nv = max(dot(n,v),0.01);
    let a2 = pow(rough,4.0);
    let d = a2 / pow(max(1.0+(a2-1.0)*nh*nh,0.001),2.0);
    let k = 0.125*(rough+1.0)*(rough+1.0);
    let g = 0.25 / (mix(nl,1.0,k)*mix(nv,1.0,k));
    let f = mix(f0,vec3f(1.0),pow(1.0-saturate(dot(h,v)),5.0));
    // Energy-conserving diffuse + GGX, normalized for the studio lights.
    return (base*(vec3f(1.0)-f)+f*d*g)*nl*0.31830989;
}
@fragment
fn fragment(s: Surface) -> @location(0) vec4f {
    let tex = textureSample(albedo,filtering,s.uv);
    if s.params.y > 1.5 {
        let r = length(s.uv);
        if r > 1.0 { discard; }
        let color = select(vec3f(0.01,0.79,1.0),vec3f(1.0,0.59,0.04),s.params.y>2.5);
        return vec4f(mix(color,vec3f(0.003),smoothstep(0.72,0.9,r)),1.0);
    }
    if s.params.y > 0.5 { return vec4f(studio(s.clip.xy/camera.viewport.xy),1.0); }
    if tex.a < 0.49 { discard; }
    let v = normalize(vec3f(0.0,0.0,3.5)-s.position);
    let n = normalize(s.normal+vec3f(0.0,0.0,0.00001));
    let color = s.color.xyz * tex.rgb;
    let metal = s.color.w;
    let rough = clamp(s.params.x,0.24,0.94);
    let f0 = mix(vec3f(0.04),color,metal);
    let base = color*(1.0-metal);
    let reflected = reflect(-v,n);
    let strip = bell(vec2f(reflected.x*2.9+0.93,(reflected.y-0.58)*5.5));
    let rim = bell(vec2f((reflected.x-0.72)*7.0,(reflected.y-0.24)*2.1));
    let sky = 0.16+0.24*saturate(n.y+0.3);
    var c = (base + f0*0.85)*sky + f0*(strip*1.05 + rim*vec3f(0.55,0.64,0.76))*(1.1-rough);
    c += light(n,v,normalize(vec3f(-0.49,0.87,0.64)),base,f0,rough)*vec3f(1.58,1.54,1.51);
    c += light(n,v,normalize(vec3f(0.78,0.23,0.91)),base,f0,rough)*vec3f(0.57,0.63,0.73);
    c += light(n,v,normalize(vec3f(0.3,0.55,-0.83)),base,f0,rough)*vec3f(0.55,0.71,0.93);
    return vec4f(c/(1.0+c),1.0);
}
