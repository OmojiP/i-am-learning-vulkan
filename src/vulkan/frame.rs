use crate::vulkan::{
    queue::Queue,
    swapchain::{Swapchain, color_range},
};
use ash::{ext::swapchain_colorspace, vk};

pub struct Frame {
    device: ash::Device,
    pool: vk::CommandPool,
    command_buffer: vk::CommandBuffer,
    acquire_semaphore: vk::Semaphore,
    fence: vk::Fence,
    present_semaphores: Vec<vk::Semaphore>,
}

impl Frame {
    pub fn new(
        device: &ash::Device,
        graphics_familiy_index: u32,
        images: usize,
    ) -> Result<Self, vk::Result> {
        let mut frame = Self {
            device: device.clone(),
            pool: vk::CommandPool::null(),
            command_buffer: vk::CommandBuffer::null(),
            acquire_semaphore: vk::Semaphore::null(),
            fence: vk::Fence::null(),
            present_semaphores: Vec::new(),
        };

        unsafe {
            frame.pool = device.create_command_pool(
                &vk::CommandPoolCreateInfo::default().queue_family_index(graphics_familiy_index),
                None,
            )?;
            frame.command_buffer = device.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(frame.pool)
                    .level(vk::CommandBufferLevel::PRIMARY)
                    .command_buffer_count(1),
            )?[0];
            frame.acquire_semaphore =
                device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None)?;
            frame.fence = device.create_fence(
                &vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED),
                None,
            )?;
            for _ in 0..images {
                let present_semaphore =
                    device.create_semaphore(&vk::SemaphoreCreateInfo::default(), None)?;
                frame.present_semaphores.push(present_semaphore);
            }
        }
        Ok(frame)
    }

    pub fn draw(
        &mut self,
        swapchain: &Swapchain,
        queue: &Queue,
        triangle: Option<vk::Pipeline>,
    ) -> Result<bool, vk::Result> {
        let device = &self.device;

        unsafe {
            device.wait_for_fences(&[self.fence], true, std::u64::MAX)?;

            let (image_index, acquire_suboptimal) = match swapchain.loader.acquire_next_image(
                swapchain.handle,
                100_000_000,
                self.acquire_semaphore,
                vk::Fence::null(),
            ) {
                Ok(pair) => pair,
                Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => return Ok(false),
                Err(vk::Result::TIMEOUT | vk::Result::NOT_READY) => return Ok(true),
                Err(err) => return Err(err),
            };

            let i = image_index as usize;
            device.reset_command_pool(self.pool, vk::CommandPoolResetFlags::empty())?;
            device.begin_command_buffer(
                self.command_buffer,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            )?;
            let to_color = vk::ImageMemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                .dst_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                .dst_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)
                .old_layout(vk::ImageLayout::UNDEFINED)
                .new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(swapchain.images[i])
                .subresource_range(color_range());
            device.cmd_pipeline_barrier2(
                self.command_buffer,
                &vk::DependencyInfo::default().image_memory_barriers(&[to_color]),
            );

            let render_area = vk::Rect2D::default()
                .offset(vk::Offset2D { x: 0, y: 0 })
                .extent(swapchain.extent);
            let color = vk::RenderingAttachmentInfo::default()
                .image_view(swapchain.image_views[i])
                .image_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .store_op(vk::AttachmentStoreOp::STORE)
                .clear_value(vk::ClearValue {
                    color: vk::ClearColorValue {
                        float32: [0.03, 0.12, 0.27, 1.0],
                    },
                });
            device.cmd_begin_rendering(
                self.command_buffer,
                &vk::RenderingInfo::default()
                    .render_area(render_area)
                    .layer_count(1)
                    .color_attachments(&[color]),
            );
            if let Some(pipeline) = triangle {
                let viewport = vk::Viewport::default()
                    .x(0.0)
                    .y(0.0)
                    .width(swapchain.extent.width as f32)
                    .height(swapchain.extent.height as f32)
                    .min_depth(0.0)
                    .max_depth(1.0);
                device.cmd_bind_pipeline(
                    self.command_buffer,
                    vk::PipelineBindPoint::GRAPHICS,
                    pipeline,
                );
                device.cmd_set_viewport(self.command_buffer, 0, &[viewport]);
                device.cmd_set_scissor(self.command_buffer, 0, &[render_area]);
                device.cmd_draw(self.command_buffer, 3, 1, 0, 0);
            }
            device.cmd_end_rendering(self.command_buffer);

            let to_present = vk::ImageMemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)
                .src_access_mask(vk::AccessFlags2::COLOR_ATTACHMENT_WRITE)
                .dst_stage_mask(vk::PipelineStageFlags2::NONE)
                .old_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
                .new_layout(vk::ImageLayout::PRESENT_SRC_KHR)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(swapchain.images[i])
                .subresource_range(color_range());
            device.cmd_pipeline_barrier2(
                self.command_buffer,
                &vk::DependencyInfo::default().image_memory_barriers(&[to_present]),
            );
            device.end_command_buffer(self.command_buffer)?;

            let wait = [vk::SemaphoreSubmitInfo::default()
                .semaphore(self.acquire_semaphore)
                .stage_mask(vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT)];
            let command_buffers =
                [vk::CommandBufferSubmitInfo::default().command_buffer(self.command_buffer)];
            let signal = [vk::SemaphoreSubmitInfo::default()
                .semaphore(self.present_semaphores[i])
                .stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)];
            let submits = [vk::SubmitInfo2::default()
                .wait_semaphore_infos(&wait)
                .command_buffer_infos(&command_buffers)
                .signal_semaphore_infos(&signal)];
            device.reset_fences(&[self.fence])?;
            device.queue_submit2(queue.graphics_queue, &submits, self.fence)?;

            let presented = swapchain.loader.queue_present(
                queue.present_queue,
                &vk::PresentInfoKHR::default()
                    .wait_semaphores(&[self.present_semaphores[i]])
                    .swapchains(&[swapchain.handle])
                    .image_indices(&[image_index]),
            );
            match presented {
                Ok(present_suboptimal) => Ok(acquire_suboptimal || present_suboptimal),
                Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => Ok(false),
                Err(err) => Err(err),
            }
        }
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        unsafe {
            for &semaphore in &self.present_semaphores {
                self.device.destroy_semaphore(semaphore, None);
            }

            if self.acquire_semaphore != vk::Semaphore::null() {
                self.device.destroy_semaphore(self.acquire_semaphore, None);
            }
            if self.fence != vk::Fence::null() {
                self.device.destroy_fence(self.fence, None);
            }
            if self.pool != vk::CommandPool::null() {
                self.device.destroy_command_pool(self.pool, None);
            }
        }
    }
}
