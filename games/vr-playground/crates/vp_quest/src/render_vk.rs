//! The renderer on Vulkan: [`crate::render`]'s frame, from the same GLSL
//! and the same [`Frame`], drawn into both of a headset's eyes at once
//! through `pk_xr::vulkan`. For a runtime that takes no GLES client
//! (SteamVR on a Quest 1 with SteamOS).
//!
//! What differs from the GLES one is where things live: the frame's
//! uniforms in one buffer behind a descriptor set, what an item is told in
//! push constants, four pipelines where GLES flips switches (the sky; the
//! solid things; an opening's plug, which writes depth alone; the
//! see-through things), and every mesh in a few large buffers.

use std::sync::Arc;

use glam::Vec3;
use pk_xr::ash::vk;
use pk_xr::vulkan::{Eyes, Gpu};

use crate::mesh::{Mesh, Vertex};
use crate::render::{
    CULL_DISTANCE, FRAME_FLOATS, Frame, Item, MeshId, MeshStore, Portal, RenderStats, SKY, WORLD,
    frame_data, vulkan_source,
};

fn v<T>(what: &str, r: Result<T, vk::Result>) -> Result<T, String> {
    r.map_err(|e| format!("{what}: {e:?}"))
}

/// What an item is told (`Item` in `glsl/common.glsl`): a mat4, a vec3
/// with a float in its last place, a vec4.
const ITEM_BYTES: usize = 96;

/// A block is at least this large: the meshes of a level are a few of
/// them, not an allocation each.
const BLOCK: u64 = 4 << 20;
/// Every mesh starts on a multiple of this.
const ALIGN: u64 = 16;

/// A large buffer meshes are cut from, the CPU's view of it open for good.
struct Block {
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    at: *mut u8,
    size: u64,
    /// What is not in use: (offset, size), in order, never touching.
    free: Vec<(u64, u64)>,
}

impl Block {
    fn take(&mut self, size: u64) -> Option<u64> {
        let k = self.free.iter().position(|&(_, n)| n >= size)?;
        let (at, n) = self.free[k];
        if n == size {
            self.free.remove(k);
        } else {
            self.free[k] = (at + size, n - size);
        }
        Some(at)
    }

    fn give(&mut self, at: u64, size: u64) {
        let k = self.free.partition_point(|&(o, _)| o < at);
        self.free.insert(k, (at, size));
        // With the one after, then the one before.
        if k + 1 < self.free.len() && self.free[k].0 + self.free[k].1 == self.free[k + 1].0 {
            self.free[k].1 += self.free.remove(k + 1).1;
        }
        if k > 0 && self.free[k - 1].0 + self.free[k - 1].1 == self.free[k].0 {
            self.free[k - 1].1 += self.free.remove(k).1;
        }
    }
}

/// A mesh on the GPU: its vertices, then its indices, in a block.
#[derive(Clone, Copy)]
struct Placed {
    block: usize,
    at: u64,
    size: u64,
    indices_at: u64,
    count: u32,
}

pub struct VkRenderer {
    layout: vk::PipelineLayout,
    set_layout: vk::DescriptorSetLayout,
    pool: vk::DescriptorPool,
    set: vk::DescriptorSet,
    sky: vk::Pipeline,
    solid: vk::Pipeline,
    plug: vk::Pipeline,
    glass: vk::Pipeline,
    /// The frame's uniforms.
    frame: (vk::Buffer, vk::DeviceMemory),
    blocks: Vec<Block>,
    meshes: Vec<Placed>,
    /// Replaced meshes, still drawn from by the frame in flight: given
    /// back at the next draw.
    old: Vec<Placed>,
    /// The last field: the device outlives the rest.
    gpu: Arc<Gpu>,
}

/// What the four pipelines differ in.
struct Way {
    world: bool,
    cull: bool,
    depth_test: bool,
    depth_write: bool,
    color: bool,
    blend: bool,
}

