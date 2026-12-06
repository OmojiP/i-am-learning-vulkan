# Compile the shaders to SPIR-V
glslc ./shaders/triangle.vert -o ./shaders/triangle.vert.spv
glslc ./shaders/triangle.frag -o ./shaders/triangle.frag.spv

# Run the application
cargo run