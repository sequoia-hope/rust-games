//! The Vulkan way to draw the eyes: a session on a Vulkan device
//! ([`Headset::vulkan`]), and the eyes' swapchain with a render pass that
//! draws both at once, multisampled ([`Eyes`]). The games' GLSL becomes
//! SPIR-V in [`shader`].
//!
//! For a runtime that cannot give a GLES client its images (SteamVR in
//! front of a driver without `GL_EXT_semaphore`: `docs/DECISIONS.md`,
//! D14), and the kind of session every runtime with a Vulkan compositor
//! takes most readily. The device is made as the runtime wants it
//! (`XR_KHR_vulkan_enable2`), with Vulkan 1.1 and its multiview; the
//! Vulkan library is the system's (`libvulkan.so.1`), found as the
//! program starts.
//!
//! A frame, where the GLES loop has `Eyes::acquire` and `release`
//! ([`crate::headset`]):
//!
//! ```ignore
//! let cmd = eyes.acquire()?;      // in the eyes' render pass, cleared
//! // ... the game's draws into `cmd` (viewport and scissor are set) ...
//! eyes.submit()?;
//! eyes.release()?;
//! hs.end_frame(t, Space::Stage, Some((&eyes, &views)))?;
//! ```

pub mod shader;
pub use shader::{clip, header, spirv};

use std::sync::Arc;

use ash::vk::{self, Handle as _};
use openxr as xr;

use crate::headset::{Api, AppInfo, Backing, Headset, Space, e, runtime};
use crate::note;

/// The Vulkan device a session is on, for a game's own buffers and
/// pipelines. Shared ([`Arc`]) by the headset, the eyes and the game's
/// renderer; the last of them to go destroys it, so each must have
/// destroyed what it made on it by then.
pub struct Gpu {
    /// The library, kept loaded.
    pub entry: ash::Entry,
    pub instance: ash::Instance,
    pub physical: vk::PhysicalDevice,
    pub device: ash::Device,
    /// The queue's family, and the queue everything is submitted to.
    pub family: u32,
    pub queue: vk::Queue,
    /// The device's own name ("Adreno (TM) 540").
    pub name: String,
    pub limits: vk::PhysicalDeviceLimits,
    /// Whether the eyes can be drawn coarser toward their edges, and in
    /// what steps (`VK_EXT_fragment_density_map` on images that are not
    /// subsampled, enabled where the device has it).
    pub density: Option<Density>,
    memory: vk::PhysicalDeviceMemoryProperties,
}

/// The sizes, in pixels of the eye, one texel of a density map may stand
/// for.
#[derive(Clone, Copy, Debug)]
pub struct Density {
    pub min_texel: vk::Extent2D,
    pub max_texel: vk::Extent2D,
}

fn v<T>(what: &str, r: Result<T, vk::Result>) -> Result<T, String> {
    r.map_err(|e| format!("{what}: {e:?}"))
}

impl Gpu {
    /// A memory type among `bits` with all of `want`.
    pub fn memory_type(&self, bits: u32, want: vk::MemoryPropertyFlags) -> Option<u32> {
        (0..self.memory.memory_type_count).find(|&i| {
            bits & (1 << i) != 0
                && self.memory.memory_types[i as usize]
                    .property_flags
                    .contains(want)
        })
    }

    /// A buffer the CPU can write, with memory of its own bound to it.
    ///
    /// # Safety
    /// The pair is the caller's to destroy, before the device goes.
    pub unsafe fn buffer(
        &self,
        size: u64,
        usage: vk::BufferUsageFlags,
    ) -> Result<(vk::Buffer, vk::DeviceMemory), String> {
        let d = &self.device;
        unsafe {
            let buffer = v(
                "vkCreateBuffer",
                d.create_buffer(
                    &vk::BufferCreateInfo::default()
                        .size(size.max(1))
                        .usage(usage)
                        .sharing_mode(vk::SharingMode::EXCLUSIVE),
                    None,
                ),
            )?;
            let need = d.get_buffer_memory_requirements(buffer);
            let ty = self
                .memory_type(
                    need.memory_type_bits,
                    vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT,
                )
                .ok_or("no memory the CPU can write")?;
            let memory = v(
                "vkAllocateMemory",
                d.allocate_memory(
                    &vk::MemoryAllocateInfo::default()
                        .allocation_size(need.size)
                        .memory_type_index(ty),
                    None,
                ),
            )?;
            v(
                "vkBindBufferMemory",
                d.bind_buffer_memory(buffer, memory, 0),
            )?;
            Ok((buffer, memory))
        }
    }

