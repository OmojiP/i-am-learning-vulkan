use ash::{util::read_spv, vk};
use std::io::Cursor;

pub struct Triangle {
    pub handle: vk::Pipeline,
    layout: vk::PipelineLayout,
    device: ash::Device,
}

impl Triangle {
    pub fn new(device: &ash::Device, format: vk::Format) -> Result<Self, vk::Result> {
        let vert = read_spv(&mut Cursor::new(include_bytes!(
            "../../shaders/triangle.vert.spv"
        )))
        .map_err(|_| vk::Result::ERROR_INITIALIZATION_FAILED)?;
        let frag = read_spv(&mut Cursor::new(include_bytes!(
            "../../shaders/triangle.frag.spv"
        )))
        .map_err(|_| vk::Result::ERROR_INITIALIZATION_FAILED)?;

        let mut out = Self {
            handle: vk::Pipeline::null(),
            layout: unsafe {
                device.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default(), None)?
            },
            device: device.clone(),
        };

        unsafe {
            let vert_shader_module = device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&vert), None)?;
            let frag_shader_module = match device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&frag), None)
            {
                Ok(module) => module,
                Err(err) => {
                    device.destroy_shader_module(vert_shader_module, None);
                    return Err(err);
                }
            };

            let stages = [
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::VERTEX)
                    .module(vert_shader_module)
                    .name(c"main"),
                vk::PipelineShaderStageCreateInfo::default()
                    .stage(vk::ShaderStageFlags::FRAGMENT)
                    .module(frag_shader_module)
                    .name(c"main"),
            ];

            let vi = vk::PipelineVertexInputStateCreateInfo::default();
            let ia = vk::PipelineInputAssemblyStateCreateInfo::default()
                .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
            let vp = vk::PipelineViewportStateCreateInfo::default()
                .viewport_count(1)
                .scissor_count(1);
            let rs = vk::PipelineRasterizationStateCreateInfo::default()
                .polygon_mode(vk::PolygonMode::FILL)
                .cull_mode(vk::CullModeFlags::NONE)
                .line_width(1.0);
            let ms = vk::PipelineMultisampleStateCreateInfo::default()
                .rasterization_samples(vk::SampleCountFlags::TYPE_1);
            let attachments = [vk::PipelineColorBlendAttachmentState::default()
                .color_write_mask(vk::ColorComponentFlags::RGBA)];
            let cb = vk::PipelineColorBlendStateCreateInfo::default().attachments(&attachments);
            let states = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
            let ds = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&states);
            let formats = [format];
            let mut rendering =
                vk::PipelineRenderingCreateInfo::default().color_attachment_formats(&formats);
            let infos = [vk::GraphicsPipelineCreateInfo::default()
                .stages(&stages)
                .vertex_input_state(&vi)
                .input_assembly_state(&ia)
                .viewport_state(&vp)
                .rasterization_state(&rs)
                .multisample_state(&ms)
                .color_blend_state(&cb)
                .dynamic_state(&ds)
                .layout(out.layout)
                .push_next(&mut rendering)];
            let result = device.create_graphics_pipelines(vk::PipelineCache::null(), &infos, None);
            device.destroy_shader_module(frag_shader_module, None);
            device.destroy_shader_module(vert_shader_module, None);
            out.handle = match result {
                Ok(pipelines) => pipelines[0],
                Err((pipelines, error)) => {
                    for p in pipelines {
                        if p != vk::Pipeline::null() {
                            device.destroy_pipeline(p, None);
                        }
                    }
                    return Err(error);
                }
            }
        }
        Ok(out)
    }
}

impl Drop for Triangle {
    fn drop(&mut self) {
        unsafe {
            if self.handle != vk::Pipeline::null() {
                self.device.destroy_pipeline(self.handle, None);
            }
            self.device.destroy_pipeline_layout(self.layout, None);
        }
    }
}
