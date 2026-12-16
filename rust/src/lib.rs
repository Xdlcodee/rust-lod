pub mod compression;
pub mod culling;
pub mod geometry;
pub mod godot_api;
pub mod hierarchy;
pub mod meshlets;
pub mod performance;
pub mod rendering;
pub mod serialization;
pub mod streaming;

use godot::prelude::*;

struct GeometryPlusExtension;

#[gdextension]
unsafe impl ExtensionLibrary for GeometryPlusExtension {}