impl VkRenderer {
    /// The pipelines, for these eyes' pass.
    pub fn new(eyes: &Eyes) -> Result<VkRenderer, String> {
        let gpu = Arc::clone(eyes.gpu());
        let d = &gpu.device;
        let module = |name: &str, vertex: bool, body: &str| {
            let words = pk_xr::vulkan::spirv(name, vertex, &vulkan_source(vertex, body))?;
            // SAFETY: destroyed below, once the pipelines are made.
            unsafe { gpu.shader(&words) }
        };
        let stages = vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT;
        // SAFETY: the device is alive (the `Arc`); every structure
        // outlives its call; what is made is destroyed in `drop`.
        unsafe {
            let world = [
                module("world", true, WORLD[0])?,
                module("world", false, WORLD[1])?,
            ];
            let sky = [module("sky", true, SKY[0])?, module("sky", false, SKY[1])?];
            let bindings = [vk::DescriptorSetLayoutBinding::default()
                .binding(0)
                .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER)
                .descriptor_count(1)
                .stage_flags(stages)];
            let set_layout = v(
                "vkCreateDescriptorSetLayout",
                d.create_descriptor_set_layout(
                    &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                    None,
                ),
            )?;
            let set_layouts = [set_layout];
            let pushed = [vk::PushConstantRange::default()
                .stage_flags(stages)
                .offset(0)
                .size(ITEM_BYTES as u32)];
            let layout = v(
                "vkCreatePipelineLayout",
                d.create_pipeline_layout(
                    &vk::PipelineLayoutCreateInfo::default()
                        .set_layouts(&set_layouts)
                        .push_constant_ranges(&pushed),
                    None,
                ),
            )?;
            let sizes = [vk::DescriptorPoolSize::default()
                .ty(vk::DescriptorType::UNIFORM_BUFFER)
                .descriptor_count(1)];
            let pool = v(
                "vkCreateDescriptorPool",
                d.create_descriptor_pool(
                    &vk::DescriptorPoolCreateInfo::default()
                        .max_sets(1)
                        .pool_sizes(&sizes),
                    None,
                ),
            )?;
            let set = v(
                "vkAllocateDescriptorSets",
                d.allocate_descriptor_sets(
                    &vk::DescriptorSetAllocateInfo::default()
                        .descriptor_pool(pool)
                        .set_layouts(&set_layouts),
                ),
            )?[0];
            let frame_bytes = (FRAME_FLOATS * 4) as u64;
            let frame = gpu.buffer(frame_bytes, vk::BufferUsageFlags::UNIFORM_BUFFER)?;
            let whole = [vk::DescriptorBufferInfo::default()
                .buffer(frame.0)
                .offset(0)
                .range(frame_bytes)];
            d.update_descriptor_sets(
                &[vk::WriteDescriptorSet::default()
                    .dst_set(set)
                    .dst_binding(0)
                    .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER)
                    .buffer_info(&whole)],
                &[],
            );

