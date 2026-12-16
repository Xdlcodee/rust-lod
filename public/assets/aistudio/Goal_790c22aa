# MASTER DEVELOPMENT PROMPT — GEOMETRY+
## Open-Source Virtualized Geometry and Automatic LOD Plugin for Godot 4

### 1. Project objective

Build a production-oriented, free and open-source Godot 4 plugin named **Geometry+**, inspired by Unreal Engine's Nanite virtualized geometry technology.

The plugin must combine existing open-source geometry optimization technologies into one unified, easy-to-install Godot add-on.

The primary objective is to allow developers to import extremely detailed 3D models and automatically optimize their rendering performance without manually creating multiple LOD models.

The plugin should intelligently manage geometry detail, visibility, GPU resources and memory according to camera position, hardware capabilities and performance requirements.

Developed by SNSR.

### 2. Mandatory requirements

- Build an actual Godot 4 editor plugin and native GDExtension.
- Do not build a website, React application or browser-based simulation.
- Do not require a custom Godot engine build.
- Use Rust as the primary native programming language.
- Use GDScript for editor integration wherever practical.
- Support standard Godot without requiring the .NET edition.
- Provide a single unified installation package.
- Make every implemented feature functional.
- Do not create placeholder buttons or simulated performance statistics.
- No subscriptions, advertisements, accounts or internet requirements.
- All core features must work offline.
- Preserve original assets and scenes.
- Use existing open-source implementations wherever technically and legally appropriate instead of unnecessarily reinventing algorithms.

### 3. Research and reuse existing open-source projects

Before implementing anything, inspect the following repositories, their source code, architecture, documentation, licenses, current development status and actual working functionality.

**Godotite**

https://github.com/Arkaein/godotite

Investigate and reuse appropriate components for:

- Seamless hierarchical LOD.
- Geometry clustering.
- Cluster visibility management.
- Automatic model import.
- Material preservation.
- Boundary preservation.
- Editor integration.
- LOD visualization.

Godotite uses C# for parts of its geometry-building workflow. Port the required components to Rust where practical so the final plugin does not require .NET.

**NaniteGodot**

https://github.com/HammerVala/NaniteGodot

Investigate its implementation of:

- GPU-driven geometry.
- Compute shader culling.
- Indirect rendering.
- Meshlet selection.
- Geometry hierarchy traversal.
- Geometry streaming.
- GPU buffer management.

Do not assume every feature described in its README is implemented. Inspect, compile and validate reusable components first.

**Godot Nanite Research**

https://github.com/Cyan232/godot-nanite

Study its algorithms, research documentation and rendering architecture.

Do not directly introduce dependencies on its custom engine modules. Only reuse or adapt compatible components that can operate through public Godot GDExtension APIs.

**Meshoptimizer**

https://github.com/zeux/meshoptimizer

Use for:

- Mesh simplification.
- Meshlet generation.
- Vertex cache optimization.
- Vertex fetch optimization.
- Overdraw optimization.
- Geometry compression.
- Cluster partitioning.
- Bounding volume generation.
- Attribute-aware simplification.

**ClusterLOD**

https://github.com/zeux/meshoptimizer/blob/master/demo/clusterlod.h

Study and integrate its hierarchical cluster-based LOD generation algorithms.

**Meshoptimizer Rust bindings**

https://github.com/gwihlidal/meshopt-rs

Use compatible Rust bindings. Where essential algorithms are unavailable through existing bindings, implement a safe and minimal FFI bridge or use a verified equivalent Rust implementation.

**Godot Rust GDExtension**

https://github.com/godot-rust/gdext

Use for native Rust integration with Godot.

**Octahedral Impostor LOD**

https://github.com/hdrsniped/octahedral-impostor-lod-godot

Investigate optional distant-object optimization using impostors. Review its license before copying or distributing any code.

Create `THIRD_PARTY.md` containing each dependency, repository URL, pinned version or commit, license, reused components and required notices.

