//! Meshes: triangles of your own.

use crate::batch::DrawMode;
use crate::get_context;
use crate::texture::Texture2D;

pub use crate::batch::Vertex;

/// Triangles with one texture. At most 65535 vertices.
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u16>,
    pub texture: Option<Texture2D>,
}

pub fn draw_mesh(mesh: &Mesh) {
    draw_geometry(&mesh.vertices, &mesh.indices, mesh.texture.as_ref());
}

/// [`draw_mesh`] from borrowed triangles (nothing to allocate for a few drawn every frame).
pub fn draw_geometry(vertices: &[Vertex], indices: &[u16], texture: Option<&Texture2D>) {
    let context = get_context();
    context.gl.texture(texture);
    context.gl.draw_mode(DrawMode::Triangles);
    context.gl.geometry(vertices, indices);
}
