@tool
extends EditorPlugin

const DOCK_SCENE_PATH := "res://addons/geometry_plus/editor/geometry_plus_dock.tscn"
const ImportPluginScript := preload("res://addons/geometry_plus/editor/import_plugin.gd")
const SceneOptimizerScript := preload("res://addons/geometry_plus/editor/scene_optimizer.gd")

var _dock: Control = null
var _import_plugin: EditorScenePostImportPlugin = null
var _scene_optimizer: RefCounted = null
var _settings: Resource = null


func _enter_tree() -> void:
	if ClassDB.class_exists(&"GeometryPlusSettings"):
		_settings = ClassDB.instantiate(&"GeometryPlusSettings")

	_scene_optimizer = SceneOptimizerScript.new()
	_scene_optimizer.undo_redo = get_undo_redo()
	_scene_optimizer.settings = _settings

	_import_plugin = ImportPluginScript.new()
	add_scene_post_import_plugin(_import_plugin)

	var packed := load(DOCK_SCENE_PATH) as PackedScene
	if packed != null:
		_dock = packed.instantiate()
		_dock.setup(self, _scene_optimizer, _settings)
		add_control_to_dock(DOCK_SLOT_RIGHT_UL, _dock)


func _exit_tree() -> void:
	if _dock != null:
		remove_control_from_docks(_dock)
		_dock.queue_free()
		_dock = null

	if _import_plugin != null:
		remove_scene_post_import_plugin(_import_plugin)
		_import_plugin = null

	_scene_optimizer = null
	_settings = null


func _get_plugin_name() -> String:
	return "Geometry+"


func _get_plugin_icon() -> Texture2D:
	return load("res://addons/geometry_plus/icons/geometry_plus.svg") as Texture2D
