use std::collections::HashMap;

/// Compiles and caches WGSL shader modules.
pub struct ShaderCache {
    modules: HashMap<String, wgpu::ShaderModule>,
}

impl ShaderCache {
    pub fn new() -> Self {
        Self {
            modules: HashMap::new(),
        }
    }

    /// Get a previously compiled shader by name.
    pub fn get(&self, name: &str) -> Option<&wgpu::ShaderModule> {
        self.modules.get(name)
    }

    /// Compile a WGSL shader module and cache it.
    pub fn compile(
        &mut self,
        device: &wgpu::Device,
        name: &str,
        source: &str,
    ) -> &wgpu::ShaderModule {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(name),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        self.modules.insert(name.to_string(), module);
        self.modules.get(name).expect("Shader was just inserted")
    }

    /// Get or compile a shader module from WGSL source.
    pub fn get_or_compile(
        &mut self,
        device: &wgpu::Device,
        name: &str,
        source: &str,
    ) -> &wgpu::ShaderModule {
        if !self.modules.contains_key(name) {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(name),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            });
            self.modules.insert(name.to_string(), module);
        }
        self.modules.get(name).expect("Shader was just inserted")
    }

    /// Check if a shader is cached.
    pub fn has(&self, name: &str) -> bool {
        self.modules.contains_key(name)
    }

    /// Clear all cached shaders.
    pub fn clear(&mut self) {
        self.modules.clear();
    }
}

impl Default for ShaderCache {
    fn default() -> Self {
        Self::new()
    }
}