    /// `bytes` into a [`Gpu::buffer`]'s memory at `offset`.
    ///
    /// # Safety
    /// `memory` is such a buffer's, at least `offset + bytes.len()` long,
    /// and nothing the GPU is still drawing reads that part.
    pub unsafe fn write(
        &self,
        memory: vk::DeviceMemory,
        offset: u64,
        bytes: &[u8],
    ) -> Result<(), String> {
        if bytes.is_empty() {
            return Ok(());
        }
        unsafe {
            let p = v(
                "vkMapMemory",
                self.device.map_memory(
                    memory,
                    offset,
                    bytes.len() as u64,
                    vk::MemoryMapFlags::empty(),
                ),
            )?;
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), p.cast::<u8>(), bytes.len());
            self.device.unmap_memory(memory);
        }
        Ok(())
    }

    /// A shader module from [`spirv`]'s words.
    ///
    /// # Safety
    /// The caller's to destroy.
    pub unsafe fn shader(&self, words: &[u32]) -> Result<vk::ShaderModule, String> {
        v("vkCreateShaderModule", unsafe {
            self.device
                .create_shader_module(&vk::ShaderModuleCreateInfo::default().code(words), None)
        })
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        // SAFETY: the last owner: the session and all made on the device
        // are gone.
        unsafe {
            let _ = self.device.device_wait_idle();
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}

impl Headset<xr::Vulkan> {
    /// The runtime, a Vulkan device made as it wants one, a session on
    /// it, its spaces and the controllers.
    ///
    /// The runtime is the one the system's OpenXR loader finds (as
    /// [`Headset::new`]); it must offer `XR_KHR_vulkan_enable2`, and the
    /// device Vulkan 1.1 with multiview. The error names what is missing.
    pub fn vulkan(app: AppInfo) -> Result<(Headset<xr::Vulkan>, Arc<Gpu>), String> {
        // SAFETY: the system's OpenXR loader.
        let entry = e("the OpenXR loader (libopenxr_loader.so.1)", unsafe {
            xr::Entry::load(&())
        })?;
        let rt = runtime(&entry, &(), app, Api::Vulkan)?;
        let wants = e(
            "graphics requirements",
            rt.instance.graphics_requirements::<xr::Vulkan>(rt.system),
        )?;
        // SAFETY: the system's Vulkan library, kept in the `Gpu`.
        let vulkan =
            unsafe { ash::Entry::load() }.map_err(|e| format!("Vulkan (libvulkan.so.1): {e}"))?;
        // 1.1 has everything this uses; more only if the runtime insists.
        let least = wants.min_api_version_supported;
        let version = vk::make_api_version(0, 1, 1, 0).max(vk::make_api_version(
            0,
            u32::from(least.major()),
            u32::from(least.minor()),
            0,
        ));
        let name = std::ffi::CString::new(app.name).unwrap_or_default();
        let about = vk::ApplicationInfo::default()
            .application_name(&name)
            .application_version(app.version)
            .engine_name(c"pk_xr")
            .engine_version(1)
            .api_version(version);
        let instance_info = vk::InstanceCreateInfo::default().application_info(&about);
        // SAFETY: the two libraries' ideas of this function are the same C
        // type; the structures are whole and outlive each call; every
        // handle the runtime gives back is the new object's only owner.
        unsafe {
            let get: xr::sys::platform::VkGetInstanceProcAddr =
                std::mem::transmute(vulkan.static_fn().get_instance_proc_addr);
            let raw_instance = e(
                "xrCreateVulkanInstanceKHR",
                rt.instance.create_vulkan_instance(
                    rt.system,
                    get,
                    (&raw const instance_info).cast(),
                ),
            )?
            .map_err(|r| format!("vkCreateInstance: {:?}", vk::Result::from_raw(r)))?;
            let instance = ash::Instance::load(
                vulkan.static_fn(),
                vk::Instance::from_raw(raw_instance as usize as u64),
            );
            let raw_physical = e(
                "xrGetVulkanGraphicsDevice2KHR",
                rt.instance.vulkan_graphics_device(rt.system, raw_instance),
            )?;
            let physical = vk::PhysicalDevice::from_raw(raw_physical as usize as u64);
            let props = instance.get_physical_device_properties(physical);
            let gpu_name = props
                .device_name_as_c_str()
                .map_or_else(|_| "?".into(), |s| s.to_string_lossy().into_owned());
            let has = props.api_version;
            note(&format!(
                "Vulkan {}.{}.{} on {gpu_name}",
                vk::api_version_major(has),
                vk::api_version_minor(has),
                vk::api_version_patch(has)
            ));
            if has < vk::make_api_version(0, 1, 1, 0) {
                return Err(format!("{gpu_name} has no Vulkan 1.1"));
            }
            let mut multiview = vk::PhysicalDeviceMultiviewFeatures::default();
            let mut features = vk::PhysicalDeviceFeatures2::default().push_next(&mut multiview);
            instance.get_physical_device_features2(physical, &mut features);
            if multiview.multiview == vk::FALSE {
                return Err(format!("{gpu_name} has no multiview"));
            }
            let family = instance
                .get_physical_device_queue_family_properties(physical)
                .iter()
                .position(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
                .ok_or("no graphics queue")? as u32;
            let priorities = [1.0];
            let queues = [vk::DeviceQueueCreateInfo::default()
                .queue_family_index(family)
                .queue_priorities(&priorities)];
            let mut multiview = vk::PhysicalDeviceMultiviewFeatures::default().multiview(true);
            // Foveation, where the driver can thin out the fragments of
            // images made the ordinary way (the swapchain's are).
            let density_name = ash::ext::fragment_density_map::NAME;
            let density = instance
                .enumerate_device_extension_properties(physical)
                .unwrap_or_default()
                .iter()
                .any(|x| x.extension_name_as_c_str() == Ok(density_name))
                .then(|| {
                    let mut has = vk::PhysicalDeviceFragmentDensityMapFeaturesEXT::default();
                    let mut features = vk::PhysicalDeviceFeatures2::default().push_next(&mut has);
                    instance.get_physical_device_features2(physical, &mut features);
                    let mut sizes = vk::PhysicalDeviceFragmentDensityMapPropertiesEXT::default();
                    let mut props = vk::PhysicalDeviceProperties2::default().push_next(&mut sizes);
                    instance.get_physical_device_properties2(physical, &mut props);
                    (has.fragment_density_map == vk::TRUE
                        && has.fragment_density_map_non_subsampled_images == vk::TRUE)
                        .then_some(Density {
                            min_texel: sizes.min_fragment_density_texel_size,
                            max_texel: sizes.max_fragment_density_texel_size,
                        })
                })
                .flatten();
            let density_names = [density_name.as_ptr()];
            let mut density_on = vk::PhysicalDeviceFragmentDensityMapFeaturesEXT::default()
                .fragment_density_map(true)
                .fragment_density_map_non_subsampled_images(true);
            let mut device_info = vk::DeviceCreateInfo::default()
                .queue_create_infos(&queues)
                .push_next(&mut multiview);
            if density.is_some() {
                device_info = device_info
                    .enabled_extension_names(&density_names)
                    .push_next(&mut density_on);
            }
            let raw_device = e(
                "xrCreateVulkanDeviceKHR",
                rt.instance.create_vulkan_device(
                    rt.system,
                    get,
                    raw_physical,
                    (&raw const device_info).cast(),
                ),
            )?
            .map_err(|r| format!("vkCreateDevice: {:?}", vk::Result::from_raw(r)))?;
            let device = ash::Device::load(
                instance.fp_v1_0(),
                vk::Device::from_raw(raw_device as usize as u64),
            );
            let gpu = Arc::new(Gpu {
                queue: device.get_device_queue(family, 0),
                memory: instance.get_physical_device_memory_properties(physical),
                entry: vulkan,
                instance,
                physical,
                device,
                family,
                name: gpu_name,
                limits: props.limits,
                density,
            });
            let (session, waiter, stream) = e(
                "xrCreateSession",
                rt.instance.create_session::<xr::Vulkan>(
                    rt.system,
                    &xr::vulkan::SessionCreateInfo {
                        instance: raw_instance,
                        physical_device: raw_physical,
                        device: raw_device,
                        queue_family_index: family,
                        queue_index: 0,
                    },
                ),
            )?;
            let hs = Headset::assemble(
                rt,
                session,
                waiter,
                stream,
                Backing::Vulkan {
                    _device: Arc::clone(&gpu),
                },
            )?;
            Ok((hs, gpu))
        }
    }

    /// Ends the frame: shows the eyes' images drawn for `views`, or nothing
    /// (when the runtime said not to render).
    pub fn end_frame(
        &mut self,
        time: xr::Time,
        space: Space,
        shown: Option<(&Eyes, &[xr::View])>,
    ) -> Result<(), String> {
        self.end_with(
            time,
            space,
            shown.map(|(eyes, views)| (&eyes.swapchain, eyes.w, eyes.h, views)),
        )
    }
}

/// An image the eyes are drawn into before they are the swapchain's: the
/// multisampled colour, the depth. Two layers, one an eye.
struct Target {
    image: vk::Image,
    memory: vk::DeviceMemory,
    view: vk::ImageView,
}

/// How the eyes are made ([`Eyes::new`]). `EyesInfo::default()`, then what
/// differs.
#[derive(Clone, Copy, Debug)]
#[non_exhaustive]
pub struct EyesInfo {
    /// Of the size the headset recommends for an eye's image.
    pub scale: f32,
    /// Samples a pixel: 4, 2 or 1; as many as the device has, at most.
    pub samples: u32,
    /// Foveation, 0 (none) to 3: how soon, away from the middle of an
    /// eye's image, it is drawn at half and then a quarter of its
    /// sharpness each way. Fixed, the same for both eyes. Nothing where
    /// the device cannot ([`Gpu::density`]).
    pub foveation: u32,
    /// [`Eyes::read`] is wanted (a test run's picture): the images must
    /// be made for it.
    pub readable: bool,
}

impl Default for EyesInfo {
    fn default() -> Self {
        EyesInfo {
            scale: 1.0,
            samples: 4,
            foveation: 0,
            readable: false,
        }
    }
}

/// How sharp each way (1, a half, a quarter) a place is drawn at foveation
/// `level`: `r` is how far it is from the middle of the eye's image, 1 at
/// the middle of an edge.
fn sharpness(level: u32, r: f32) -> f32 {
    let (half, quarter) = match level {
        0 => return 1.0,
        1 => (0.65, 1.1),
        2 => (0.5, 0.8),
        _ => (0.4, 0.65),
    };
    if r < half {
        1.0
    } else if r < quarter {
        0.5
    } else {
        0.25
    }
}

/// The eyes' swapchain (one image of two layers a frame, sRGB), and a
/// render pass that draws both layers at once (multiview), multisampled
/// where asked and resolved into the image as the pass ends.
pub struct Eyes {
    pub swapchain: xr::Swapchain<xr::Vulkan>,
    pub w: i32,
    pub h: i32,
    /// The images' format: an sRGB one, RGBA or BGRA as the runtime has.
    pub format: vk::Format,
    /// Samples a pixel, as the game's pipelines must say too.
    pub samples: vk::SampleCountFlags,
    /// The pass every draw is in: a game's pipelines are made for it
    /// (one subpass; a colour attachment and a depth one).
    pub pass: vk::RenderPass,
    views: Vec<vk::ImageView>,
    images: Vec<vk::Image>,
    framebuffers: Vec<vk::Framebuffer>,
    color: Option<Target>,
    depth: Target,
    /// The density map, where the eyes are foveated: one layer, for both.
    density: Option<Target>,
    /// Foveation as it is: 0 where there is none.
    pub foveation: u32,
    pool: vk::CommandPool,
    cmd: vk::CommandBuffer,
    /// For [`Eyes::read`].
    copy: vk::CommandBuffer,
    /// Signalled when the last frame submitted is drawn.
    drawn: vk::Fence,
    current: usize,
    readable: bool,
    /// The last field: the device outlives the rest.
    gpu: Arc<Gpu>,
}

/// The first of these the device can use as a depth attachment.
unsafe fn depth_format(gpu: &Gpu) -> Result<vk::Format, String> {
    [
        vk::Format::X8_D24_UNORM_PACK32,
        vk::Format::D32_SFLOAT,
        vk::Format::D24_UNORM_S8_UINT,
        vk::Format::D16_UNORM,
    ]
    .into_iter()
    .find(|&f| unsafe {
        gpu.instance
            .get_physical_device_format_properties(gpu.physical, f)
            .optimal_tiling_features
            .contains(vk::FormatFeatureFlags::DEPTH_STENCIL_ATTACHMENT)
    })
    .ok_or_else(|| "no depth format".into())
}

fn depth_aspect(f: vk::Format) -> vk::ImageAspectFlags {
    if f == vk::Format::D24_UNORM_S8_UINT {
        vk::ImageAspectFlags::DEPTH | vk::ImageAspectFlags::STENCIL
    } else {
        vk::ImageAspectFlags::DEPTH
    }
}

/// A two-layer image only ever an attachment, its contents never kept.
unsafe fn target(
    gpu: &Gpu,
    (w, h): (u32, u32),
    format: vk::Format,
    samples: vk::SampleCountFlags,
    usage: vk::ImageUsageFlags,
    aspect: vk::ImageAspectFlags,
) -> Result<Target, String> {
    let d = &gpu.device;
    unsafe {
        let image = v(
            "vkCreateImage",
            d.create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(format)
                    .extent(vk::Extent3D {
                        width: w,
                        height: h,
                        depth: 1,
                    })
                    .mip_levels(1)
                    .array_layers(2)
                    .samples(samples)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(usage | vk::ImageUsageFlags::TRANSIENT_ATTACHMENT)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE)
                    .initial_layout(vk::ImageLayout::UNDEFINED),
                None,
            ),
        )?;
        let need = d.get_image_memory_requirements(image);
        // Memory that is never there on a GPU that draws in tiles, where
        // the device has such; else the GPU's own.
        let ty = gpu
            .memory_type(
                need.memory_type_bits,
                vk::MemoryPropertyFlags::LAZILY_ALLOCATED,
            )
            .or_else(|| {
                gpu.memory_type(need.memory_type_bits, vk::MemoryPropertyFlags::DEVICE_LOCAL)
            })
            .or_else(|| gpu.memory_type(need.memory_type_bits, vk::MemoryPropertyFlags::empty()))
            .ok_or("no memory for an attachment")?;
        let memory = v(
            "vkAllocateMemory",
            d.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(need.size)
                    .memory_type_index(ty),
                None,
            ),
        )?;
        v("vkBindImageMemory", d.bind_image_memory(image, memory, 0))?;
        let view = layers(gpu, image, format, aspect)?;
        Ok(Target {
            image,
            memory,
            view,
        })
    }
}

