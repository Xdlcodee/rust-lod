@tool
extends VBoxContainer

var _plugin: EditorPlugin = null
var _scene_optimizer: RefCounted = null
var _settings: Resource = null
var _builder: Object = null
var _manager: Object = null
var _stream_mgr: Object = null

@onready var _status_label: Label = %StatusLabel
@onready var _backend_label: Label = %BackendLabel
@onready var _gpu_label: Label = %GpuLabel
@onready var _stats_label: Label = %StatsLabel
@onready var _progress_bar: ProgressBar = %ProgressBar
@onready var _render_mode_opt: OptionButton = %RenderModeOption
@onready var _preset_opt: OptionButton = %PresetOption
@onready var _target_fps_opt: OptionButton = %TargetFpsOption
@onready var _memory_opt: OptionButton = %MemoryOption
@onready var _error_slider: HSlider = %ErrorSlider
@onready var _hyst_slider: HSlider = %HystSlider
@onready var _occlusion_check: CheckBox = %OcclusionCheck
@onready var _frustum_check: CheckBox = %FrustumCheck
@onready var _streaming_check: CheckBox = %StreamingCheck
@onready var _material_check: CheckBox = %MaterialCheck
@onready var _debug_opt: OptionButton = %DebugOption
@onready var _cancel_btn: Button = %CancelButton
@onready var _preview_dialog: ConfirmationDialog = %PreviewDialog
@onready var _preview_tree: Tree = %PreviewTree

var _pending_candidates: Array = []


func setup(plugin: EditorPlugin, optimizer: RefCounted, settings: Resource) -> void:
	_plugin = plugin
	_scene_optimizer = optimizer
	_settings = settings


func _ready() -> void:
	if not Engine.is_editor_hint():
		return

	if ClassDB.class_exists(&"GeometryPlusBuilder"):
		_builder = ClassDB.instantiate(&"GeometryPlusBuilder")
		_builder.connect(&"optimization_progress", _on_build_progress)
		_builder.connect(&"optimization_completed", _on_build_completed)
		_builder.connect(&"optimization_failed", _on_build_failed)
	if ClassDB.class_exists(&"GeometryPlusManager"):
		_manager = ClassDB.instantiate(&"GeometryPlusManager")
		var cap_summary: String = _manager.call("probe_capabilities")
		_gpu_label.text = "GPU: " + cap_summary
		var active: String = _manager.call("apply_render_mode", 0)
		_backend_label.text = "Backend: " + active
		var gpu_ok: bool = _manager.call("is_gpu_driven_supported")
		if not gpu_ok:
			_render_mode_opt.set_item_disabled(2, true)
			_render_mode_opt.set_item_tooltip(2, "Unavailable: active renderer lacks RenderingDevice compute/indirect support")
			_occlusion_check.disabled = true
			_occlusion_check.tooltip_text = "Disabled: Hi-Z occlusion culling requires RenderingDevice compute support"
	else:
		_status_label.text = "Status: Native GDExtension not compiled/loaded"

	if ClassDB.class_exists(&"GeometryPlusStreamManager"):
		_stream_mgr = ClassDB.instantiate(&"GeometryPlusStreamManager")

	_status_label.text = "Status: Ready (Offline)" if _builder != null else "Status: Missing native binary in bin/"


func _process(_delta: float) -> void:
	if _builder != null:
		_builder.call("poll_async")


func _on_optimize_selected_pressed() -> void:
	if _plugin == null or _builder == null:
		return
	var sel := _plugin.get_editor_interface().get_selection().get_selected_nodes()
	var targets: Array = []
	for node in sel:
		if node is MeshInstance3D:
			var arr := _scene_optimizer.call("_to_array_mesh", (node as MeshInstance3D).mesh)
			if arr != null:
				var tris: int = _scene_optimizer.call("_count_mesh_triangles", (node as MeshInstance3D).mesh)
				targets.append(_scene_optimizer.OptimizationCandidate.new(node, tris, true, "Selected"))
	if targets.is_empty():
		_status_label.text = "Status: Select a MeshInstance3D first"
		return
	var count: int = _scene_optimizer.call("apply_optimization_to_candidates", targets, _builder)
	_status_label.text = "Status: Optimized %d selected mesh(es)" % count