            let pipeline = |way: Way| -> Result<vk::Pipeline, String> {
                let [vertex, fragment] = if way.world { world } else { sky };
                let shaders = [
                    vk::PipelineShaderStageCreateInfo::default()
                        .stage(vk::ShaderStageFlags::VERTEX)
                        .module(vertex)
                        .name(c"main"),
                    vk::PipelineShaderStageCreateInfo::default()
                        .stage(vk::ShaderStageFlags::FRAGMENT)
                        .module(fragment)
                        .name(c"main"),
                ];
                let buffers = [vk::VertexInputBindingDescription::default()
                    .binding(0)
                    .stride(Vertex::SIZE as u32)
                    .input_rate(vk::VertexInputRate::VERTEX)];
                let attribute = |location, format, offset| {
                    vk::VertexInputAttributeDescription::default()
                        .location(location)
                        .binding(0)
                        .format(format)
                        .offset(offset)
                };
                let attributes = [
                    attribute(0, vk::Format::R32G32B32_SFLOAT, 0),
                    attribute(1, vk::Format::R32G32B32_SFLOAT, 12),
                    attribute(2, vk::Format::R8G8B8A8_UNORM, 24),
                ];
                // The sky is one triangle the vertex stage makes up.
                let input = if way.world {
                    vk::PipelineVertexInputStateCreateInfo::default()
                        .vertex_binding_descriptions(&buffers)
                        .vertex_attribute_descriptions(&attributes)
                } else {
                    vk::PipelineVertexInputStateCreateInfo::default()
                };
                let assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
                    .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
                let viewport = vk::PipelineViewportStateCreateInfo::default()
                    .viewport_count(1)
                    .scissor_count(1);
                let raster = vk::PipelineRasterizationStateCreateInfo::default()
                    .polygon_mode(vk::PolygonMode::FILL)
                    .cull_mode(if way.cull {
                        vk::CullModeFlags::BACK
                    } else {
                        vk::CullModeFlags::NONE
                    })
                    // As in GLES: the picture is the same way up
                    // (`pk_xr::vulkan::clip`), so a triangle turns the
                    // same way in it.
                    .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
                    .line_width(1.0);
                let samples = vk::PipelineMultisampleStateCreateInfo::default()
                    .rasterization_samples(eyes.samples);
                let depth = vk::PipelineDepthStencilStateCreateInfo::default()
                    .depth_test_enable(way.depth_test)
                    .depth_write_enable(way.depth_write)
                    .depth_compare_op(vk::CompareOp::LESS_OR_EQUAL);
                // Premultiplied.
                let attachments = [vk::PipelineColorBlendAttachmentState::default()
                    .blend_enable(way.blend)
                    .src_color_blend_factor(vk::BlendFactor::ONE)
                    .dst_color_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
                    .color_blend_op(vk::BlendOp::ADD)
                    .src_alpha_blend_factor(vk::BlendFactor::ONE)
                    .dst_alpha_blend_factor(vk::BlendFactor::ONE_MINUS_SRC_ALPHA)
                    .alpha_blend_op(vk::BlendOp::ADD)
                    .color_write_mask(if way.color {
                        vk::ColorComponentFlags::RGBA
                    } else {
                        vk::ColorComponentFlags::empty()
                    })];
                let blend =
                    vk::PipelineColorBlendStateCreateInfo::default().attachments(&attachments);
                let changing = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
                let dynamic =
                    vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&changing);
                let made = d.create_graphics_pipelines(
                    vk::PipelineCache::null(),
                    &[vk::GraphicsPipelineCreateInfo::default()
                        .stages(&shaders)
                        .vertex_input_state(&input)
                        .input_assembly_state(&assembly)
                        .viewport_state(&viewport)
                        .rasterization_state(&raster)
                        .multisample_state(&samples)
                        .depth_stencil_state(&depth)
                        .color_blend_state(&blend)
                        .dynamic_state(&dynamic)
                        .layout(layout)
                        .render_pass(eyes.pass)
                        .subpass(0)],
                    None,
                );
                Ok(v("vkCreateGraphicsPipelines", made.map_err(|(_, e)| e))?[0])
            };
            let sky_pipeline = pipeline(Way {
                world: false,
                cull: false,
                depth_test: false,
                depth_write: false,
                color: true,
                blend: false,
            })?;
            let solid = pipeline(Way {
                world: true,
                cull: true,
                depth_test: true,
                depth_write: true,
                color: true,
                blend: false,
            })?;
            let plug = pipeline(Way {
                world: true,
                cull: false,
                depth_test: true,
                depth_write: true,
                color: false,
                blend: false,
            })?;
            let glass = pipeline(Way {
                world: true,
                cull: true,
                depth_test: true,
                depth_write: false,
                color: true,
                blend: true,
            })?;
            for m in world.into_iter().chain(sky) {
                d.destroy_shader_module(m, None);
            }
            Ok(VkRenderer {
                layout,
                set_layout,
                pool,
                set,
                sky: sky_pipeline,
                solid,
                plug,
                glass,
                frame,
                blocks: Vec::new(),
                meshes: Vec::new(),
                old: Vec::new(),
                gpu,
            })
        }
    }

    /// `m` into a block, a new one if none has the room.
    fn place(&mut self, m: &Mesh) -> Result<Placed, String> {
        let vertices = m.vertex_bytes();
        let indices_at = (vertices.len() as u64).next_multiple_of(4);
        let size = (indices_at + m.indices.len() as u64 * 4)
            .next_multiple_of(ALIGN)
            .max(ALIGN);
        let found = self
            .blocks
            .iter_mut()
            .enumerate()
            .find_map(|(k, b)| b.take(size).map(|at| (k, at)));
        let (block, at) = match found {
            Some(x) => x,
            None => {
                let block_size = size.max(BLOCK);
                // SAFETY: destroyed in `drop`; the mapping lasts as long.
                let (buffer, memory, p) = unsafe {
                    let (buffer, memory) = self.gpu.buffer(
                        block_size,
                        vk::BufferUsageFlags::VERTEX_BUFFER | vk::BufferUsageFlags::INDEX_BUFFER,
                    )?;
                    let p = v(
                        "vkMapMemory",
                        self.gpu.device.map_memory(
                            memory,
                            0,
                            vk::WHOLE_SIZE,
                            vk::MemoryMapFlags::empty(),
                        ),
                    )?;
                    (buffer, memory, p.cast::<u8>())
                };
                self.blocks.push(Block {
                    buffer,
                    memory,
                    at: p,
                    size: block_size,
                    free: vec![(size, block_size - size)],
                });
                if size == block_size {
                    self.blocks.last_mut().expect("just pushed").free.clear();
                }
                (self.blocks.len() - 1, 0)
            }
        };
        let b = &self.blocks[block];
        debug_assert!(at + size <= b.size);
        // SAFETY: the range is this mesh's alone, inside the mapping, and
        // no frame in flight draws from it (see `old`).
        unsafe {
            let to = b.at.add(at as usize);
            std::ptr::copy_nonoverlapping(vertices.as_ptr(), to, vertices.len());
            std::ptr::copy_nonoverlapping(
                m.indices.as_ptr().cast::<u8>(),
                to.add(indices_at as usize),
                m.indices.len() * 4,
            );
        }
        Ok(Placed {
            block,
            at,
            size,
            indices_at: at + indices_at,
            count: m.indices.len() as u32,
        })
    }

    /// Draws the frame into both eyes: `cmd` is what `eyes.acquire()` gave
    /// for this frame, in its pass. Once a frame; `f.eyes` are the two.
    pub fn draw(&mut self, cmd: vk::CommandBuffer, eyes: &Eyes, f: &Frame) -> RenderStats {
        self.draw_portal(cmd, eyes, f, None)
    }

    /// As [`VkRenderer::draw`], with another place seen through an opening
    /// in this one ([`Portal`]).
    pub fn draw_portal(
        &mut self,
        cmd: vk::CommandBuffer,
        eyes: &Eyes,
        f: &Frame,
        portal: Option<&Portal>,
    ) -> RenderStats {
        // The frame before is drawn (`Eyes::acquire`): what it drew from
        // and has been replaced since is free again.
        for p in std::mem::take(&mut self.old) {
            self.blocks[p.block].give(p.at, p.size);
        }
        let d = &self.gpu.device;
        let data = frame_data(f, pk_xr::vulkan::clip());
        let bytes: Vec<u8> = data.iter().flat_map(|x| x.to_le_bytes()).collect();
        let cam = f.eyes.first().map_or(Vec3::ZERO, |e| e.pose.position);
        let visible = |it: &Item| {
            let p = it
                .cull_pos
                .unwrap_or_else(|| it.model.transform_point3(Vec3::ZERO));
            (p - cam).length() <= CULL_DISTANCE
        };
        let mut stats = RenderStats::default();
        let whole = vk::Rect2D {
            offset: vk::Offset2D { x: 0, y: 0 },
            extent: vk::Extent2D {
                width: eyes.w as u32,
                height: eyes.h as u32,
            },
        };
        // SAFETY: the buffer is in the eyes' pass; every handle is this
        // renderer's; the uniforms' last reader (the frame before) is done.
        unsafe {
            // A frame without its uniforms is a wrong picture, not a crash.
            let _ = self.gpu.write(self.frame.1, 0, &bytes);
            d.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::GRAPHICS,
                self.layout,
                0,
                &[self.set],
                &[],
            );
            // The sky behind everything, unless the room is all gone.
            if f.fade < 1.0 {
                d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.sky);
                d.cmd_draw(cmd, 3, 1, 0, 0);
                stats.draw_calls += 1;
                stats.triangles += 1;
            }
            d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.solid);
            let gone = f.fade >= 1.0;
            // The place through the opening, over the sky, and its depth
            // forgotten: this place is drawn over it.
            if let Some(p) = portal.filter(|_| !gone) {
                // The rect counts up from the bottom; Vulkan from the top.
                let [x, y, w, h] = p.rect;
                let rect = vk::Rect2D {
                    offset: vk::Offset2D {
                        x: x.max(0),
                        y: (eyes.h - (y + h)).max(0),
                    },
                    extent: vk::Extent2D {
                        width: w.max(0) as u32,
                        height: h.max(0) as u32,
                    },
                };
                d.cmd_set_scissor(cmd, 0, &[rect]);
                for it in p.items.iter().filter(|i| i.tint.w >= 1.0 && visible(i)) {
                    self.item(cmd, it, &mut stats);
                }
                d.cmd_clear_attachments(
                    cmd,
                    &[vk::ClearAttachment::default()
                        .aspect_mask(vk::ImageAspectFlags::DEPTH)
                        .clear_value(vk::ClearValue {
                            depth_stencil: vk::ClearDepthStencilValue {
                                depth: 1.0,
                                stencil: 0,
                            },
                        })],
                    // One layer here is every view of the pass.
                    &[vk::ClearRect::default()
                        .rect(rect)
                        .base_array_layer(0)
                        .layer_count(1)],
                );
                d.cmd_set_scissor(cmd, 0, &[whole]);
                d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.plug);
                for it in p.plug {
                    self.item(cmd, it, &mut stats);
                }
                d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.solid);
            }
            for it in f.items.iter().filter(|i| i.tint.w >= 1.0) {
                if (gone && !it.keep) || !visible(it) {
                    continue;
                }
                self.item(cmd, it, &mut stats);
            }
            // The see-through things over it, premultiplied.
            d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::GRAPHICS, self.glass);
            for it in f.items.iter().filter(|i| i.tint.w < 1.0) {
                if (gone && !it.keep) || !visible(it) {
                    continue;
                }
                self.item(cmd, it, &mut stats);
            }
        }
        stats
    }

    /// # Safety
    /// Inside `draw_portal`: a world pipeline bound.
    unsafe fn item(&self, cmd: vk::CommandBuffer, it: &Item, stats: &mut RenderStats) {
        let mesh = self.meshes[it.mesh.0];
        if mesh.count == 0 {
            return;
        }
        stats.draw_calls += 1;
        stats.triangles += mesh.count / 3;
        let mut told = [0u8; ITEM_BYTES];
        let floats = it
            .model
            .to_cols_array()
            .into_iter()
            .chain(it.color.to_array())
            .chain([if it.keep { 1.0 } else { 0.0 }])
            .chain(it.tint.to_array());
        for (to, x) in told.as_chunks_mut::<4>().0.iter_mut().zip(floats) {
            *to = x.to_le_bytes();
        }
        let d = &self.gpu.device;
        let buffer = self.blocks[mesh.block].buffer;
        unsafe {
            d.cmd_push_constants(
                cmd,
                self.layout,
                vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                0,
                &told,
            );
            d.cmd_bind_vertex_buffers(cmd, 0, &[buffer], &[mesh.at]);
            d.cmd_bind_index_buffer(cmd, buffer, mesh.indices_at, vk::IndexType::UINT32);
            d.cmd_draw_indexed(cmd, mesh.count, 1, 0, 0, 0);
        }
    }
}