/// The density map for eyes of this size at foveation `level`: how sharp
/// each way every `texel` of them is drawn, filled once.
unsafe fn density_map(
    gpu: &Gpu,
    (w, h): (u32, u32),
    level: u32,
    sizes: Density,
) -> Result<Target, String> {
    let d = &gpu.device;
    // Coarse texels: the rings are wide, and the map small.
    let step = |least: u32, most: u32| most.min(32).max(least).max(1);
    let (mw, mh) = (
        w.div_ceil(step(sizes.min_texel.width, sizes.max_texel.width)),
        h.div_ceil(step(sizes.min_texel.height, sizes.max_texel.height)),
    );
    let mut texels = Vec::with_capacity((mw * mh * 2) as usize);
    for y in 0..mh {
        for x in 0..mw {
            let nx = (x as f32 + 0.5) / mw as f32 * 2.0 - 1.0;
            let ny = (y as f32 + 0.5) / mh as f32 * 2.0 - 1.0;
            let s = (sharpness(level, (nx * nx + ny * ny).sqrt()) * 255.0).round() as u8;
            texels.extend([s, s]);
        }
    }
    let format = vk::Format::R8G8_UNORM;
    let whole = vk::ImageSubresourceRange {
        aspect_mask: vk::ImageAspectFlags::COLOR,
        base_mip_level: 0,
        level_count: 1,
        base_array_layer: 0,
        layer_count: 1,
    };
    unsafe {
        let image = v(
            "vkCreateImage (density map)",
            d.create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(format)
                    .extent(vk::Extent3D {
                        width: mw,
                        height: mh,
                        depth: 1,
                    })
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(
                        vk::ImageUsageFlags::FRAGMENT_DENSITY_MAP_EXT
                            | vk::ImageUsageFlags::TRANSFER_DST,
                    )
                    .sharing_mode(vk::SharingMode::EXCLUSIVE)
                    .initial_layout(vk::ImageLayout::UNDEFINED),
                None,
            ),
        )?;
        let need = d.get_image_memory_requirements(image);
        let ty = gpu
            .memory_type(need.memory_type_bits, vk::MemoryPropertyFlags::DEVICE_LOCAL)
            .or_else(|| gpu.memory_type(need.memory_type_bits, vk::MemoryPropertyFlags::empty()))
            .ok_or("no memory for the density map")?;
        let memory = v(
            "vkAllocateMemory",
            d.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(need.size)
                    .memory_type_index(ty),
                None,
            ),
        )?;
        v("vkBindImageMemory", d.bind_image_memory(image, memory, 0))?;
        let view = v(
            "vkCreateImageView (density map)",
            d.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(image)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(format)
                    .subresource_range(whole),
                None,
            ),
        )?;
        let (staging, staged) =
            gpu.buffer(texels.len() as u64, vk::BufferUsageFlags::TRANSFER_SRC)?;
        gpu.write(staged, 0, &texels)?;
        let pool = v(
            "vkCreateCommandPool",
            d.create_command_pool(
                &vk::CommandPoolCreateInfo::default()
                    .flags(vk::CommandPoolCreateFlags::TRANSIENT)
                    .queue_family_index(gpu.family),
                None,
            ),
        )?;
        let cmd = v(
            "vkAllocateCommandBuffers",
            d.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(pool)
                    .level(vk::CommandBufferLevel::PRIMARY)
                    .command_buffer_count(1),
            ),
        )?[0];
        let moved = |from, to, src, dst| {
            vk::ImageMemoryBarrier::default()
                .old_layout(from)
                .new_layout(to)
                .src_access_mask(src)
                .dst_access_mask(dst)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(image)
                .subresource_range(whole)
        };
        v(
            "vkBeginCommandBuffer",
            d.begin_command_buffer(
                cmd,
                &vk::CommandBufferBeginInfo::default()
                    .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
            ),
        )?;
        d.cmd_pipeline_barrier(
            cmd,
            vk::PipelineStageFlags::TOP_OF_PIPE,
            vk::PipelineStageFlags::TRANSFER,
            vk::DependencyFlags::empty(),
            &[],
            &[],
            &[moved(
                vk::ImageLayout::UNDEFINED,
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                vk::AccessFlags::empty(),
                vk::AccessFlags::TRANSFER_WRITE,
            )],
        );
        d.cmd_copy_buffer_to_image(
            cmd,
            staging,
            image,
            vk::ImageLayout::TRANSFER_DST_OPTIMAL,
            &[vk::BufferImageCopy::default()
                .image_subresource(vk::ImageSubresourceLayers {
                    aspect_mask: vk::ImageAspectFlags::COLOR,
                    mip_level: 0,
                    base_array_layer: 0,
                    layer_count: 1,
                })
                .image_extent(vk::Extent3D {
                    width: mw,
                    height: mh,
                    depth: 1,
                })],
        );
        d.cmd_pipeline_barrier(
            cmd,
            vk::PipelineStageFlags::TRANSFER,
            vk::PipelineStageFlags::FRAGMENT_DENSITY_PROCESS_EXT,
            vk::DependencyFlags::empty(),
            &[],
            &[],
            &[moved(
                vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                vk::ImageLayout::FRAGMENT_DENSITY_MAP_OPTIMAL_EXT,
                vk::AccessFlags::TRANSFER_WRITE,
                vk::AccessFlags::FRAGMENT_DENSITY_MAP_READ_EXT,
            )],
        );
        v("vkEndCommandBuffer", d.end_command_buffer(cmd))?;
        let cmds = [cmd];
        v(
            "vkQueueSubmit",
            d.queue_submit(
                gpu.queue,
                &[vk::SubmitInfo::default().command_buffers(&cmds)],
                vk::Fence::null(),
            ),
        )?;
        v("vkQueueWaitIdle", d.queue_wait_idle(gpu.queue))?;
        d.destroy_command_pool(pool, None);
        d.destroy_buffer(staging, None);
        d.free_memory(staged, None);
        Ok(Target {
            image,
            memory,
            view,
        })
    }
}

