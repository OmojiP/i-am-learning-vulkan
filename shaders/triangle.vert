#version 450

layout(location = 0) out vec3 v_color;

const vec2 xy[3] = vec2[3](vec2(0,-0.65), vec2(0.65,0.55), vec2(-0.65,0.55));
const vec3 rgb[3] = vec3[3](vec3(1,.23,.48), vec3(.25,.9,1), vec3(.48,.28,1));

void main() {
    gl_Position = vec4(xy[gl_VertexIndex], 0.0, 1.0);
    v_color = rgb[gl_VertexIndex];
}