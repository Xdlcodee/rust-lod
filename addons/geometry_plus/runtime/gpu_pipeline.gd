extends RefCounted
class_name GeometryPlusGpuPipeline

## RenderingDevice Compute Pipeline Coordinator for GPU-Driven Meshlet Culling & Indirect Compaction.
## Safely validates device/shader creation on the render thread and cleans up all RIDs on teardown.
## Automatically signals fallback to Compatibility Mode if unsupported or initialization fails.

signal fallback_triggered(reason: String)

const CULL_SHADER_PATH := "res://addons/geometry_plus/shaders/cull_meshlets.glsl"
const COMPACT_SHADER_PATH := "res://addons/geometry_plus/shaders/compact_indirect.glsl"

var _rd: RenderingDevice = null
var _cull_shader: RID = RID()
var _cull_pipeline: RID = RID()
var _compact_shader: RID = RID()
var _compact_pipeline: RID = RID()
var _meshlet_buf: RID = RID()
var _hierarchy_buf: RID = RID()
var _visible_buf: RID = RID()
var _counter_buf: RID = RID()
var _indirect_buf: RID = RID()
var _uniform_buf: RID = RID()
var _initialized: bool = false


func initialize_on_render_thread() -> bool:
	_rd = RenderingServer.get_rendering_device()
	if _rd == null:
		fallback_triggered.emit("RenderingDevice unavailable (Compatibility / GLES3 renderer active)")
		return false

	_cull_shader = _compile_compute_shader(CULL_SHADER_PATH)
	_compact_shader = _compile_compute_shader(COMPACT_SHADER_PATH)
	if not _cull_shader.is_valid() or not _compact_shader.is_valid():
		cleanup()
		fallback_triggered.emit("Failed to compile GPU compute shaders; falling back to Compatibility Mode")
		return false

	_cull_pipeline = _rd.compute_pipeline_create(_cull_shader)
	_compact_pipeline = _rd.compute_pipeline_create(_compact_shader)
	if not _cull_pipeline.is_valid() or not _compact_pipeline.is_valid():
		cleanup()
		fallback_triggered.emit("Failed to create compute pipelines; falling back to Compatibility Mode")
		return false

	_initialized = true
	return true


func is_ready() -> bool:
	return _initialized and _rd != null


func upload_mesh_buffers(
	meshlet_bytes: PackedByteArray,
	hierarchy_bytes: PackedByteArray,
	max_meshlets: int
) -> bool:
	if not is_ready() or meshlet_bytes.is_empty():
		return false

	_free_buffer(_meshlet_buf)
	_free_buffer(_hierarchy_buf)
	_free_buffer(_visible_buf)
	_free_buffer(_counter_buf)
	_free_buffer(_indirect_buf)
	_free_buffer(_uniform_buf)

	_meshlet_buf = _rd.storage_buffer_create(meshlet_bytes.size(), meshlet_bytes)
	var h_bytes := hierarchy_bytes if not hierarchy_bytes.is_empty() else PackedByteArray([0, 0, 0, 0])
	_hierarchy_buf = _rd.storage_buffer_create(h_bytes.size(), h_bytes)
	_visible_buf = _rd.storage_buffer_create(maxi(4, max_meshlets * 4))
	_counter_buf = _rd.storage_buffer_create(4, PackedByteArray([0, 0, 0, 0]))
	_indirect_buf = _rd.storage_buffer_create(maxi(20, max_meshlets * 20))
	_uniform_buf = _rd.uniform_buffer_create(160)
	return _meshlet_buf.is_valid() and _indirect_buf.is_valid()


func dispatch_cull_and_compact(uniform_bytes: PackedByteArray, meshlet_count: int) -> void:
	if not is_ready() or not _meshlet_buf.is_valid() or meshlet_count <= 0:
		return

	# Reset atomic counter to zero without CPU-GPU readback stall
	_rd.buffer_clear(_counter_buf, 0, 4)
	_rd.buffer_update(_uniform_buf, 0, uniform_bytes.size(), uniform_bytes)

	var cull_uniforms: Array[RDUniform] = [
		_make_storage_uniform(0, _meshlet_buf),
		_make_storage_uniform(1, _hierarchy_buf),
		_make_storage_uniform(2, _visible_buf),
		_make_storage_uniform(3, _counter_buf),
		_make_ubo_uniform(4, _uniform_buf),
	]
	var cull_set := _rd.uniform_set_create(cull_uniforms, _cull_shader, 0)
	var cl := _rd.compute_list_begin()
	_rd.compute_list_bind_compute_pipeline(cl, _cull_pipeline)
	_rd.compute_list_bind_uniform_set(cl, cull_set, 0)
	_rd.compute_list_dispatch(cl, ceili(float(meshlet_count) / 64.0), 1, 1)
	_rd.compute_list_add_barrier(_rd)

	var compact_uniforms: Array[RDUniform] = [
		_make_storage_uniform(0, _meshlet_buf),
		_make_storage_uniform(1, _visible_buf),
		_make_storage_uniform(2, _counter_buf),
		_make_storage_uniform(3, _indirect_buf),
	]
	var compact_set := _rd.uniform_set_create(compact_uniforms, _compact_shader, 0)
	_rd.compute_list_bind_compute_pipeline(cl, _compact_pipeline)
	_rd.compute_list_bind_uniform_set(cl, compact_set, 0)
	_rd.compute_list_dispatch(cl, ceili(float(meshlet_count) / 64.0), 1, 1)
	_rd.compute_list_end()

	_free_rid(cull_set)
	_free_rid(compact_set)


func cleanup() -> void:
	if _rd == null:
		return
	_free_buffer(_meshlet_buf)
	_free_buffer(_hierarchy_buf)
	_free_buffer(_visible_buf)
	_free_buffer(_counter_buf)
	_free_buffer(_indirect_buf)
	_free_buffer(_uniform_buf)
	_free_rid(_cull_pipeline)
	_free_rid(_compact_pipeline)
	_free_rid(_cull_shader)
	_free_rid(_compact_shader)
	_initialized = false


func _compile_compute_shader(path: String) -> RID:
	var file := FileAccess.open(path, FileAccess.READ)
	if file == null:
		return RID()
	var src := RDShaderSource.new()
	src.language = RenderingDevice.SHADER_LANGUAGE_GLSL
	src.source_compute = file.get_as_text()
	var spirv := _rd.shader_compile_spirv_from_source(src)
	if not spirv.compile_error_compute.is_empty():
		push_warning("Geometry+ shader compile warning (%s): %s" % [path, spirv.compile_error_compute])
		return RID()
	return _rd.shader_create_from_spirv(spirv)


func _make_storage_uniform(binding: int, buf: RID) -> RDUniform:
	var u := RDUniform.new()
	u.uniform_type = RenderingDevice.UNIFORM_TYPE_STORAGE_BUFFER
	u.binding = binding
	u.add_id(buf)
	return u


func _make_ubo_uniform(binding: int, buf: RID) -> RDUniform:
	var u := RDUniform.new()
	u.uniform_type = RenderingDevice.UNIFORM_TYPE_UNIFORM_BUFFER
	u.binding = binding
	u.add_id(buf)
	return u


func _free_buffer(rid: RID) -> void:
	_free_rid(rid)


func _free_rid(rid: RID) -> void:
	if _rd != null and rid.is_valid():
		_rd.free_rid(rid)