/// Both layers of `image`, as an attachment sees them.
unsafe fn layers(
    gpu: &Gpu,
    image: vk::Image,
    format: vk::Format,
    aspect: vk::ImageAspectFlags,
) -> Result<vk::ImageView, String> {
    v("vkCreateImageView", unsafe {
        gpu.device.create_image_view(
            &vk::ImageViewCreateInfo::default()
                .image(image)
                .view_type(vk::ImageViewType::TYPE_2D_ARRAY)
                .format(format)
                .subresource_range(vk::ImageSubresourceRange {
                    aspect_mask: aspect,
                    base_mip_level: 0,
                    level_count: 1,
                    base_array_layer: 0,
                    layer_count: 2,
                }),
            None,
        )
    })
}

impl Eyes {
    /// The eyes' images and their pass, as `info` says.
    pub fn new(hs: &Headset<xr::Vulkan>, gpu: &Arc<Gpu>, info: &EyesInfo) -> Result<Eyes, String> {
        let EyesInfo {
            scale,
            samples,
            foveation,
            readable,
        } = *info;
        let system = e(
            "xrGetSystem",
            hs.instance.system(xr::FormFactor::HEAD_MOUNTED_DISPLAY),
        )?;
        let sizes = e(
            "the eyes' sizes",
            hs.instance.enumerate_view_configuration_views(
                system,
                xr::ViewConfigurationType::PRIMARY_STEREO,
            ),
        )?;
        let first = sizes.first().ok_or("the headset has no eyes")?;
        let size = |x: u32| ((x as f32 * scale) as u32).next_multiple_of(4);
        let (w, h) = (
            size(first.recommended_image_rect_width),
            size(first.recommended_image_rect_height),
        );
        let offered = e(
            "swapchain formats",
            hs.session.enumerate_swapchain_formats(),
        )?;
        let list: Vec<String> = offered.iter().map(|f| f.to_string()).collect();
        note(&format!("swapchain formats (VkFormat): {}", list.join(" ")));
        let format = [vk::Format::R8G8B8A8_SRGB, vk::Format::B8G8R8A8_SRGB]
            .into_iter()
            .find(|f| offered.contains(&(f.as_raw() as u32)))
            .ok_or("the runtime has no 8-bit sRGB swapchain format")?;
        let can =
            gpu.limits.framebuffer_color_sample_counts & gpu.limits.framebuffer_depth_sample_counts;
        let samples = [
            (4, vk::SampleCountFlags::TYPE_4),
            (2, vk::SampleCountFlags::TYPE_2),
        ]
        .into_iter()
        .find(|&(n, flag)| n <= samples && can.contains(flag))
        .map_or(vk::SampleCountFlags::TYPE_1, |(_, flag)| flag);
        let mut usage =
            xr::SwapchainUsageFlags::COLOR_ATTACHMENT | xr::SwapchainUsageFlags::SAMPLED;
        if readable {
            usage |= xr::SwapchainUsageFlags::TRANSFER_SRC;
        }
        let swapchain = e(
            "xrCreateSwapchain",
            hs.session.create_swapchain(&xr::SwapchainCreateInfo {
                create_flags: xr::SwapchainCreateFlags::EMPTY,
                usage_flags: usage,
                format: format.as_raw() as u32,
                sample_count: 1,
                width: w,
                height: h,
                face_count: 1,
                array_size: 2,
                mip_count: 1,
            }),
        )?;
        let images: Vec<vk::Image> = e("the swapchain's images", swapchain.enumerate_images())?
            .into_iter()
            .map(vk::Image::from_raw)
            .collect();
        let d = &gpu.device;
        let multisampled = samples != vk::SampleCountFlags::TYPE_1;
        // SAFETY: the device is alive (the `Arc`); every structure
        // outlives its call; what is made is destroyed in `drop`.
        unsafe {
            let depth_is = depth_format(gpu)?;
            let attachment = |format, samples, store, last| {
                vk::AttachmentDescription::default()
                    .format(format)
                    .samples(samples)
                    .load_op(vk::AttachmentLoadOp::CLEAR)
                    .store_op(store)
                    .stencil_load_op(vk::AttachmentLoadOp::DONT_CARE)
                    .stencil_store_op(vk::AttachmentStoreOp::DONT_CARE)
                    .initial_layout(vk::ImageLayout::UNDEFINED)
                    .final_layout(last)
            };
            // 0: what is drawn into; 1: the depth; 2: the swapchain's
            // image the samples are resolved into, where there are any.
            let mut attachments = vec![
                attachment(
                    format,
                    samples,
                    if multisampled {
                        vk::AttachmentStoreOp::DONT_CARE
                    } else {
                        vk::AttachmentStoreOp::STORE
                    },
                    vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                ),
                attachment(
                    depth_is,
                    samples,
                    vk::AttachmentStoreOp::DONT_CARE,
                    vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL,
                ),
            ];
            if multisampled {
                attachments.push(
                    attachment(
                        format,
                        vk::SampleCountFlags::TYPE_1,
                        vk::AttachmentStoreOp::STORE,
                        vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
                    )
                    .load_op(vk::AttachmentLoadOp::DONT_CARE),
                );
            }
            let color_at = [vk::AttachmentReference::default()
                .attachment(0)
                .layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)];
            let depth_at = vk::AttachmentReference::default()
                .attachment(1)
                .layout(vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL);
            let resolve_at = [vk::AttachmentReference::default()
                .attachment(2)
                .layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)];
            let mut subpass = vk::SubpassDescription::default()
                .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
                .color_attachments(&color_at)
                .depth_stencil_attachment(&depth_at);
            if multisampled {
                subpass = subpass.resolve_attachments(&resolve_at);
            }
            let subpasses = [subpass];
            let stages = vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT
                | vk::PipelineStageFlags::EARLY_FRAGMENT_TESTS;
            let after = [vk::SubpassDependency::default()
                .src_subpass(vk::SUBPASS_EXTERNAL)
                .dst_subpass(0)
                .src_stage_mask(stages)
                .dst_stage_mask(stages)
                .dst_access_mask(
                    vk::AccessFlags::COLOR_ATTACHMENT_WRITE
                        | vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE,
                )];
            // Both eyes: one draw, two layers.
            let both = [0b11u32];
            let mut multiview = vk::RenderPassMultiviewCreateInfo::default()
                .view_masks(&both)
                .correlation_masks(&both);
            // Foveated where asked and the device can: the map is one
            // more attachment, read as the pass begins.
            let density = match gpu.density.filter(|_| foveation > 0) {
                Some(sizes) => Some(density_map(gpu, (w, h), foveation, sizes)?),
                None => None,
            };
            let foveation = if density.is_some() {
                foveation.min(3)
            } else {
                0
            };
            let mapped = vk::ImageLayout::FRAGMENT_DENSITY_MAP_OPTIMAL_EXT;
            let mut with_map = vk::RenderPassFragmentDensityMapCreateInfoEXT::default()
                .fragment_density_map_attachment(
                    vk::AttachmentReference::default()
                        .attachment(attachments.len() as u32)
                        .layout(mapped),
                );
            if density.is_some() {
                attachments.push(
                    vk::AttachmentDescription::default()
                        .format(vk::Format::R8G8_UNORM)
                        .samples(vk::SampleCountFlags::TYPE_1)
                        .load_op(vk::AttachmentLoadOp::LOAD)
                        .store_op(vk::AttachmentStoreOp::DONT_CARE)
                        .stencil_load_op(vk::AttachmentLoadOp::DONT_CARE)
                        .stencil_store_op(vk::AttachmentStoreOp::DONT_CARE)
                        .initial_layout(mapped)
                        .final_layout(mapped),
                );
            }
            let mut pass_info = vk::RenderPassCreateInfo::default()
                .attachments(&attachments)
                .subpasses(&subpasses)
                .dependencies(&after)
                .push_next(&mut multiview);
            if density.is_some() {
                pass_info = pass_info.push_next(&mut with_map);
            }
            let pass = v("vkCreateRenderPass", d.create_render_pass(&pass_info, None))?;
            let color = if multisampled {
                Some(target(
                    gpu,
                    (w, h),
                    format,
                    samples,
                    vk::ImageUsageFlags::COLOR_ATTACHMENT,
                    vk::ImageAspectFlags::COLOR,
                )?)
            } else {
                None
            };
            let depth = target(
                gpu,
                (w, h),
                depth_is,
                samples,
                vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT,
                depth_aspect(depth_is),
            )?;
            let mut views = Vec::new();
            let mut framebuffers = Vec::new();
            for &image in &images {
                let view = layers(gpu, image, format, vk::ImageAspectFlags::COLOR)?;
                views.push(view);
                let mut attached: Vec<vk::ImageView> = match &color {
                    Some(c) => vec![c.view, depth.view, view],
                    None => vec![view, depth.view],
                };
                attached.extend(density.as_ref().map(|m| m.view));
                framebuffers.push(v(
                    "vkCreateFramebuffer",
                    d.create_framebuffer(
                        &vk::FramebufferCreateInfo::default()
                            .render_pass(pass)
                            .attachments(&attached)
                            .width(w)
                            .height(h)
                            // The views are the pass's, not the framebuffer's.
                            .layers(1),
                        None,
                    ),
                )?);
            }
            let pool = v(
                "vkCreateCommandPool",
                d.create_command_pool(
                    &vk::CommandPoolCreateInfo::default()
                        .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER)
                        .queue_family_index(gpu.family),
                    None,
                ),
            )?;
            let buffers = v(
                "vkAllocateCommandBuffers",
                d.allocate_command_buffers(
                    &vk::CommandBufferAllocateInfo::default()
                        .command_pool(pool)
                        .level(vk::CommandBufferLevel::PRIMARY)
                        .command_buffer_count(2),
                ),
            )?;
            let drawn = v(
                "vkCreateFence",
                d.create_fence(
                    &vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED),
                    None,
                ),
            )?;
            note(&format!(
                "the eyes are drawn with Vulkan: multiview, {} a pixel, {format:?}, depth {depth_is:?}, {}",
                match samples {
                    vk::SampleCountFlags::TYPE_4 => "4 samples",
                    vk::SampleCountFlags::TYPE_2 => "2 samples",
                    _ => "1 sample",
                },
                match (foveation, gpu.density) {
                    (0, None) => "no foveation (the device has none)".to_string(),
                    (0, Some(_)) => "no foveation".to_string(),
                    (level, _) => format!("foveation {level}"),
                }
            ));
            Ok(Eyes {
                swapchain,
                w: w as i32,
                h: h as i32,
                format,
                samples,
                pass,
                views,
                images,
                framebuffers,
                color,
                depth,
                density,
                foveation,
                pool,
                cmd: buffers[0],
                copy: buffers[1],
                drawn,
                current: 0,
                readable,
                gpu: Arc::clone(gpu),
            })
        }
    }

    /// The device the eyes are on.
    pub fn gpu(&self) -> &Arc<Gpu> {
        &self.gpu
    }

    /// The next image, and the commands of its frame: begun, in the eyes'
    /// pass, both layers cleared (clear colour, far depth), the viewport
    /// and the scissor set to the whole image. The game records its draws
    /// and calls [`Eyes::submit`].
    ///
    /// When this returns the GPU has finished the frame before: what that
    /// frame drew from may be changed or destroyed.
    pub fn acquire(&mut self) -> Result<vk::CommandBuffer, String> {
        self.current = e("xrAcquireSwapchainImage", self.swapchain.acquire_image())? as usize;
        e(
            "xrWaitSwapchainImage",
            self.swapchain.wait_image(xr::Duration::INFINITE),
        )?;
        let d = &self.gpu.device;
        let whole = vk::Rect2D {
            offset: vk::Offset2D { x: 0, y: 0 },
            extent: vk::Extent2D {
                width: self.w as u32,
                height: self.h as u32,
            },
        };
        let mut clear = vec![
            vk::ClearValue {
                color: vk::ClearColorValue { float32: [0.0; 4] },
            },
            vk::ClearValue {
                depth_stencil: vk::ClearDepthStencilValue {
                    depth: 1.0,
                    stencil: 0,
                },
            },
        ];
        if self.color.is_some() {
            clear.push(vk::ClearValue::default());
        }
        // SAFETY: the device is alive; the buffer is this pool's and not
        // in use once the fence is signalled.
        unsafe {
            v(
                "vkWaitForFences",
                d.wait_for_fences(&[self.drawn], true, u64::MAX),
            )?;
            v(
                "vkBeginCommandBuffer",
                d.begin_command_buffer(
                    self.cmd,
                    &vk::CommandBufferBeginInfo::default()
                        .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
                ),
            )?;
            d.cmd_begin_render_pass(
                self.cmd,
                &vk::RenderPassBeginInfo::default()
                    .render_pass(self.pass)
                    .framebuffer(self.framebuffers[self.current])
                    .render_area(whole)
                    .clear_values(&clear),
                vk::SubpassContents::INLINE,
            );
            d.cmd_set_viewport(
                self.cmd,
                0,
                &[vk::Viewport {
                    x: 0.0,
                    y: 0.0,
                    width: self.w as f32,
                    height: self.h as f32,
                    min_depth: 0.0,
                    max_depth: 1.0,
                }],
            );
            d.cmd_set_scissor(self.cmd, 0, &[whole]);
        }
        Ok(self.cmd)
    }

    /// Ends the pass and gives the frame's commands to the GPU.
    pub fn submit(&mut self) -> Result<(), String> {
        let d = &self.gpu.device;
        // SAFETY: after `acquire`: the pass is open on this buffer.
        unsafe {
            d.cmd_end_render_pass(self.cmd);
            v("vkEndCommandBuffer", d.end_command_buffer(self.cmd))?;
            v("vkResetFences", d.reset_fences(&[self.drawn]))?;
            let cmds = [self.cmd];
            v(
                "vkQueueSubmit",
                d.queue_submit(
                    self.gpu.queue,
                    &[vk::SubmitInfo::default().command_buffers(&cmds)],
                    self.drawn,
                ),
            )
        }
    }

    /// Gives the image back to the runtime, for [`Headset::end_frame`].
    pub fn release(&mut self) -> Result<(), String> {
        e("xrReleaseSwapchainImage", self.swapchain.release_image())
    }

    /// The pixels of eye `i` (0 left, 1 right) of the frame just
    /// submitted, as the compositor will get them: RGBA, the top row
    /// first. Between [`Eyes::submit`] and [`Eyes::release`], and only
    /// with eyes made `readable`.
    pub fn read(&mut self, i: usize) -> Result<Vec<u8>, String> {
        if !self.readable {
            return Err("the eyes were not made to be read".into());
        }
        let gpu = &self.gpu;
        let d = &gpu.device;
        let image = *self.images.get(self.current).ok_or("no image to read")?;
        let (w, h) = (self.w as u32, self.h as u32);
        let bytes = u64::from(w) * u64::from(h) * 4;
        let layer = vk::ImageSubresourceRange {
            aspect_mask: vk::ImageAspectFlags::COLOR,
            base_mip_level: 0,
            level_count: 1,
            base_array_layer: i.min(1) as u32,
            layer_count: 1,
        };
        let moved = |from, to, src, dst| {
            vk::ImageMemoryBarrier::default()
                .old_layout(from)
                .new_layout(to)
                .src_access_mask(src)
                .dst_access_mask(dst)
                .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                .image(image)
                .subresource_range(layer)
        };
        let (attachment, source) = (
            vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
            vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
        );
        // SAFETY: the frame is drawn (the fence); the image is ours until
        // `release`; the buffer is destroyed here.
        let mut px = unsafe {
            v(
                "vkWaitForFences",
                d.wait_for_fences(&[self.drawn], true, u64::MAX),
            )?;
            let (buffer, memory) = gpu.buffer(bytes, vk::BufferUsageFlags::TRANSFER_DST)?;
            v(
                "vkBeginCommandBuffer",
                d.begin_command_buffer(
                    self.copy,
                    &vk::CommandBufferBeginInfo::default()
                        .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
                ),
            )?;
            d.cmd_pipeline_barrier(
                self.copy,
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                vk::PipelineStageFlags::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[moved(
                    attachment,
                    source,
                    vk::AccessFlags::COLOR_ATTACHMENT_WRITE,
                    vk::AccessFlags::TRANSFER_READ,
                )],
            );
            d.cmd_copy_image_to_buffer(
                self.copy,
                image,
                source,
                buffer,
                &[vk::BufferImageCopy::default()
                    .image_subresource(vk::ImageSubresourceLayers {
                        aspect_mask: vk::ImageAspectFlags::COLOR,
                        mip_level: 0,
                        base_array_layer: i.min(1) as u32,
                        layer_count: 1,
                    })
                    .image_extent(vk::Extent3D {
                        width: w,
                        height: h,
                        depth: 1,
                    })],
            );
            d.cmd_pipeline_barrier(
                self.copy,
                vk::PipelineStageFlags::TRANSFER,
                vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[moved(
                    source,
                    attachment,
                    vk::AccessFlags::TRANSFER_READ,
                    vk::AccessFlags::COLOR_ATTACHMENT_WRITE,
                )],
            );
            v("vkEndCommandBuffer", d.end_command_buffer(self.copy))?;
            let cmds = [self.copy];
            v(
                "vkQueueSubmit",
                d.queue_submit(
                    gpu.queue,
                    &[vk::SubmitInfo::default().command_buffers(&cmds)],
                    vk::Fence::null(),
                ),
            )?;
            v("vkQueueWaitIdle", d.queue_wait_idle(gpu.queue))?;
            let p = v(
                "vkMapMemory",
                d.map_memory(memory, 0, bytes, vk::MemoryMapFlags::empty()),
            )?;
            let px = std::slice::from_raw_parts(p.cast::<u8>(), bytes as usize).to_vec();
            d.unmap_memory(memory);
            d.destroy_buffer(buffer, None);
            d.free_memory(memory, None);
            px
        };
        if self.format == vk::Format::B8G8R8A8_SRGB {
            for p in px.as_chunks_mut::<4>().0 {
                p.swap(0, 2);
            }
        }
        Ok(px)
    }
}

impl Drop for Eyes {
    fn drop(&mut self) {
        let d = &self.gpu.device;
        // SAFETY: all of it is this object's, and the GPU is done with it.
        unsafe {
            let _ = d.device_wait_idle();
            for &f in &self.framebuffers {
                d.destroy_framebuffer(f, None);
            }
            for &view in &self.views {
                d.destroy_image_view(view, None);
            }
            for t in self
                .color
                .iter()
                .chain(std::iter::once(&self.depth))
                .chain(&self.density)
            {
                d.destroy_image_view(t.view, None);
                d.destroy_image(t.image, None);
                d.free_memory(t.memory, None);
            }
            d.destroy_render_pass(self.pass, None);
            d.destroy_fence(self.drawn, None);
            d.destroy_command_pool(self.pool, None);
        }
    }
}
