extends SceneTree

## Headless Godot 4 smoke test script.
## Run with: godot --headless --path demo --script ../tests/godot/test_plugin_smoke.gd

func _init() -> void:
	print("[Geometry+ Smoke Test] Starting headless verification...")
	var classes := [
		&"GeometryPlusSettings",
		&"GeometryPlusMesh",
		&"GeometryPlusBuilder",
		&"GeometryPlusInstance3D",
		&"GeometryPlusManager",
		&"GeometryPlusStreamManager",
		&"GeometryPlusPerformanceMonitor",
		&"GeometryPlusDebugRenderer",
	]
	for cls in classes:
		if not ClassDB.class_exists(cls):
			push_error("Missing GDExtension class: %s" % cls)
			quit(1)
			return

	var builder := ClassDB.instantiate(&"GeometryPlusBuilder")
	var settings := ClassDB.instantiate(&"GeometryPlusSettings")

	var st := SurfaceTool.new()
	st.begin(Mesh.PRIMITIVE_TRIANGLES)
	var box := BoxMesh.new()
	box.subdivide_width = 4
	box.subdivide_height = 4
	box.subdivide_depth = 4
	st.append_from(box, 0, Transform3D.IDENTITY)
	var arr_mesh := st.commit()

	var gp_mesh: Resource = builder.call("build_from_array_mesh_sync", arr_mesh, settings)
	if gp_mesh == null or not gp_mesh.call("is_valid_gplus"):
		push_error("Failed to build valid GeometryPlusMesh in headless smoke test")
		quit(1)
		return

	print("[Geometry+ Smoke Test] Built meshlets: %d, LOD levels: %d" % [
		int(gp_mesh.get("meshlet_count")),
		int(gp_mesh.get("lod_levels")),
	])
	builder.free()
	quit(0)
