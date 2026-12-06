use ash::vk;

use crate::{
    vk_engine::VkEngineError,
    vulkan::{self, surface},
};

pub struct PhysicalDevice {
    pub handle: ash::vk::PhysicalDevice,
}

impl PhysicalDevice {
    pub fn new(
        instance: &vulkan::instance::VkInstance,
        surface: &vulkan::surface::Surface,
    ) -> Result<Self, VkEngineError> {
        unsafe {
            instance
                .handle
                .enumerate_physical_devices()
                .map_err(VkEngineError::VulkanInstance)
                .and_then(|devices| {
                    for device in devices.iter() {
                        if Self::is_device_suitable(&instance.handle, &surface, device) {
                            return Ok(Self { handle: *device });
                        }
                    }
                    Err(VkEngineError::VulkanInstance(
                        ash::vk::Result::ERROR_INITIALIZATION_FAILED,
                    ))
                })
        }
    }

    fn is_device_suitable(
        instance: &ash::Instance,
        surface: &vulkan::surface::Surface,
        device: &vk::PhysicalDevice,
    ) -> bool {
        // デバイス選択の基準に使用できる情報を取得
        unsafe {
            let device_properties = instance.get_physical_device_properties(*device);
            // APIバージョンが1.3以上であることを確認
            if device_properties.api_version < ash::vk::API_VERSION_1_3 {
                return false;
            }
        }

        // デバイスの機能を取得
        let mut device_features = vk::PhysicalDeviceVulkan13Features::default();
        let mut query = vk::PhysicalDeviceFeatures2::default().push_next(&mut device_features);
        unsafe {
            instance.get_physical_device_features2(*device, &mut query);
        }
        // dynamic_renderingとsynchronization2がサポートされていることを確認
        if device_features.dynamic_rendering != vk::TRUE
            || device_features.synchronization2 != vk::TRUE
        {
            return false;
        }

        // 必要な拡張機能をサポートしているかどうかを確認
        let extensions_supported = Self::check_device_extension_support(instance, device);

        // GRAPHICS, PRESENTキューが使用可能かどうかを確認
        let queue_family_indices = vulkan::queue_families::QueueFamilyIndices::find_queue_families(
            instance, surface, device,
        );
        return queue_family_indices.is_complete() && extensions_supported;
    }

    fn check_device_extension_support(
        instance: &ash::Instance,
        device: &vk::PhysicalDevice,
    ) -> bool {
        // 利用可能な拡張機能
        let available_extensions = unsafe {
            instance
                .enumerate_device_extension_properties(*device)
                .expect("Failed to get device extension properties.")
        };

        // 利用可能な拡張機能の中に必要な拡張機能が含まれているかどうかを確認
        REQUIRED_DEVICE_EXTENSIONS.iter().all(|required| {
            available_extensions.iter().any(|available| {
                let available_name =
                    unsafe { std::ffi::CStr::from_ptr(available.extension_name.as_ptr()) };

                *required == available_name
            })
        })
    }
}

// 必要なデバイス拡張機能
pub const REQUIRED_DEVICE_EXTENSIONS: [&std::ffi::CStr; 1] = [ash::khr::swapchain::NAME];
