extends Node3D

## Procedurally generates all required demonstration geometries:
## 1. High-poly sculpted monolith
## 2. Large procedural terrain
## 3. Dense repeated-object forest
## 4. Multi-material & UV-textured geometry + disconnected islands

var original_nodes: Array[MeshInstance3D] = []
var optimized_nodes: Array[Node3D] = []


func build_showcase(settings: Resource) -> void:
	var builder: Object = null
	if ClassDB.class_exists(&"GeometryPlusBuilder"):
		builder = ClassDB.instantiate(&"GeometryPlusBuilder")

	# 1. Procedural Terrain (multi-surface UV-mapped)
	var terrain_mesh := _make_terrain_mesh(80, 80, 120.0)
	_spawn_pair("Terrain", terrain_mesh, Vector3.ZERO, builder, settings)

	# 2. High-poly hero monolith
	var monolith_mesh := _make_high_poly_monolith(48, 64)
	_spawn_pair("HighPolyMonolith", monolith_mesh, Vector3(0.0, 2.0, 0.0), builder, settings)

	# 3. Multi-material & disconnected cluster monument
	var multi_mat := _make_multi_material_disconnected_mesh()
	_spawn_pair("MultiMaterialDisconnected", multi_mat, Vector3(-14.0, 1.0, -6.0), builder, settings)

	# 4. Dense forest / repeated objects
	var tree_mesh := _make_pine_mesh()
	for i in range(36):
		var angle := float(i) * 0.42
		var radius := 12.0 + float(i) * 0.85
		var pos := Vector3(cos(angle) * radius, 0.0, sin(angle) * radius)
		_spawn_pair("Pine_%02d" % i, tree_mesh, pos, builder, settings)

	if builder != null:
		builder.free()


func _spawn_pair(
	label: String,
	mesh: ArrayMesh,
	pos: Vector3,
	builder: Object,
	settings: Resource
) -> void:
	var orig := MeshInstance3D.new()
	orig.name = label + "_Original"
	orig.mesh = mesh
	orig.position = pos
	add_child(orig)
	original_nodes.append(orig)

	if builder != null and ClassDB.class_exists(&"GeometryPlusInstance3D"):
		var gp_mesh: Resource = builder.call("build_from_array_mesh_sync", mesh, settings)
		if gp_mesh != null:
			var gp := ClassDB.instantiate(&"GeometryPlusInstance3D") as Node3D
			gp.name = label + "_GeometryPlus"
			gp.position = pos
			gp.set("geometry_mesh", gp_mesh)
			gp.set("settings", settings)
			gp.visible = false
			add_child(gp)
			optimized_nodes.append(gp)


func set_optimized_active(use_optimized: bool) -> void:
	if optimized_nodes.is_empty():
		return
	for n in original_nodes:
		n.visible = not use_optimized
	for g in optimized_nodes:
		g.visible = use_optimized


func _make_terrain_mesh(nx: int, nz: int, size: float) -> ArrayMesh:
	var st := SurfaceTool.new()
	st.begin(Mesh.PRIMITIVE_TRIANGLES)
	var mat := StandardMaterial3D.new()
	mat.albedo_color = Color(0.24, 0.34, 0.28)
	mat.roughness = 0.88
	st.set_material(mat)

	for z in range(nz):
		for x in range(nx):
			var p00 := _terrain_pt(x, z, nx, nz, size)
			var p10 := _terrain_pt(x + 1, z, nx, nz, size)
			var p01 := _terrain_pt(x, z + 1, nx, nz, size)
			var p11 := _terrain_pt(x + 1, z + 1, nx, nz, size)
			_emit_tri(st, p00, p01, p10, Vector2(0, 0), Vector2(0, 1), Vector2(1, 0))
			_emit_tri(st, p10, p01, p11, Vector2(1, 0), Vector2(0, 1), Vector2(1, 1))
	st.generate_normals()
	return st.commit()