impl MeshStore for VkRenderer {
    fn upload(&mut self, m: &Mesh) -> Result<MeshId, String> {
        let placed = self.place(m)?;
        self.meshes.push(placed);
        Ok(MeshId(self.meshes.len() - 1))
    }

    fn replace(&mut self, id: MeshId, m: &Mesh) -> Result<(), String> {
        let placed = self.place(m)?;
        self.old
            .push(std::mem::replace(&mut self.meshes[id.0], placed));
        Ok(())
    }
}

impl Drop for VkRenderer {
    fn drop(&mut self) {
        let d = &self.gpu.device;
        // SAFETY: all of it is this renderer's, and the GPU is done with it.
        unsafe {
            let _ = d.device_wait_idle();
            for p in [self.sky, self.solid, self.plug, self.glass] {
                d.destroy_pipeline(p, None);
            }
            d.destroy_pipeline_layout(self.layout, None);
            d.destroy_descriptor_pool(self.pool, None);
            d.destroy_descriptor_set_layout(self.set_layout, None);
            d.destroy_buffer(self.frame.0, None);
            d.free_memory(self.frame.1, None);
            for b in &self.blocks {
                d.destroy_buffer(b.buffer, None);
                d.free_memory(b.memory, None);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(size: u64) -> Block {
        Block {
            buffer: vk::Buffer::null(),
            memory: vk::DeviceMemory::null(),
            at: std::ptr::null_mut(),
            size,
            free: vec![(0, size)],
        }
    }

    #[test]
    fn a_block_gives_back_what_it_took() {
        let mut b = block(160);
        let (x, y, z) = (
            b.take(48).unwrap(),
            b.take(64).unwrap(),
            b.take(48).unwrap(),
        );
        assert_eq!((x, y, z), (0, 48, 112));
        assert!(b.take(16).is_none());
        // The middle, then its neighbours: one piece again.
        b.give(y, 64);
        assert_eq!(b.take(64), Some(48));
        b.give(48, 64);
        b.give(x, 48);
        b.give(z, 48);
        assert_eq!(b.free, vec![(0, 160)]);
    }
}
