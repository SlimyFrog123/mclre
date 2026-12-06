//! Entity rendering pipeline.

use wgpu::util::DeviceExt;
use wgpu::{
    BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor,
    BindGroupLayoutEntry, BindingType, Buffer, BufferBindingType, BufferUsages, Device,
    PipelineCompilationOptions, PipelineLayout, PipelineLayoutDescriptor, RenderPass,
    RenderPipeline, RenderPipelineDescriptor, ShaderModuleDescriptor, ShaderSource, ShaderStages,
    VertexBufferLayout,
};

use crate::{
    TextureAtlas,
    entity_mesh::{EntityVertex, GpuEntity},
};

/// Pipeline for rendering entities (mobs, players, items, etc.).
pub struct EntityPipeline {
    pipeline: RenderPipeline,
    // Bind group layouts: (group 0: uniforms, group 1: resources)
    uniform_bind_group_layout: BindGroupLayout,
    bone_bind_group_layout: BindGroupLayout,
    resource_bind_group_layout: BindGroupLayout,
    uniform_buffer: Buffer,
    bone_buffer: Buffer,
    atlas_uvs_buffer: Buffer,
    // Bind groups: (group 0: uniforms, group 1: resources)
    uniform_bind_group: BindGroup,
    bone_bind_group: BindGroup,
    resource_bind_group: BindGroup,
    uniform_data: EntityUniform,
    bone_data: BoneUniform,
}

/// Uniform data for entity rendering (group 0, binding 0).
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct EntityUniform {
    /// View-projection matrix (4x4 f32 = 64 bytes).
    pub view_proj: [f32; 16],
    /// Entity model matrix (4x4 f32 = 64 bytes).
    pub model: [f32; 16],
    /// Entity color/overlay (RGBA).
    pub color: [f32; 4],
    /// Time for animations.
    pub time: f32,
    /// Animation interpolation data
    pub animation_state: u32, // Current animation state
    pub animation_progress: f32,   // Frame progress (0.0 to 1.0)
    pub prev_animation_state: u32, // Previous animation state (for transitions)
    pub transition_progress: f32,  // Transition progress (0.0 to 1.0)
    /// Bone count
    pub bone_count: u32,
    /// Padding
    _padding: [u32; 3],
}

/// Bone uniform data (group 0, binding 1).
#[repr(C)]
#[derive(Debug, Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct BoneUniform {
    /// Bone matrices (max 64 bones * 16 floats = 1024 floats = 4096 bytes).
    pub bones: [[f32; 16]; 64],
}

impl Default for BoneUniform {
    fn default() -> Self {
        let identity = [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ];
        Self {
            bones: [identity; 64],
        }
    }
}