### 4. Unified plugin architecture

Design the project with modular components:

1. Godot Editor Integration.
2. Rust Geometry Processing Core.
3. Meshlet Generation.
4. Hierarchical LOD Builder.
5. Runtime LOD Manager.
6. GPU Culling System.
7. Indirect Rendering Backend.
8. Geometry Compression.
9. Geometry Streaming.
10. Adaptive Performance Controller.
11. Hardware Compatibility Manager.
12. Benchmarking and Debugging Tools.

Use a common geometry resource format so all modules communicate consistently.

Do not combine multiple independent add-ons that require separate user configuration. The final product must behave as one coherent plugin.

### 5. Geometry processing core

Implement a Rust-based geometry processing library.

Support static meshes imported through:

- GLTF.
- GLB.
- OBJ.
- FBX where supported by Godot.
- Blender files through Godot's existing importer.
- Godot ArrayMesh resources.
- MeshInstance3D nodes.
- Procedurally generated static meshes.

Implement:

- Mesh validation.
- Duplicate vertex optimization.
- Degenerate triangle detection.
- Vertex and index buffer optimization.
- Spatial mesh clustering.
- Meshlet generation.
- Hierarchical geometry simplification.
- Bounding sphere and bounding box generation.
- Normal and tangent preservation.
- UV preservation.
- Vertex color preservation.
- Material surface preservation.
- Geometry compression.

Preserve material boundaries and important geometric features during simplification.

Never overwrite the original model.

### 6. Meshlet generation

Divide large meshes into small geometry clusters.

Support configurable meshlet limits, with sensible defaults such as:

- Maximum vertices: 64.
- Maximum triangles: 124.
- Automatic cluster size selection.

Each meshlet must contain the necessary metadata:

- Vertex offset.
- Triangle offset.
- Vertex count.
- Triangle count.
- Bounding sphere.
- Bounding box where necessary.
- Normal cone.
- Material index.
- Hierarchy references.
- Geometric error.
- Residency information.
- Geometry page reference.

Ensure Rust and GLSL buffer layouts match exactly.

Add automated tests for alignment, offsets, buffer bounds and binary serialization.

### 7. Seamless hierarchical LOD system

Implement Nanite-inspired continuous hierarchical LOD using clustered geometry.

Do not limit the plugin to conventional whole-object LOD switching.

Generate a multi-level cluster hierarchy by grouping adjacent meshlets and simplifying them into coarser representations.

Implement:

- Hierarchical cluster groups.
- Directed acyclic graph or another validated hierarchical representation.
- Boundary vertex preservation.
- Shared-edge consistency.
- Monotonic geometric errors.
- Screen-space error calculation.
- Runtime hierarchy selection.
- Seamless transitions between different detail levels.
- Conservative bounding volumes.
- LOD hysteresis to prevent flickering.
- Group-consistent LOD selection.

Prevent:

- Holes.
- Cracks.
- Missing triangles.
- Overlapping parent and child geometry.
- Invalid hierarchy cuts.
- Visible seams between neighboring clusters.

Allow different regions of the same mesh to use different levels of detail simultaneously.

### 8. Rendering modes

Provide three selectable rendering modes.

**Automatic Mode**

Automatically select the best supported rendering backend based on the current renderer, GPU capabilities, available memory and stability.

**Compatibility Mode**

Designed for older computers and integrated graphics.

Use standard Godot mesh rendering with an optimized CPU-driven or hybrid clustered LOD system.

Support:

- Standard Godot materials.
- Native lighting.
- Native shadows.
- Frustum culling.
- Efficient mesh updates.
- Controlled CPU processing.
- Reduced memory usage.

Avoid excessive numbers of MeshInstance3D nodes and draw calls.

Support Godot's Compatibility renderer where technically possible.

**GPU-Driven Mode**

Designed for supported modern graphics hardware.

Implement and validate:

- RenderingDevice integration.
- Storage buffers.
- Compute shaders.
- GPU-based cluster culling.
- GPU-based LOD selection.
- Indirect draw commands.
- Efficient geometry submission.
- GPU buffer synchronization.

Use capability checks instead of assuming that every Vulkan-capable GPU supports every required feature.

Automatically fall back to Compatibility Mode if the GPU backend fails.

### 9. GPU-driven rendering

Use Godot's publicly available RenderingDevice and RenderingServer APIs.

Research official documentation:

https://docs.godotengine.org/en/stable/classes/class_renderingdevice.html

https://docs.godotengine.org/en/stable/tutorials/rendering/compositor.html

Implement the GPU pipeline in validated stages.

1. Upload geometry and hierarchy buffers.
2. Upload camera and object transformation data.
3. Reset visible geometry counters.
4. Dispatch frustum culling.
5. Perform screen-space error evaluation.
6. Select valid hierarchical cluster groups.
7. Perform optional occlusion culling.
8. Compact visible meshlet indices.
9. Generate valid indirect draw commands.
10. Render the selected geometry.

Correctly handle:

- Render-thread execution.
- Buffer lifetimes.
- GPU synchronization.
- Resource ownership.
- Atomic counter capacity.
- Indirect command buffer layouts.
- Variable meshlet index counts.
- Frame-to-frame synchronization.
- Viewport resizing.
- Multiple cameras and viewports.
- Device or pipeline initialization failure.
- RID cleanup.

Do not access the main RenderingDevice from an unsafe thread.

Do not perform unnecessary GPU-to-CPU readbacks every frame.

### 10. Native Godot rendering integration

Preserve normal Godot rendering behavior wherever possible.

Investigate compatibility with:

- StandardMaterial3D.
- ShaderMaterial.
- PBR materials.
- Directional lights.
- Omni lights.
- Spotlights.
- Shadow rendering.
- Environment lighting.
- Fog.
- Reflections.
- Global illumination.
- Editor viewport rendering.

Important: CompositorEffect does not automatically integrate arbitrary custom geometry into Godot's native PBR, lighting and shadow pipeline.

Do not claim automatic native lighting integration unless implemented and verified.

If GPU-driven custom rendering cannot support these features through public APIs, retain a fully functional standard-rendering backend and clearly document limitations of the experimental GPU backend.

Do not modify Godot's C++ engine source to work around this restriction.

### 11. Visibility and occlusion culling

Implement multiple levels of visibility optimization:

- Object-level frustum culling.
- Cluster-level frustum culling.
- Distance culling.
- Backface or normal-cone culling where appropriate.
- Optional hierarchical Z-buffer occlusion culling.
- Visibility history.
- Conservative visibility bounds.

For Hi-Z culling:

- Correctly handle Godot's depth convention and reverse-Z where applicable.
- Generate or access compatible depth mipmaps.
- Avoid incorrectly culling visible geometry.
- Handle sudden camera movements.
- Handle newly visible objects.

Make advanced occlusion culling optional if the required rendering integration is unavailable.

### 12. Geometry streaming and memory management

Implement a modular geometry streaming system for large scenes.

Support:

- Geometry pages.
- On-demand loading.
- Asynchronous disk reading.
- Geometry decompression.
- GPU upload budgeting.
- CPU and GPU memory limits.
- Least-recently-used eviction.
- Camera-based prefetching.
- Background loading.
- Resident fallback geometry.

Never remove the only available representation of a visible region.

When higher-quality geometry is not loaded, continue displaying its available coarse representation.

Do not freeze the game or editor while loading geometry.

Provide configurable memory presets:

- Low: 128 MB.
- Balanced: 256 MB.
- High: 512 MB.
- Ultra: 1 GB.
- Custom.
- Automatic.

These are plugin geometry budgets, not guarantees of total GPU memory consumption.

### 13. Adaptive performance controller

Create an optional adaptive optimization system that dynamically adjusts geometry quality based on measured frame performance.

Allow users to select target frame rates:

- 30 FPS.
- 45 FPS.
- 60 FPS.
- 90 FPS.
- 120 FPS.
- Custom.

Monitor:

- CPU frame time.
- GPU frame time where available.
- Average FPS.
- Frame-time spikes.
- Visible triangle count.
- Visible cluster count.
- Geometry memory usage.

If performance decreases, gradually reduce geometry detail.

If sufficient performance becomes available, gradually increase geometry detail.

Implement:

- Moving averages.
- Hysteresis.
- Quality adjustment cooldown.
- Minimum and maximum quality limits.
- Configurable screen-space error.
- Frame-time stabilization.

Avoid rapid LOD oscillation.

Do not guarantee the selected FPS because other game systems can also affect performance.

### 14. Low-end hardware optimization

Make low-end computer support a primary differentiator.

Target testing on systems such as:

- Intel UHD integrated graphics.
- Older AMD integrated graphics.
- Intel Core i3 processors.
- Computers with 8 GB RAM.
- Systems without dedicated graphics memory.

Provide:

- Lower-memory meshlet configurations.
- Reduced GPU buffer allocations.
- CPU-based fallback.
- Optional worker-thread geometry processing.
- Adjustable preprocessing thread count.
- Reduced geometry upload bandwidth.
- Optional advanced feature disabling.
- Lightweight rendering presets.
- Compatibility renderer support through the fallback backend.

The editor must remain responsive while processing large models.

### 15. Godot editor integration

Create a professional editor dock named Geometry+.

Use Godot's native editor theme, typography, icons and spacing.

Do not design a web-style interface that looks disconnected from the Godot editor.

Provide the following sections:

**Overview**

- Plugin status.
- Current rendering backend.
- GPU capability information.
- Optimized object count.
- Current visible triangle count.
- Geometry memory usage.
- Performance summary.

**Optimization**

- Enable virtualized geometry.
- Optimize selected mesh.
- Optimize entire scene.
- Batch optimize assets.
- Rebuild optimized geometry.
- Restore original geometry.
- Cancel active processing.
- Processing progress.

**Rendering Settings**

- Automatic Mode.
- Compatibility Mode.
- GPU-Driven Mode.
- Target FPS.
- Geometry quality slider.
- Screen-space error threshold.
- LOD hysteresis.
- Occlusion culling.
- Frustum culling.
- Geometry streaming.
- Material preservation.
- Memory budget.

**Performance Presets**

- Battery Saver.
- Low-end PC.
- Balanced.
- High Quality.
- Ultra Quality.
- Custom.

**Debugging**

- Wireframe visualization.
- Meshlet boundaries.
- Color-coded LOD levels.
- Cluster bounding spheres.
- Visibility visualization.
- Hierarchy visualization.
- Geometry streaming residency.
- Frame-time graph.
- Original versus optimized geometry comparison.

Add useful tooltips explaining each advanced setting.

Disable unsupported controls and explain why they are unavailable.

### 16. One-click optimization workflow

Design the workflow to be extremely simple.

1. User imports a 3D model.
2. User selects the model in the scene.
3. User clicks Optimize Selected Mesh.
4. The plugin analyzes the geometry.
5. The plugin generates meshlets and the LOD hierarchy.
6. The plugin stores the optimized resource.
7. The plugin displays the optimized model.
8. The user can immediately test camera movement and performance.

Add an optional import setting called Generate Virtualized Geometry.

Support automatic regeneration when source geometry changes.

Cache optimized resources using a hash of the original geometry, plugin version and optimization settings.

Do not repeatedly rebuild unchanged assets.

### 17. Scene-wide optimization

Allow users to optimize an entire 3D scene.

Automatically identify:

- Large static meshes.
- Repeated objects.
- High-poly assets.
- Distant geometry.
- Potential instancing opportunities.
- Expensive geometry configurations.

Avoid automatically changing:

- Characters using skeletal animation.
- Dynamic meshes.
- Blend shape animations.
- Collision geometry.
- Particle systems.
- Transparent meshes that the backend cannot correctly render.

