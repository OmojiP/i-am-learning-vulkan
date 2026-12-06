use ash::vk;

use crate::vulkan::{
    instance::VkInstance, logical_devices::LogicalDevice, physical_device::PhysicalDevice,
    queue_families::QueueFamilyIndices, surface, swapchain,
};

pub struct Swapchain {
    pub loader: ash::khr::swapchain::Device,
    pub handle: vk::SwapchainKHR,
    pub images: Vec<vk::Image>,
    pub image_views: Vec<vk::ImageView>,
    pub format: vk::Format,
    pub extent: vk::Extent2D,
    device: ash::Device,
}

impl Swapchain {
    pub fn new(
        instance: &VkInstance,
        logical_device: &LogicalDevice,
        physical_device: &PhysicalDevice,
        surface: &surface::Surface,
        queue_family_indices: &QueueFamilyIndices,
        window: &sdl2::video::Window,
    ) -> Result<Self, vk::Result> {
        let surface_loader = &surface.surface_loader;
        let physical_handle = physical_device.handle;
        let surface_handle = surface.handle;

        let (capabilities, formats, present_modes) = unsafe {
            (
                surface_loader
                    .get_physical_device_surface_capabilities(physical_handle, surface_handle)?,
                surface_loader
                    .get_physical_device_surface_formats(physical_handle, surface_handle)?,
                surface_loader
                    .get_physical_device_surface_present_modes(physical_handle, surface_handle)?,
            )
        };

        // formatはB8G8R8A8_SRGBで、color_spaceはSRGB_NONLINEARを優先して選択
        let format = formats
            .iter()
            .copied()
            .find(|f| {
                f.format == vk::Format::B8G8R8A8_SRGB
                    && f.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR
            })
            .or_else(|| formats.first().copied())
            .ok_or(vk::Result::ERROR_FORMAT_NOT_SUPPORTED)?;

        // present_modeはMAILBOXを優先して選択、なければFIFOを使用
        let present_mode = if present_modes.contains(&vk::PresentModeKHR::MAILBOX) {
            vk::PresentModeKHR::MAILBOX
        } else {
            vk::PresentModeKHR::FIFO
        };

        let (width, height) = window.vulkan_drawable_size();
        if width == 0 || height == 0 {
            return Err(vk::Result::ERROR_OUT_OF_DATE_KHR);
        }

        let extent = if capabilities.current_extent.width != u32::MAX {
            capabilities.current_extent
        } else {
            vk::Extent2D {
                width: width.clamp(
                    capabilities.min_image_extent.width,
                    capabilities.max_image_extent.width,
                ),
                height: height.clamp(
                    capabilities.min_image_extent.height,
                    capabilities.max_image_extent.height,
                ),
            }
        };

        let mut image_count = capabilities.min_image_count.saturating_add(1);
        if capabilities.max_image_count != 0 {
            image_count = image_count.min(capabilities.max_image_count);
        }

        let alpha = [
            vk::CompositeAlphaFlagsKHR::OPAQUE,
            vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED,
            vk::CompositeAlphaFlagsKHR::POST_MULTIPLIED,
            vk::CompositeAlphaFlagsKHR::INHERIT,
        ]
        .into_iter()
        .find(|&alpha| capabilities.supported_composite_alpha.contains(alpha))
        .ok_or(vk::Result::ERROR_INITIALIZATION_FAILED)?;

        let image_usage_flags = vk::ImageUsageFlags::COLOR_ATTACHMENT;
        if !capabilities
            .supported_usage_flags
            .contains(image_usage_flags)
        {
            return Err(vk::Result::ERROR_FORMAT_NOT_SUPPORTED);
        }

        let families = [
            queue_family_indices
                .graphics_family
                .ok_or(vk::Result::ERROR_INITIALIZATION_FAILED)?,
            queue_family_indices
                .present_family
                .ok_or(vk::Result::ERROR_INITIALIZATION_FAILED)?,
        ];

        let info = vk::SwapchainCreateInfoKHR::default()
            .surface(surface_handle)
            .min_image_count(image_count)
            .image_format(format.format)
            .image_color_space(format.color_space)
            .image_extent(extent)
            .image_array_layers(1)
            .image_usage(image_usage_flags)
            .pre_transform(capabilities.current_transform)
            .composite_alpha(alpha)
            .present_mode(present_mode)
            .clipped(true);

        // queue_family_indicesが同じ場合はEXCLUSIVE、異なる場合はCONCURRENTを使用
        let info = if families[0] == families[1] {
            info.image_sharing_mode(vk::SharingMode::EXCLUSIVE)
        } else {
            info.image_sharing_mode(vk::SharingMode::CONCURRENT)
                .queue_family_indices(&families)
        };

        let swapchain_loader =
            ash::khr::swapchain::Device::new(&instance.handle, &logical_device.handle);
        let swapchain_handle = unsafe { swapchain_loader.create_swapchain(&info, None)? };
        let mut swapchain = Self {
            loader: swapchain_loader,
            handle: swapchain_handle,
            images: Vec::new(),
            image_views: Vec::new(),
            format: format.format,
            extent,
            device: logical_device.handle.clone(),
        };
        swapchain.images = unsafe { swapchain.loader.get_swapchain_images(swapchain.handle)? };

        for &image in &swapchain.images {
            let view_info = vk::ImageViewCreateInfo::default()
                .image(image)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(swapchain.format)
                .subresource_range(color_range());
            swapchain
                .image_views
                .push(unsafe { swapchain.device.create_image_view(&view_info, None)? });
        }

        Ok(swapchain)
    }
}

pub fn color_range() -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange::default()
        .aspect_mask(vk::ImageAspectFlags::COLOR)
        .base_mip_level(0)
        .level_count(1)
        .base_array_layer(0)
        .layer_count(1)
}

impl Drop for Swapchain {
    fn drop(&mut self) {
        unsafe {
            for &image_view in self.image_views.iter() {
                self.device.destroy_image_view(image_view, None);
            }
            self.loader.destroy_swapchain(self.handle, None);
        }
    }
}
