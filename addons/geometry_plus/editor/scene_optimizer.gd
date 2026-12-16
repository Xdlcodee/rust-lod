@tool
extends RefCounted

var undo_redo: EditorUndoRedoManager = null
var settings: Resource = null


class OptimizationCandidate:
	var node: MeshInstance3D
	var reason: String
	var triangle_count: int
	var eligible: bool

	func _init(n: MeshInstance3D, tris: int, ok: bool, msg: String) -> void:
		node = n
		triangle_count = tris
		eligible = ok
		reason = msg


func scan_scene(root: Node) -> Array[OptimizationCandidate]:
	var out: Array[OptimizationCandidate] = []
	if root == null:
		return out
	_scan_recursive(root, out)
	return out


func _scan_recursive(node: Node, out: Array[OptimizationCandidate]) -> void:
	if node is MeshInstance3D:
		var mi := node as MeshInstance3D
		var reason := ""
		var eligible := true
		var tris := 0

		if mi.mesh == null:
			eligible = false
			reason = "No mesh assigned"
		elif mi.skin != null or _has_skeleton_ancestor(mi):
			eligible = false
			reason = "Skipped: Skeletal animation mesh"
		elif mi.mesh is ArrayMesh and mi.mesh.get_blend_shape_count() > 0:
			eligible = false
			reason = "Skipped: Blend shape animation"
		elif _has_transparent_material(mi):
			eligible = false
			reason = "Skipped: Transparent material"
		else:
			tris = _count_mesh_triangles(mi.mesh)
			if tris < 64:
				eligible = false
				reason = "Skipped: Small mesh (%d tris)" % tris
			else:
				reason = "Eligible (%d tris)" % tris

		out.append(OptimizationCandidate.new(mi, tris, eligible, reason))

	for child in node.get_children():
		_scan_recursive(child, out)


func apply_optimization_to_candidates(
	candidates: Array[OptimizationCandidate],
	builder: Object,
	cache_dir: String = "res://.geometry_plus_cache"
) -> int:
	if builder == null or undo_redo == null:
		return 0

	DirAccess.make_dir_recursive_absolute(ProjectSettings.globalize_path(cache_dir))

	var applied := 0
	undo_redo.create_action("Geometry+: Optimize Scene Meshes")

	for cand in candidates:
		if not cand.eligible or cand.node == null or not is_instance_valid(cand.node):
			continue
		var mi := cand.node
		var array_mesh := _to_array_mesh(mi.mesh)
		if array_mesh == null:
			continue

		var gp_mesh: Resource = builder.call("build_from_array_mesh_sync", array_mesh, settings)
		if gp_mesh == null:
			continue

		var hash_hex: String = gp_mesh.get("source_hash_hex")
		var gplus_path := "%s/%s.gplus" % [cache_dir, hash_hex.substr(0, 16)]
		gp_mesh.call("save_gplus_file", gplus_path)

		var gp_inst := ClassDB.instantiate(&"GeometryPlusInstance3D") as Node3D
		gp_inst.name = mi.name + "_GeometryPlus"
		gp_inst.set("geometry_mesh", gp_mesh)
		gp_inst.set("settings", settings)
		gp_inst.transform = Transform3D.IDENTITY

		undo_redo.add_do_method(mi, &"add_child", gp_inst)
		undo_redo.add_do_property(mi, &"visible", false)
		undo_redo.add_do_meta(mi, &"geometry_plus_original_mesh", mi.mesh)
		undo_redo.add_do_reference(gp_inst)

		undo_redo.add_undo_method(mi, &"remove_child", gp_inst)
		undo_redo.add_undo_property(mi, &"visible", true)
		applied += 1

	undo_redo.commit_action()
	return applied


func restore_selected_mesh(mi: MeshInstance3D) -> bool:
	if mi == null or undo_redo == null:
		return false
	var removed := false
	undo_redo.create_action("Geometry+: Restore Original Mesh")
	for child in mi.get_children():
		if child.get_class() == "GeometryPlusInstance3D":
			undo_redo.add_do_method(mi, &"remove_child", child)
			undo_redo.add_undo_method(mi, &"add_child", child)
			undo_redo.add_undo_reference(child)
			removed = true
	undo_redo.add_do_property(mi, &"visible", true)
	undo_redo.add_undo_property(mi, &"visible", false)
	undo_redo.commit_action()
	return removed


func _to_array_mesh(mesh: Mesh) -> ArrayMesh:
	if mesh is ArrayMesh:
		return mesh as ArrayMesh
	var arr := ArrayMesh.new()
	for s in range(mesh.get_surface_count()):
		var arrays := mesh.surface_get_arrays(s)
		arr.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
		var mat := mesh.surface_get_material(s)
		if mat != null:
			arr.surface_set_material(s, mat)
	return arr


func _count_mesh_triangles(mesh: Mesh) -> int:
	var total := 0
	for s in range(mesh.get_surface_count()):
		var arrays := mesh.surface_get_arrays(s)
		var indices: PackedInt32Array = arrays[Mesh.ARRAY_INDEX]
		if not indices.is_empty():
			total += indices.size() / 3
		else:
			var verts: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
			total += verts.size() / 3
	return total


func _has_skeleton_ancestor(node: Node) -> bool:
	var cur := node.get_parent()
	while cur != null:
		if cur is Skeleton3D:
			return true
		cur = cur.get_parent()
	return false


func _has_transparent_material(mi: MeshInstance3D) -> bool:
	if mi.material_override is BaseMaterial3D:
		if (mi.material_override as BaseMaterial3D).transparency != BaseMaterial3D.TRANSPARENCY_DISABLED:
			return true
	if mi.mesh != null:
		for s in range(mi.mesh.get_surface_count()):
			var mat := mi.mesh.surface_get_material(s)
			if mat is BaseMaterial3D and (mat as BaseMaterial3D).transparency != BaseMaterial3D.TRANSPARENCY_DISABLED:
				return true
	return false
