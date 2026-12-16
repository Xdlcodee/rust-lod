extends Node3D

@onready var _camera: Camera3D = $Camera3D
@onready var _showcase: Node3D = $ProceduralShowcase
@onready var _bench: GeometryPlusBenchmarkRunner = $BenchmarkRunner
@onready var _telemetry_label: Label = %TelemetryLabel
@onready var _bench_result_label: Label = %BenchResultLabel

var _settings: Resource = null
var _manager: Object = null
var _yaw: float = 0.0
var _pitch: float = -0.35
var _rotating: bool = false
var _active_label: String = "Original"


func _ready() -> void:
	if ClassDB.class_exists(&"GeometryPlusSettings"):
		_settings = ClassDB.instantiate(&"GeometryPlusSettings")
	if ClassDB.class_exists(&"GeometryPlusManager"):
		_manager = ClassDB.instantiate(&"GeometryPlusManager")
		_manager.call("probe_capabilities")
		_manager.call("apply_render_mode", 0)

	_showcase.call("build_showcase", _settings)
	_bench.benchmark_finished.connect(_on_benchmark_finished)


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_RIGHT:
		_rotating = event.pressed
	elif event is InputEventMouseMotion and _rotating:
		_yaw -= event.relative.x * 0.004
		_pitch = clampf(_pitch - event.relative.y * 0.004, -1.4, 1.4)
		_camera.rotation = Vector3(_pitch, _yaw, 0.0)


func _process(delta: float) -> void:
	var dir := Vector3.ZERO
	if Input.is_key_pressed(KEY_W):
		dir -= _camera.global_transform.basis.z
	if Input.is_key_pressed(KEY_S):
		dir += _camera.global_transform.basis.z
	if Input.is_key_pressed(KEY_A):
		dir -= _camera.global_transform.basis.x
	if Input.is_key_pressed(KEY_D):
		dir += _camera.global_transform.basis.x
	if dir.length_squared() > 0.0:
		_camera.global_position += dir.normalized() * delta * 18.0

	var fps := Engine.get_frames_per_second()
	var tris := int(Performance.get_monitor(Performance.RENDER_TOTAL_PRIMITIVES_IN_FRAME))
	var draws := int(Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME))
	_telemetry_label.text = "%s | FPS: %d | Tris: %d | Draws: %d" % [_active_label, fps, tris, draws]


func _on_original_pressed() -> void:
	_active_label = "Original"
	_showcase.call("set_optimized_active", false)


func _on_optimized_pressed() -> void:
	_active_label = "Geometry+ Optimized"
	_showcase.call("set_optimized_active", true)


func _on_auto_pressed() -> void:
	if _manager != null:
		_active_label = "Geometry+ (" + str(_manager.call("apply_render_mode", 0)) + ")"
		_showcase.call("set_optimized_active", true)


func _on_compat_pressed() -> void:
	if _manager != null:
		_active_label = "Geometry+ (" + str(_manager.call("apply_render_mode", 1)) + ")"
		_showcase.call("set_optimized_active", true)


func _on_gpu_pressed() -> void:
	if _manager != null:
		_active_label = "Geometry+ (" + str(_manager.call("apply_render_mode", 2)) + ")"
		_showcase.call("set_optimized_active", true)


func _on_lod_vis_toggled(toggled: bool) -> void:
	get_viewport().debug_draw = Viewport.DEBUG_DRAW_WIREFRAME if toggled else Viewport.DEBUG_DRAW_DISABLED


func _on_start_bench_pressed() -> void:
	_bench_result_label.text = "Benchmark: Running (5.0s)..."
	_bench.start_run(_active_label, 5.0)


func _on_reset_bench_pressed() -> void:
	_bench.reset()
	_bench_result_label.text = "Benchmark: Idle"


func _on_benchmark_finished(results: Array[Dictionary]) -> void:
	if results.is_empty():
		return
	var r := results[0]
	var m: Dictionary = r.get("measured", {})
	_bench_result_label.text = "Avg FPS: %.1f | 1%% Low: %.1f | Tris: %d | Draws: %d" % [
		float(m.get("avg_fps", 0.0)),
		float(m.get("one_percent_low_fps", 0.0)),
		int(m.get("rendered_triangles_avg", 0)),
		int(m.get("draw_calls_avg", 0)),
	]
