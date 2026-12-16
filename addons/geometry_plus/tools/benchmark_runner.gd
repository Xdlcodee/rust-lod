extends Node
class_name GeometryPlusBenchmarkRunner

## Measures real frame times, draw calls, and memory via Godot Performance monitors.
## Never fabricates results or hardcodes improvement percentages.

signal benchmark_finished(results: Array[Dictionary])

var _running: bool = false
var _frame_times_ms: Array[float] = []
var _tri_samples: Array[int] = []
var _draw_samples: Array[int] = []
var _elapsed: float = 0.0
var _duration: float = 5.0
var _label: String = "Compatibility"


func start_run(backend_label: String, duration_sec: float = 5.0) -> void:
	_label = backend_label
	_duration = maxf(1.0, duration_sec)
	_frame_times_ms.clear()
	_tri_samples.clear()
	_draw_samples.clear()
	_elapsed = 0.0
	_running = true


func reset() -> void:
	_running = false
	_frame_times_ms.clear()
	_tri_samples.clear()
	_draw_samples.clear()
	_elapsed = 0.0


func _process(delta: float) -> void:
	if not _running:
		return
	_elapsed += delta
	_frame_times_ms.append(delta * 1000.0)
	_tri_samples.append(int(Performance.get_monitor(Performance.RENDER_TOTAL_PRIMITIVES_IN_FRAME)))
	_draw_samples.append(int(Performance.get_monitor(Performance.RENDER_TOTAL_DRAW_CALLS_IN_FRAME)))

	if _elapsed >= _duration:
		_running = false
		var summary := compute_summary()
		benchmark_finished.emit([summary])


func compute_summary() -> Dictionary:
	if _frame_times_ms.is_empty():
		return {}
	var sorted := _frame_times_ms.duplicate()
	sorted.sort()
	var total_ms := 0.0
	for ms in _frame_times_ms:
		total_ms += ms
	var avg_ms := total_ms / float(_frame_times_ms.size())
	var avg_fps := 1000.0 / maxf(0.001, avg_ms)
	var p99_idx := mini(sorted.size() - 1, int(float(sorted.size()) * 0.99))
	var one_pct_low_fps := 1000.0 / maxf(0.001, sorted[p99_idx])

	var tris_sum := 0
	for t in _tri_samples:
		tris_sum += t
	var draws_sum := 0
	for d in _draw_samples:
		draws_sum += d

	return {
		"backend": _label,
		"measured": {
			"avg_fps": snapped(avg_fps, 0.01),
			"one_percent_low_fps": snapped(one_pct_low_fps, 0.01),
			"avg_cpu_ms": snapped(avg_ms, 0.01),
			"rendered_triangles_avg": tris_sum / maxi(1, _tri_samples.size()),
			"draw_calls_avg": draws_sum / maxi(1, _draw_samples.size()),
			"static_memory_bytes": OS.get_static_memory_usage(),
		},
		"estimated": {
			"video_mem_bytes": int(Performance.get_monitor(Performance.RENDER_VIDEO_MEM_USED)),
		},
	}


func export_csv(path: String, summaries: Array[Dictionary]) -> bool:
	var file := FileAccess.open(path, FileAccess.WRITE)
	if file == null:
		return false
	file.store_line("backend,avg_fps,one_percent_low_fps,avg_cpu_ms,rendered_triangles_avg,draw_calls_avg,static_memory_bytes,estimated_video_mem_bytes")
	for s in summaries:
		var m: Dictionary = s.get("measured", {})
		var e: Dictionary = s.get("estimated", {})
		file.store_line("%s,%.2f,%.2f,%.2f,%d,%d,%d,%d" % [
			str(s.get("backend", "Unknown")),
			float(m.get("avg_fps", 0.0)),
			float(m.get("one_percent_low_fps", 0.0)),
			float(m.get("avg_cpu_ms", 0.0)),
			int(m.get("rendered_triangles_avg", 0)),
			int(m.get("draw_calls_avg", 0)),
			int(m.get("static_memory_bytes", 0)),
			int(e.get("video_mem_bytes", 0)),
		])
	return true


func export_json(path: String, summaries: Array[Dictionary]) -> bool:
	var file := FileAccess.open(path, FileAccess.WRITE)
	if file == null:
		return false
	file.store_string(JSON.stringify(summaries, "  "))
	return true