Show the user a preview of proposed modifications before applying them.

Support Undo and Redo.

Preserve scene node references, transforms, scripts, collision shapes and materials.

### 18. Geometry resource format

Create a versioned binary resource format for optimized geometry.

Possible extension: `.gplus`

Store:

- File format version.
- Original asset hash.
- Meshlet metadata.
- Hierarchy data.
- Vertex buffers.
- Index buffers.
- Material references.
- Bounding volumes.
- Geometric errors.
- Geometry page information.
- Compression metadata.
- Compatibility information.

Implement:

- Format validation.
- Bounds checking.
- Corruption detection.
- Cache invalidation.
- Version migration where practical.
- Graceful error messages.

Use safe Rust wherever possible.

Malformed resources must not crash the editor or exported game.

### 19. Godot node and resource integration

Expose suitable Godot classes through GDExtension or GDScript wrappers.

Suggested classes:

- GeometryPlusInstance3D.
- GeometryPlusMesh.
- GeometryPlusSettings.
- GeometryPlusBuilder.
- GeometryPlusManager.
- GeometryPlusStreamManager.
- GeometryPlusPerformanceMonitor.
- GeometryPlusDebugRenderer.

Use idiomatic Godot naming and resource management.

Allow developers to access runtime configuration through GDScript.

Provide signals for:

- Optimization started.
- Optimization progress.
- Optimization completed.
- Optimization failed.
- Rendering backend changed.
- Geometry streaming state changed.

Ensure optimized scenes work in exported games without requiring the editor plugin to be active.

### 20. Experimental software rasterization

Treat full Nanite-style software rasterization as an advanced research feature, not a requirement for the initial stable release.

Investigate:

- Compute shader rasterization.
- Subpixel triangle processing.
- Visibility buffers.
- Packed depth and primitive identifiers.
- Hardware and software rasterization hybrid pipelines.
- Material resolve stages.
- Atomic operation compatibility.

Do not assume 64-bit image atomics are available on all supported GPUs.

Implement this feature only after the hardware-rendering backend is stable and benchmarked.

Keep it behind an experimental feature flag.

Never advertise full Nanite compatibility until equivalent functionality has actually been demonstrated.

### 21. Benchmarking system

Create an integrated benchmarking tool.

Compare:

- Original unoptimized mesh.
- Godot's built-in mesh LOD.
- Geometry+ Compatibility Mode.
- Geometry+ GPU-Driven Mode.

Use identical camera paths, viewport resolution, lighting and rendering settings.

Measure:

- Average FPS.
- 1% low FPS.
- CPU frame time.
- GPU frame time where available.
- Original triangle count.
- Rendered triangle count where measurable.
- Draw calls.
- CPU memory consumption.
- Estimated or measured GPU memory consumption.
- Geometry preprocessing time.
- Optimized resource size.
- Scene loading time.

Clearly distinguish measured values from estimates.

Allow benchmark export as CSV or JSON.

Do not generate fake benchmark results or use hard-coded performance improvement percentages.

### 22. Example project and test scenes

Create a complete Godot demonstration project containing:

- A simple high-poly model.
- A large procedural terrain.
- A dense forest or repeated-object scene.
- A detailed static environment.
- Models with multiple materials.
- Models with UV textures.
- Models with disconnected geometry.
- Large scenes with multiple optimized objects.

Include a controllable camera and benchmarking interface.

Provide buttons for:

- Original rendering.
- Optimized rendering.
- Automatic mode.
- Compatibility mode.
- GPU-driven mode when supported.
- LOD visualization.
- Start benchmark.
- Reset benchmark.

Use procedurally generated or appropriately licensed assets.

### 23. Recommended project structure

Create a maintainable repository organized approximately as follows:

```text
GeometryPlus/
├── addons/
│   └── geometry_plus/
│       ├── plugin.cfg
│       ├── plugin.gd
│       ├── geometry_plus.gdextension
│       ├── bin/
│       ├── editor/
│       ├── inspector/
│       ├── runtime/
│       ├── resources/
│       ├── shaders/
│       ├── icons/
│       └── tools/
├── rust/
│   ├── Cargo.toml
│   ├── Cargo.lock
│   └── src/
│       ├── lib.rs
│       ├── geometry/
│       ├── meshlets/
│       ├── hierarchy/
│       ├── compression/
│       ├── culling/
│       ├── rendering/
│       ├── streaming/
│       ├── performance/
│       └── serialization/
├── demo/
├── tests/
├── benchmarks/
├── scripts/
├── docs/
├── .github/
│   └── workflows/
├── README.md
├── GOAL.md
├── ARCHITECTURE.md
├── DEVELOPMENT_STATUS.md
├── THIRD_PARTY.md
├── CHANGELOG.md
└── LICENSE
```

Modify this structure when justified by actual implementation requirements.

### 24. Dependencies and build system

Use:

- Rust stable.
- Godot-rust / gdext.
- Meshoptimizer or validated Rust bindings.
- Bytemuck where appropriate for GPU-compatible structures.
- GLSL compute shaders.
- GDScript editor integration.

Pin compatible dependency versions.

Do not blindly depend on the latest unstable master branch.

Select a specific stable Godot 4 version as the primary development target and document the supported compatibility range.

Provide automated build scripts.

Support Windows x86_64 and Linux x86_64 initially.

Add macOS and Android support after the main implementation is validated.

The final plugin must include precompiled native binaries for supported platforms so ordinary users do not need to install Rust or compile source code.

### 25. Development phases

**Phase 1 — Working foundation**

- Repository research.
- License verification.
- Rust GDExtension initialization.
- Editor plugin.
- Geometry resource format.
- Basic mesh processing.
- Working demo scene.
- Successful native build.

**Phase 2 — Continuous LOD**

- Meshlet generation.
- Cluster hierarchy.
- Boundary-aware simplification.
- CPU-based LOD selection.
- Compatibility rendering.
- Material preservation.
- Seamless LOD testing.

**Phase 3 — GPU acceleration**

- RenderingDevice integration.
- Compute shaders.
- GPU frustum culling.
- Hierarchy selection.
- Indirect rendering.
- Capability detection.
- Rendering fallback.

**Phase 4 — Memory and adaptive optimization**

- Geometry compression.
- Geometry streaming.
- Memory budgets.
- Adaptive quality.
- Performance presets.

**Phase 5 — Editor polish**

- Scene-wide optimization.
- Import integration.
- Debug visualizations.
- Resource management.
- Benchmarking.
- Documentation.

**Phase 6 — Stable release**

- Automated tests.
- Real Godot editor testing.
- Exported game testing.
- Performance comparison.
- Native binaries.
- Installation ZIP.
- Release notes.

**Phase 7 — Experimental research**

- Software rasterization.
- Visibility buffers.
- Advanced GPU-driven rendering.
- Additional hardware platforms.

Complete and validate each phase before expanding to the next one.

Do not sacrifice working functionality to claim that every feature has been implemented.

### 26. Automated testing

Implement automated tests for:

- Meshlet limits.
- Triangle and vertex indices.
- Hierarchy validity.
- Shared boundary preservation.
- Monotonic geometric errors.
- Valid LOD cuts.
- Buffer alignment.
- Binary serialization.
- Resource corruption handling.
- Geometry compression and decompression.
- Memory budget enforcement.
- GPU fallback behavior.
- Resource cleanup.
- Plugin enable and disable.
- Scene save and reload.
- Exported project functionality.

Test empty meshes, malformed geometry, extremely small meshes, large meshes and meshes with multiple surfaces.

Run:

- Cargo check.
- Cargo test.
- Cargo clippy.
- Cargo format checks.
- Release compilation.
- Godot project import and parser checks.
- Headless Godot tests where appropriate.
- Real GPU rendering tests where available.