impl EntityPipeline {
    /// Creates a new entity pipeline.
    pub fn new(device: &Device, format: wgpu::TextureFormat) -> Result<Self, PipelineError> {
        // Create shader module
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Entity Shader"),
            source: ShaderSource::Wgsl(include_str!("shaders/entity.wgsl").into()),
        });

        // Create uniform buffer (group 0, binding 0)
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("entity uniform buffer"),
            size: std::mem::size_of::<EntityUniform>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Create bone uniform buffer (group 0, binding 1)
        let bone_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("entity bone buffer"),
            size: std::mem::size_of::<BoneUniform>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Create atlas UVs uniform buffer
        let atlas_uvs_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("entity atlas uvs buffer"),
            size: (512 * 4 * 4) as u64, // 512 regions * 4 f32 * 4 bytes
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Create bind group layout for group 0 (entity uniforms - view_proj, model, color, time)
        let uniform_bind_group_layout =
            device.create_bind_group_layout(&BindGroupLayoutDescriptor {
                label: Some("entity uniform bind group layout"),
                entries: &[
                    // Uniform buffer (view-proj, model, color, time) - binding 0
                    BindGroupLayoutEntry {
                        binding: 0,
                        visibility: ShaderStages::VERTEX | ShaderStages::FRAGMENT,
                        ty: BindingType::Buffer {
                            ty: BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    // Bone uniform buffer - binding 1
                    BindGroupLayoutEntry {
                        binding: 1,
                        visibility: ShaderStages::VERTEX,
                        ty: BindingType::Buffer {
                            ty: BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                ],
            });

        // Create bind group layout for group 1 (texture, sampler, atlas UVs)
        let resource_bind_group_layout =
            device.create_bind_group_layout(&BindGroupLayoutDescriptor {
                label: Some("entity resource bind group layout"),
                entries: &[
                    // Texture atlas (2D texture, not 2D array)
                    BindGroupLayoutEntry {
                        binding: 0,
                        visibility: ShaderStages::FRAGMENT,
                        ty: BindingType::Texture {
                            multisampled: false,
                            view_dimension: wgpu::TextureViewDimension::D2,
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        },
                        count: None,
                    },
                    // Sampler
                    BindGroupLayoutEntry {
                        binding: 1,
                        visibility: ShaderStages::FRAGMENT,
                        ty: BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                    // Atlas UVs uniform
                    BindGroupLayoutEntry {
                        binding: 2,
                        visibility: ShaderStages::FRAGMENT,
                        ty: BindingType::Buffer {
                            ty: BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                ],
            });

        // Create pipeline layout with two bind group layouts (group 0 and group 1)
        let pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("entity pipeline layout"),
            bind_group_layouts: &[&uniform_bind_group_layout, &resource_bind_group_layout],
            push_constant_ranges: &[],
        });

        // Create render pipeline
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("entity pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: PipelineCompilationOptions::default(),
                buffers: &[VertexBufferLayout {
                    array_stride: std::mem::size_of::<EntityVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &[
                        // position (u32)
                        wgpu::VertexAttribute {
                            offset: 0,
                            shader_location: 0,
                            format: wgpu::VertexFormat::Uint32,
                        },
                        // tex_coord (u32)
                        wgpu::VertexAttribute {
                            offset: 4,
                            shader_location: 1,
                            format: wgpu::VertexFormat::Uint32,
                        },
                        // color (u32)
                        wgpu::VertexAttribute {
                            offset: 8,
                            shader_location: 2,
                            format: wgpu::VertexFormat::Uint32,
                        },
                        // bone_weights (u32)
                        wgpu::VertexAttribute {
                            offset: 12,
                            shader_location: 3,
                            format: wgpu::VertexFormat::Uint32,
                        },
                        // bone_indices (u32)
                        wgpu::VertexAttribute {
                            offset: 16,
                            shader_location: 4,
                            format: wgpu::VertexFormat::Uint32,
                        },
                    ],
                }],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth24Plus,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // Create placeholder texture for initial bind groups
        let placeholder_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("entity placeholder texture"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let placeholder_view = placeholder_texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2),
            ..Default::default()
        });
        let placeholder_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        // Create placeholder atlas UVs buffer
        let placeholder_atlas_uvs = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("entity placeholder atlas uvs"),
            contents: bytemuck::cast_slice(&[[0.0f32; 4]; 512]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        // Create uniform bind group (group 0) - includes both entity uniform and bone uniform
        let uniform_bind_group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("entity uniform bind group"),
            layout: &uniform_bind_group_layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: uniform_buffer.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: bone_buffer.as_entire_binding(),
                },
            ],
        });

        // Create resource bind group (group 1)
        let resource_bind_group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("entity resource bind group"),
            layout: &resource_bind_group_layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&placeholder_view),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&placeholder_sampler),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: placeholder_atlas_uvs.as_entire_binding(),
                },
            ],
        });

        // Initialize bone data with identity matrices
        let bone_data = BoneUniform::default();

        // Create separate bone bind group layout and bind group (using the same layout as uniform)
        let bone_bind_group_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("entity bone bind group layout"),
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::VERTEX | ShaderStages::FRAGMENT,
                    ty: BindingType::Buffer {
                        ty: BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::VERTEX,
                    ty: BindingType::Buffer {
                        ty: BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        // Create bone bind group using the bone layout
        let bone_bind_group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("entity bone bind group"),
            layout: &bone_bind_group_layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: uniform_buffer.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: bone_buffer.as_entire_binding(),
                },
            ],
        });

        Ok(Self {
            pipeline,
            uniform_bind_group_layout,
            bone_bind_group_layout,
            resource_bind_group_layout,
            uniform_buffer,
            bone_buffer,
            atlas_uvs_buffer,
            uniform_bind_group,
            bone_bind_group,
            resource_bind_group,
            uniform_data: EntityUniform {
                view_proj: [1.0; 16],
                model: [1.0; 16],
                color: [1.0, 1.0, 1.0, 1.0],
                time: 0.0,
                animation_state: 0,
                animation_progress: 0.0,
                prev_animation_state: 0,
                transition_progress: 1.0,
                bone_count: 0,
                _padding: [0; 3],
            },
            bone_data,
        })
    }

    /// Updates the uniform buffer with the current view-projection matrix.
    pub fn update_uniform(&mut self, queue: &wgpu::Queue, view_proj: [f32; 16], time: f32) {
        self.uniform_data.view_proj = view_proj;
        self.uniform_data.time = time;
        queue.write_buffer(
            &self.uniform_buffer,
            0,
            bytemuck::bytes_of(&self.uniform_data),
        );
    }

    /// Updates the resource bind group with the actual texture atlas.
    pub fn update_resource_bind_group(&mut self, device: &Device, texture_atlas: &TextureAtlas) {
        // Create new bind group with actual texture atlas
        let texture_view = texture_atlas
            .texture()
            .create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                ..Default::default()
            });
        // Create a new sampler (TextureAtlas doesn't expose its sampler)
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        self.resource_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("entity resource bind group"),
            layout: &self.resource_bind_group_layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&texture_view),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: self.atlas_uvs_buffer.as_entire_binding(),
                },
            ],
        });
    }

    /// Renders an entity with animation state and bone matrices.
    pub fn render_entity(
        &mut self,
        render_pass: &mut RenderPass<'_>,
        queue: &wgpu::Queue,
        entity: &GpuEntity,
        view_proj: [f32; 16],
        animation_state: u32,
        animation_progress: f32,
        bone_matrices: Option<&[[f32; 16]]>,
    ) {
        if entity.index_count == 0 {
            return;
        }

        // Update model matrix for this entity
        let model = create_model_matrix(entity.position, entity.yaw, entity.pitch);
        self.uniform_data.model = model;
        self.uniform_data.color = [1.0, 1.0, 1.0, 1.0];
        self.uniform_data.view_proj = view_proj;
        self.uniform_data.animation_state = animation_state;
        self.uniform_data.animation_progress = animation_progress;
        self.uniform_data.prev_animation_state = entity.prev_animation_state;
        self.uniform_data.transition_progress = entity.transition_progress;

        // Update bone matrices if provided
        if let Some(matrices) = bone_matrices {
            let count = matrices.len().min(64);
            for i in 0..count {
                self.bone_data.bones[i] = matrices[i];
            }
            self.uniform_data.bone_count = count as u32;
        } else {
            self.uniform_data.bone_count = 0;
        }

        // Write updated uniforms
        queue.write_buffer(
            &self.uniform_buffer,
            0,
            bytemuck::bytes_of(&self.uniform_data),
        );
        queue.write_buffer(&self.bone_buffer, 0, bytemuck::bytes_of(&self.bone_data));

        // Set pipeline and bind groups
        render_pass.set_pipeline(&self.pipeline);
        render_pass.set_bind_group(0, &self.uniform_bind_group, &[]);
        render_pass.set_bind_group(1, &self.resource_bind_group, &[]);

        // Set vertex and index buffers
        render_pass.set_vertex_buffer(0, entity.mesh.vertices.slice(..));
        render_pass.set_index_buffer(entity.mesh.indices.slice(..), wgpu::IndexFormat::Uint32);

        // Draw
        render_pass.draw_indexed(0..entity.index_count, 0, 0..1);
    }

    pub fn pipeline(&self) -> &RenderPipeline {
        &self.pipeline
    }
}

/// Creates a model matrix for an entity.
fn create_model_matrix(position: mclre_core::Vec3<f64>, yaw: f32, pitch: f32) -> [f32; 16] {
    use cgmath::{Matrix4, Rad, Vector3};

    let translation = Matrix4::from_translation(Vector3::new(
        position.x as f32,
        position.y as f32,
        position.z as f32,
    ));

    let rotation_y = Matrix4::from_angle_y(Rad(yaw));
    let rotation_x = Matrix4::from_angle_x(Rad(pitch));

    let model = translation * rotation_y * rotation_x;
    *model.as_ref()
}

/// Errors from pipeline creation.
#[derive(Debug, thiserror::Error)]
pub enum PipelineError {
    #[error("wgpu error: {0}")]
    Wgpu(#[from] wgpu::Error),
    #[error("shader error: {0}")]
    Shader(String),
}