func _on_optimize_scene_pressed() -> void:
	if _plugin == null or _scene_optimizer == null:
		return
	var root := _plugin.get_editor_interface().get_edited_scene_root()
	if root == null:
		_status_label.text = "Status: No active 3D scene open"
		return
	_pending_candidates = _scene_optimizer.call("scan_scene", root)
	_preview_tree.clear()
	var tree_root := _preview_tree.create_item()
	_preview_tree.set_column_title(0, "Node")
	_preview_tree.set_column_title(1, "Action")
	for c in _pending_candidates:
		var item := _preview_tree.create_item(tree_root)
		item.set_text(0, c.node.name)
		item.set_text(1, c.reason)
	_preview_dialog.popup_centered(Vector2i(520, 360))


func _on_preview_dialog_confirmed() -> void:
	if _builder == null:
		return
	var applied: int = _scene_optimizer.call("apply_optimization_to_candidates", _pending_candidates, _builder)
	_status_label.text = "Status: Applied optimization to %d scene mesh(es)" % applied


func _on_restore_pressed() -> void:
	if _plugin == null or _scene_optimizer == null:
		return
	var sel := _plugin.get_editor_interface().get_selection().get_selected_nodes()
	var restored := 0
	for node in sel:
		if node is MeshInstance3D:
			if _scene_optimizer.call("restore_selected_mesh", node):
				restored += 1
	_status_label.text = "Status: Restored %d original mesh(es)" % restored


func _on_cancel_pressed() -> void:
	if _builder != null:
		_builder.call("cancel_async")
		_cancel_btn.disabled = true


func _on_render_mode_selected(index: int) -> void:
	if _settings != null:
		_settings.set("render_mode", index)
	if _manager != null:
		var name: String = _manager.call("apply_render_mode", index)
		var fallback: String = _manager.call("get_fallback_reason")
		_backend_label.text = "Backend: " + name + (" (" + fallback + ")" if not fallback.is_empty() else "")


func _on_preset_selected(index: int) -> void:
	if _settings != null:
		_settings.call("apply_preset", index)
		_error_slider.value = float(_settings.get("error_threshold_px"))


func _on_target_fps_selected(index: int) -> void:
	var fps_table := [30.0, 45.0, 60.0, 90.0, 120.0]
	if _settings != null and index < fps_table.size():
		_settings.set("target_fps", fps_table[index])


func _on_memory_selected(index: int) -> void:
	if _settings != null:
		_settings.set("memory_budget_preset", index)
	if _stream_mgr != null:
		_stream_mgr.call("set_memory_preset", index, int(_settings.get("custom_memory_mb")) if _settings != null else 256)


func _on_error_changed(val: float) -> void:
	if _settings != null:
		_settings.set("error_threshold_px", val)


func _on_hyst_changed(val: float) -> void:
	if _settings != null:
		_settings.set("lod_hysteresis_px", val)


func _on_debug_selected(index: int) -> void:
	if _plugin == null:
		return
	var vp := _plugin.get_editor_interface().get_editor_viewport_3d(0)
	if vp != null:
		vp.debug_draw = Viewport.DEBUG_DRAW_WIREFRAME if index == 1 else Viewport.DEBUG_DRAW_DISABLED


func _on_build_progress(progress: float, stage: String) -> void:
	_progress_bar.value = progress * 100.0
	_status_label.text = "Status: %s (%.0f%%)" % [stage, progress * 100.0]
	_cancel_btn.disabled = false


func _on_build_completed(gp_mesh: Resource) -> void:
	_progress_bar.value = 100.0
	_cancel_btn.disabled = true
	if gp_mesh != null:
		_stats_label.text = "Meshlets: %d | LODs: %d | Build: %.1f ms" % [
			int(gp_mesh.get("meshlet_count")),
			int(gp_mesh.get("lod_levels")),
			float(gp_mesh.get("preprocess_ms")),
		]


func _on_build_failed(reason: String) -> void:
	_cancel_btn.disabled = true
	_status_label.text = "Status: Failed - " + reason
