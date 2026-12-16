@tool
extends EditorScenePostImportPlugin

const OPT_GENERATE := "geometry_plus/generate_virtualized_geometry"


func _get_import_options(path: String) -> void:
	var ext := path.get_extension().to_lower()
	if ext in ["gltf", "glb", "obj", "fbx", "blend", "dae"]:
		add_import_option_advanced(TYPE_BOOL, OPT_GENERATE, false)


func _post_process(scene: Node) -> void:
	var generate := false
	if get_option_value(OPT_GENERATE) != null:
		generate = bool(get_option_value(OPT_GENERATE))
	if not generate:
		return

	if not ClassDB.class_exists(&"GeometryPlusBuilder"):
		push_warning("Geometry+: Native GDExtension not loaded; skipping post-import optimization.")
		return

	var builder := ClassDB.instantiate(&"GeometryPlusBuilder")
	var settings := ClassDB.instantiate(&"GeometryPlusSettings")
	_process_node_recursive(scene, builder, settings)
	builder.free()


func _process_node_recursive(node: Node, builder: Object, settings: Object) -> void:
	if node is MeshInstance3D:
		var mi := node as MeshInstance3D
		if mi.mesh is ArrayMesh and mi.skin == null:
			var gp_mesh := builder.call("build_from_array_mesh_sync", mi.mesh, settings)
			if gp_mesh != null:
				mi.set_meta(&"geometry_plus_mesh", gp_mesh)
	for child in node.get_children():
		_process_node_recursive(child, builder, settings)