func _terrain_pt(ix: int, iz: int, nx: int, nz: int, size: float) -> Vector3:
	var u := float(ix) / float(nx) - 0.5
	var v := float(iz) / float(nz) - 0.5
	var x := u * size
	var z := v * size
	var y := sin(x * 0.12) * cos(z * 0.12) * 1.8 + sin(x * 0.35 + z * 0.25) * 0.35
	return Vector3(x, y, z)


func _make_high_poly_monolith(segs_u: int, segs_v: int) -> ArrayMesh:
	var st := SurfaceTool.new()
	st.begin(Mesh.PRIMITIVE_TRIANGLES)
	var mat := StandardMaterial3D.new()
	mat.albedo_color = Color(0.55, 0.62, 0.72)
	mat.metallic = 0.35
	mat.roughness = 0.38
	st.set_material(mat)

	for iv in range(segs_v):
		var v0 := float(iv) / float(segs_v)
		var v1 := float(iv + 1) / float(segs_v)
		for iu in range(segs_u):
			var u0 := float(iu) / float(segs_u)
			var u1 := float(iu + 1) / float(segs_u)
			var p00 := _monolith_pt(u0, v0)
			var p10 := _monolith_pt(u1, v0)
			var p01 := _monolith_pt(u0, v1)
			var p11 := _monolith_pt(u1, v1)
			_emit_tri(st, p00, p01, p10, Vector2(u0, v0), Vector2(u0, v1), Vector2(u1, v0))
			_emit_tri(st, p10, p01, p11, Vector2(u1, v0), Vector2(u0, v1), Vector2(u1, v1))
	st.generate_normals()
	return st.commit()


func _monolith_pt(u: float, v: float) -> Vector3:
	var ang := u * TAU
	var y := v * 8.0
	var r := (2.2 - v * 0.8) * (1.0 + 0.18 * sin(ang * 5.0 + y * 1.5))
	return Vector3(cos(ang) * r, y, sin(ang) * r)


func _make_multi_material_disconnected_mesh() -> ArrayMesh:
	var mesh := ArrayMesh.new()
	var mats := [Color(0.75, 0.36, 0.24), Color(0.26, 0.64, 0.88)]
	for idx in range(2):
		var st := SurfaceTool.new()
		st.begin(Mesh.PRIMITIVE_TRIANGLES)
		var mat := StandardMaterial3D.new()
		mat.albedo_color = mats[idx]
		st.set_material(mat)
		var offset := Vector3(float(idx) * 3.5, 0.0, 0.0)
		var box := BoxMesh.new()
		box.size = Vector3(1.6, 3.2, 1.6)
		box.subdivide_width = 6
		box.subdivide_height = 8
		box.subdivide_depth = 6
		st.append_from(box, 0, Transform3D(Basis.IDENTITY, offset))
		mesh = st.commit(mesh)
	return mesh


func _make_pine_mesh() -> ArrayMesh:
	var st := SurfaceTool.new()
	st.begin(Mesh.PRIMITIVE_TRIANGLES)
	var mat := StandardMaterial3D.new()
	mat.albedo_color = Color(0.18, 0.45, 0.28)
	mat.roughness = 0.78
	st.set_material(mat)
	var cone := CylinderMesh.new()
	cone.top_radius = 0.05
	cone.bottom_radius = 1.4
	cone.height = 4.2
	cone.radial_segments = 16
	cone.rings = 6
	st.append_from(cone, 0, Transform3D(Basis.IDENTITY, Vector3(0.0, 2.1, 0.0)))
	return st.commit()


func _emit_tri(
	st: SurfaceTool,
	a: Vector3,
	b: Vector3,
	c: Vector3,
	ua: Vector2,
	ub: Vector2,
	uc: Vector2
) -> void:
	st.set_uv(ua)
	st.add_vertex(a)
	st.set_uv(ub)
	st.add_vertex(b)
	st.set_uv(uc)
	st.add_vertex(c)