Do not treat a headless test as proof that GPU rendering works.

### 27. Performance and stability requirements

Prioritize:

- Stable editor operation.
- Minimal runtime CPU overhead.
- Efficient GPU submission.
- Predictable memory usage.
- Responsiveness.
- Correct rendering.
- Safe fallback behavior.
- Visual quality.

Optimization must never destroy original user data.

Do not leak GPU resources, create excessive background threads or perform blocking geometry processing on the main thread.

If optimized rendering performs worse for a small mesh, allow the plugin to automatically retain ordinary Godot rendering.

### 28. Licensing and attribution

Release newly written project code under the MIT license unless a dependency or reused component requires a different compatible license.

Respect the original licenses of all reused components.

Preserve:

- Original copyright notices.
- License files.
- Attribution requirements.
- Source availability requirements.
- File-level obligations such as applicable MPL-2.0 requirements.

Do not relicense third-party code improperly.

Do not copy proprietary Unreal Engine Nanite source code.

Use the term Nanite-inspired for architectural comparisons only.

Geometry+ must remain an independent open-source project.

### 29. Installation and distribution

Create a distribution ZIP with the following structure:

```text
GeometryPlus-v0.1.0.zip
└── addons/
    └── geometry_plus/
        ├── plugin.cfg
        ├── plugin.gd
        ├── geometry_plus.gdextension
        ├── bin/
        ├── editor/
        ├── runtime/
        └── shaders/
```

Installation must be simple:

1. Download the ZIP.
2. Extract it into the user's Godot project.
3. Open Godot.
4. Open Project Settings.
5. Select Plugins.
6. Enable Geometry+.
7. Start optimizing meshes.

Prepare the project for eventual publication through GitHub and the Godot Asset Library.

Include installation instructions and troubleshooting documentation.

### 30. AI development environment instructions

You must generate actual project source files, not a browser preview of the proposed plugin.

If your environment cannot compile Rust, run Godot, access GitHub repositories or execute native GPU tests:

- Clearly identify the unavailable capabilities.
- Continue implementing the actual source code.
- Provide reproducible local build scripts.
- Provide GitHub Actions workflows for native compilation and automated tests.
- Provide a complete source project that can be exported.
- Provide instructions for compiling and testing on Windows and Linux.
- Clearly mark features that have not been tested.
- Never fabricate compiled binaries or successful test results.

If a downloadable ZIP cannot be generated, provide the complete exportable repository structure and source files.

Do not use a JavaScript frontend as a substitute for native Godot development.

### 31. Final deliverables

Provide:

1. Complete plugin source code.
2. Rust geometry processing library.
3. Godot editor integration.
4. Native GDExtension configuration.
5. Compute shaders.
6. Working hierarchical LOD implementation.
7. Compatibility rendering backend.
8. GPU-driven backend when validated.
9. Example Godot project.
10. Automated tests.
11. Benchmarking tools.
12. Build and release workflows.
13. Installation documentation.
14. Third-party license documentation.
15. Development status report.
16. Installable ZIP with native binaries when compilation is available.

### 32. Final implementation report

At the end of each development phase, report:

- Features implemented.
- Features tested successfully.
- Features implemented but not tested.
- Known bugs.
- Unsupported features.
- Open-source components reused.
- Build results.
- Benchmark results, if actually measured.
- Remaining work.

Maintain `GOAL.md` as the project's persistent requirements and `DEVELOPMENT_STATUS.md` as the current progress record.

### Final instruction

Start by inspecting the referenced open-source projects and designing the unified architecture.

Then immediately implement the foundational working Godot plugin and Rust GDExtension.

Do not stop after generating a development plan, mockup or explanation.

Build incrementally, validate each component and produce a real, usable plugin.

The long-term objective is to create one of the most accessible open-source virtualized geometry and automatic 3D optimization systems for Godot, with particular attention to low-end computers and ease of installation.
