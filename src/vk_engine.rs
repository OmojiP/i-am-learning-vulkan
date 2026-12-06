use ash::vk::{self};
use sdl2::event::{Event, WindowEvent};
use std::time::Duration;

use crate::vulkan::{self, debug::DebugMessenger, instance::VkInstance};

#[derive(Debug)]
pub enum VkEngineError {
    SdlInit(String),
    SdlVideoInit(String),
    SdlCreateWindow(String),
    WindowCreation(String),
    VulkanExtension(String),
    VulkanEntry(ash::LoadingError),
    VulkanInstance(ash::vk::Result),
    ValidationLayerNotFound(),
    Swapchain(vk::Result),
    Render(vk::Result),
}

enum LoopResult {
    None,
    Continue,
    Break,
}

pub struct VkEngine {
    pub frame_number: u32,
    pub stop_rendering: bool,
    pub window_extent: vk::Extent2D,

    triangle: vulkan::triangle::Triangle,
    frame: vulkan::frame::Frame,
    swapchain: vulkan::swapchain::Swapchain,

    queue: vulkan::queue::Queue,
    queue_families: vulkan::queue_families::QueueFamilyIndices,
    physical_device: vulkan::physical_device::PhysicalDevice,

    logical_device: vulkan::logical_devices::LogicalDevice,

    surface: vulkan::surface::Surface,

    // フィールドは宣言順に破棄されるので、Vulkanオブジェクトは
    // 作成と逆順（debug_messenger -> instance -> entry）に並べる。
    // entryを先に破棄するとvulkan-1.dllがアンロードされ、
    // その後のdestroy_*呼び出しがアクセス違反になる。
    // Debug Messenger
    debug_messenger: Option<DebugMessenger>,
    instance: VkInstance,
    entry: ash::Entry,

    pub window: sdl2::video::Window,
    video_subsystem: sdl2::VideoSubsystem,
    sdl_context: sdl2::Sdl,
}

impl VkEngine {
    pub fn init() -> Result<VkEngine, VkEngineError> {
        // SDLの初期化
        let sdl_context = sdl2::init().map_err(VkEngineError::SdlInit)?;
        let video_subsystem = sdl_context.video().map_err(VkEngineError::SdlVideoInit)?;

        let window_extent = vk::Extent2D {
            width: 800,
            height: 600,
        };

        let window = video_subsystem
            .window("Vulkan Engine", window_extent.width, window_extent.height)
            .position_centered()
            .vulkan()
            .build()
            .map_err(|err| VkEngineError::WindowCreation(err.to_string()))?;

        let entry = unsafe { ash::Entry::load().map_err(VkEngineError::VulkanEntry)? };

        // create Vulkan instance
        let instance = vulkan::instance::VkInstance::new(&window, &entry)?;

        // setupDebugMessenger
        let debug_messenger = if vulkan::instance::ENABLE_VALIDATION_LAYERS {
            Some(DebugMessenger::new(&entry, &instance)?)
        } else {
            None
        };

        let surface = vulkan::surface::Surface::new(&entry, &instance, &window)?;

        // pick Physical Device
        let physical_device = vulkan::physical_device::PhysicalDevice::new(&instance, &surface)?;

        let queue_families = vulkan::queue_families::QueueFamilyIndices::find_queue_families(
            &instance.handle,
            &surface,
            &physical_device.handle,
        );

        // create Logical Device
        let logical_device = vulkan::logical_devices::LogicalDevice::new(
            &instance,
            &queue_families,
            &physical_device,
        )?;

        let queue = vulkan::queue::Queue::new(&logical_device, &queue_families)?;

        let swapchain = vulkan::swapchain::Swapchain::new(
            &instance,
            &logical_device,
            &physical_device,
            &surface,
            &queue_families,
            &window,
        )
        .map_err(VkEngineError::Swapchain)?;

        eprintln!(
            "swapchain: {:?}, {}x{}, {} images",
            swapchain.format,
            swapchain.extent.width,
            swapchain.extent.height,
            swapchain.images.len()
        );

        let graphics_familiy = queue_families.graphics_family.ok_or(VkEngineError::Render(
            vk::Result::ERROR_INITIALIZATION_FAILED,
        ))?;
        let frame = vulkan::frame::Frame::new(
            &logical_device.handle,
            graphics_familiy,
            swapchain.images.len(),
        )
        .map_err(VkEngineError::Render)?;

        let triangle = vulkan::triangle::Triangle::new(&logical_device.handle, swapchain.format)
            .map_err(VkEngineError::Render)?;

        Ok(VkEngine {
            frame_number: 0,
            stop_rendering: false,
            window_extent: window_extent,

            sdl_context: sdl_context,
            video_subsystem: video_subsystem,
            window: window,

            triangle: triangle,
            frame: frame,
            swapchain: swapchain,
            queue: queue,

            logical_device: logical_device,
            queue_families: queue_families,
            physical_device: physical_device,

            surface: surface,

            debug_messenger: debug_messenger,
            instance: instance,
            entry: entry,
        })
    }

    pub fn draw(&mut self, b_quit: bool) -> Result<LoopResult, VkEngineError> {
        if b_quit {
            return Ok(LoopResult::Break);
        }
        let (width, height) = self.window.vulkan_drawable_size();
        if width == 0 || height == 0 {
            std::thread::sleep(Duration::from_millis(100));
            return Ok(LoopResult::Continue);
        }

        let recreate = self
            .frame
            .draw(&self.swapchain, &self.queue, Some(self.triangle.handle))
            .map_err(VkEngineError::Render)?;
        if recreate {
            eprintln!("Swapchain の再作成が必要です。今回は再作成せずに終了します。");
            return Ok(LoopResult::Break);
        }
        Ok(LoopResult::None)
    }

    pub fn run(&mut self) -> Result<(), VkEngineError> {
        let mut event_pump = self
            .sdl_context
            .event_pump()
            .map_err(|err| VkEngineError::SdlInit(err.to_string()))?;
        let mut b_quit: bool = false;

        // Main loop
        while !b_quit {
            while let Some(event) = event_pump.poll_event() {
                match event {
                    Event::Quit { .. } => {
                        b_quit = true;
                    }
                    Event::Window { win_event, .. } => {
                        // Handle window events
                        match win_event {
                            WindowEvent::Minimized => {
                                self.stop_rendering = true;
                            }
                            WindowEvent::Restored => {
                                self.stop_rendering = false;
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }

            if self.stop_rendering {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }

            match self.draw(b_quit) {
                Ok(LoopResult::Break) => break,
                Ok(LoopResult::Continue) => continue,
                Ok(LoopResult::None) => {}
                Err(e) => return Err(e),
            }
        }

        Ok(())
    }
}

// cleanupの代わり
impl Drop for VkEngine {
    fn drop(&mut self) {
        if let Err(err) = unsafe { self.logical_device.handle.device_wait_idle() } {
            eprintln!("device_wait_idle: {err:?}");
        }
    }
}
