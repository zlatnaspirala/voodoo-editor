//! Backend-neutral triangle-mesh slicing.
//!
//! The first implementation deliberately targets closed convex meshes (the cube
//! vertical slice). It has no editor, renderer, or physics dependency; fragment
//! buffers can therefore be reused by both KinematicCustom and Jolt runtimes.

use glam::Vec3;

use crate::geometry::{compute_bounds, GeometryBucket, PackedVertex};
use crate::lod_builder::{build_lod_chain, build_meshlets};

const DEFAULT_EPSILON: f32 = 1.0e-5;

#[derive(Debug, Clone)]
pub struct MeshFragment {
    pub geometry: GeometryBucket,
    /// Local-space center of mass estimate used when assigning a fragment pivot.
    pub centroid: Vec3,
    pub bounds_min: Vec3,
    pub bounds_max: Vec3,
    pub volume_estimate: f32,
}

#[derive(Debug, Clone)]
pub struct PlaneSliceResult {
    /// Vertices on the non-negative side of the slicing plane.
    pub positive: MeshFragment,
    /// Vertices on the negative side of the slicing plane.
    pub negative: MeshFragment,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SliceError {
    InvalidPlane,
    InvalidGeometry(&'static str),
    PlaneDoesNotSplitMesh,
    OpenOrDegenerateCut,
}

impl std::fmt::Display for SliceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidPlane => write!(f, "slice plane normal must be finite and non-zero"),
            Self::InvalidGeometry(reason) => write!(f, "cannot slice mesh: {reason}"),
            Self::PlaneDoesNotSplitMesh => write!(f, "slice plane does not split the mesh into two pieces"),
            Self::OpenOrDegenerateCut => write!(f, "slice did not produce a closed, non-degenerate cut boundary"),
        }
    }
}

impl std::error::Error for SliceError {}

/// Splits a closed convex triangle mesh into two closed fragments using a local-space plane.
///
/// The signed side is normal.dot(position) - plane_distance. Intersections interpolate
/// every currently supported vertex stream (normal, tangent, and UV). The cap is built
/// from the sorted unique cut boundary and receives opposing normals on each fragment.
/// Multiple disconnected cut loops are intentionally unsupported in this cube-focused stage.
pub fn slice_mesh_by_plane(
    source: &GeometryBucket,
    plane_normal: Vec3,
    plane_distance: f32,
) -> Result<PlaneSliceResult, SliceError> {
    slice_mesh_by_plane_with_epsilon(source, plane_normal, plane_distance, DEFAULT_EPSILON)
}

pub fn slice_mesh_by_plane_with_epsilon(
    source: &GeometryBucket,
    plane_normal: Vec3,
    plane_distance: f32,
    epsilon: f32,
) -> Result<PlaneSliceResult, SliceError> {
    if !plane_normal.is_finite() || plane_normal.length_squared() <= 1.0e-12 || !plane_distance.is_finite() {
        return Err(SliceError::InvalidPlane);
    }
    let normal = plane_normal.normalize();
    let distance = plane_distance / plane_normal.length();
    let epsilon = epsilon.abs().max(1.0e-7);
    let indices = &source.lod_indices[0];
    if source.vertices.len() < 4 || indices.len() < 12 || indices.len() % 3 != 0 {
        return Err(SliceError::InvalidGeometry("expected a closed triangle mesh"));
    }
    if indices.iter().any(|&index| index as usize >= source.vertices.len()) {
        return Err(SliceError::InvalidGeometry("triangle index is out of range"));
    }

    let mut positive_vertices = Vec::new();
    let mut positive_indices = Vec::new();
    let mut negative_vertices = Vec::new();
    let mut negative_indices = Vec::new();
    let mut cut_points = Vec::new();
    let mut saw_positive = false;
    let mut saw_negative = false;

    for triangle in indices.chunks_exact(3) {
        let tri = [
            source.vertices[triangle[0] as usize],
            source.vertices[triangle[1] as usize],
            source.vertices[triangle[2] as usize],
        ];
        for vertex in tri {
            let d = normal.dot(Vec3::from_array(vertex.position)) - distance;
            saw_positive |= d > epsilon;
            saw_negative |= d < -epsilon;
        }

        for point in triangle_plane_intersections(tri, normal, distance, epsilon) {
            push_unique_position(&mut cut_points, point, epsilon * 4.0);
        }

        let positive_poly = clip_triangle(&tri, normal, distance, epsilon, true);
        append_polygon(&positive_poly, &mut positive_vertices, &mut positive_indices);
        let negative_poly = clip_triangle(&tri, normal, distance, epsilon, false);
        append_polygon(&negative_poly, &mut negative_vertices, &mut negative_indices);
    }

    if !saw_positive || !saw_negative {
        return Err(SliceError::PlaneDoesNotSplitMesh);
    }
    if cut_points.len() < 3 {
        return Err(SliceError::OpenOrDegenerateCut);
    }

    let cap_loop = sort_cut_loop(&cut_points, normal);
    if cap_loop.len() < 3 {
        return Err(SliceError::OpenOrDegenerateCut);
    }
    append_cap(&cap_loop, -normal, &mut positive_vertices, &mut positive_indices);
    append_cap(&cap_loop, normal, &mut negative_vertices, &mut negative_indices);

    let positive = build_fragment(positive_vertices, positive_indices)?;
    let negative = build_fragment(negative_vertices, negative_indices)?;
    Ok(PlaneSliceResult { positive, negative })
}

fn interpolate_vertex(a: PackedVertex, b: PackedVertex, t: f32) -> PackedVertex {
    let lerp3 = |x: [f32; 3], y: [f32; 3]| {
        Vec3::from_array(x).lerp(Vec3::from_array(y), t).to_array()
    };
    let tangent_xyz = Vec3::from_slice(&a.tangent[..3])
        .lerp(Vec3::from_slice(&b.tangent[..3]), t)
        .normalize_or_zero();
    let normal = Vec3::from_array(lerp3(a.normal, b.normal)).normalize_or_zero();
    PackedVertex {
        position: lerp3(a.position, b.position),
        normal: normal.to_array(),
        tangent: [tangent_xyz.x, tangent_xyz.y, tangent_xyz.z, a.tangent[3] + (b.tangent[3] - a.tangent[3]) * t],
        uv: [a.uv[0] + (b.uv[0] - a.uv[0]) * t, a.uv[1] + (b.uv[1] - a.uv[1]) * t],
    }
}

fn clip_triangle(
    triangle: &[PackedVertex; 3],
    normal: Vec3,
    distance: f32,
    epsilon: f32,
    keep_positive: bool,
) -> Vec<PackedVertex> {
    let mut output = Vec::with_capacity(4);
    let mut previous = triangle[2];
    let mut previous_d = normal.dot(Vec3::from_array(previous.position)) - distance;
    let mut previous_inside = if keep_positive { previous_d >= -epsilon } else { previous_d <= epsilon };

    for &current in triangle {
        let current_d = normal.dot(Vec3::from_array(current.position)) - distance;
        let current_inside = if keep_positive { current_d >= -epsilon } else { current_d <= epsilon };
        if current_inside != previous_inside {
            let denominator = previous_d - current_d;
            if denominator.abs() > 1.0e-12 {
                output.push(interpolate_vertex(previous, current, (previous_d / denominator).clamp(0.0, 1.0)));
            }
        }
        if current_inside {
            output.push(current);
        }
        previous = current;
        previous_d = current_d;
        previous_inside = current_inside;
    }
    output
}

fn triangle_plane_intersections(
    triangle: [PackedVertex; 3],
    normal: Vec3,
    distance: f32,
    epsilon: f32,
) -> Vec<Vec3> {
    let mut points = Vec::with_capacity(2);
    for edge in 0..3 {
        let a = Vec3::from_array(triangle[edge].position);
        let b = Vec3::from_array(triangle[(edge + 1) % 3].position);
        let da = normal.dot(a) - distance;
        let db = normal.dot(b) - distance;
        if da.abs() <= epsilon {
            push_unique_position(&mut points, a, epsilon * 4.0);
        }
        if (da > epsilon && db < -epsilon) || (da < -epsilon && db > epsilon) {
            push_unique_position(&mut points, a.lerp(b, (da / (da - db)).clamp(0.0, 1.0)), epsilon * 4.0);
        }
    }
    points
}

fn push_unique_position(points: &mut Vec<Vec3>, point: Vec3, epsilon: f32) {
    if points.iter().all(|existing| existing.distance_squared(point) > epsilon * epsilon) {
        points.push(point);
    }
}

fn append_polygon(polygon: &[PackedVertex], vertices: &mut Vec<PackedVertex>, indices: &mut Vec<u32>) {
    if polygon.len() < 3 {
        return;
    }
    let base = vertices.len() as u32;
    vertices.extend_from_slice(polygon);
    for i in 1..polygon.len() - 1 {
        indices.extend_from_slice(&[base, base + i as u32, base + i as u32 + 1]);
    }
}

fn sort_cut_loop(points: &[Vec3], normal: Vec3) -> Vec<Vec3> {
    let center = points.iter().copied().fold(Vec3::ZERO, |sum, p| sum + p) / points.len() as f32;
    let helper = if normal.x.abs() < 0.8 { Vec3::X } else { Vec3::Y };
    let axis_u = normal.cross(helper).normalize_or_zero();
    let axis_v = normal.cross(axis_u).normalize_or_zero();
    let mut ordered = points.to_vec();
    ordered.sort_by(|a, b| {
        let da = *a - center;
        let db = *b - center;
        da.dot(axis_v).atan2(da.dot(axis_u)).total_cmp(&db.dot(axis_v).atan2(db.dot(axis_u)))
    });
    ordered
}

fn append_cap(loop_points: &[Vec3], outward_normal: Vec3, vertices: &mut Vec<PackedVertex>, indices: &mut Vec<u32>) {
    let center = loop_points.iter().copied().fold(Vec3::ZERO, |sum, p| sum + p) / loop_points.len() as f32;
    let helper = if outward_normal.x.abs() < 0.8 { Vec3::X } else { Vec3::Y };
    let tangent = outward_normal.cross(helper).normalize_or_zero();
    let bitangent = outward_normal.cross(tangent).normalize_or_zero();
    let base = vertices.len() as u32;
    vertices.push(PackedVertex {
        position: center.to_array(),
        normal: outward_normal.to_array(),
        tangent: [tangent.x, tangent.y, tangent.z, 1.0],
        uv: [0.5, 0.5],
    });
    for &point in loop_points {
        let relative = point - center;
        vertices.push(PackedVertex {
            position: point.to_array(),
            normal: outward_normal.to_array(),
            tangent: [tangent.x, tangent.y, tangent.z, 1.0],
            uv: [0.5 + relative.dot(tangent), 0.5 + relative.dot(bitangent)],
        });
    }

    // Sum the polygon area vectors instead of inspecting the first three points:
    // a valid cut loop can contain collinear points where it crosses source triangulation edges.
    let mut loop_normal = Vec3::ZERO;
    for i in 0..loop_points.len() {
        let current = loop_points[i] - center;
        let next = loop_points[(i + 1) % loop_points.len()] - center;
        loop_normal += current.cross(next);
    }
    let forward = loop_normal.dot(outward_normal) >= 0.0;
    for i in 0..loop_points.len() {
        let current = base + 1 + i as u32;
        let next = base + 1 + ((i + 1) % loop_points.len()) as u32;
        if forward {
            indices.extend_from_slice(&[base, current, next]);
        } else {
            indices.extend_from_slice(&[base, next, current]);
        }
    }
}

fn build_fragment(vertices: Vec<PackedVertex>, indices: Vec<u32>) -> Result<MeshFragment, SliceError> {
    if vertices.len() < 4 || indices.len() < 12 || indices.len() % 3 != 0 {
        return Err(SliceError::OpenOrDegenerateCut);
    }
    let mut min = Vec3::splat(f32::MAX);
    let mut max = Vec3::splat(f32::MIN);
    for vertex in &vertices {
        let p = Vec3::from_array(vertex.position);
        min = min.min(p);
        max = max.max(p);
    }
    let (mut lod_indices, lod_thresholds) = build_lod_chain(&vertices, &indices);
    let (meshlets, meshlet_indices) = build_meshlets(&vertices, &lod_indices[0]);
    lod_indices[0] = meshlet_indices;
    let geometry = GeometryBucket {
        bounds: compute_bounds(&vertices),
        vertices,
        lod_indices,
        lod_thresholds,
        meshlets,
    };
    let (centroid, volume) = volume_centroid(&geometry.vertices, &geometry.lod_indices[0]);
    Ok(MeshFragment {
        geometry,
        centroid,
        bounds_min: min,
        bounds_max: max,
        volume_estimate: volume,
    })
}

fn volume_centroid(vertices: &[PackedVertex], indices: &[u32]) -> (Vec3, f32) {
    let mut signed_volume = 0.0_f32;
    let mut weighted_center = Vec3::ZERO;
    for tri in indices.chunks_exact(3) {
        let a = Vec3::from_array(vertices[tri[0] as usize].position);
        let b = Vec3::from_array(vertices[tri[1] as usize].position);
        let c = Vec3::from_array(vertices[tri[2] as usize].position);
        let tetra_volume = a.dot(b.cross(c)) / 6.0;
        signed_volume += tetra_volume;
        weighted_center += (a + b + c) * (tetra_volume * 0.25);
    }
    if signed_volume.abs() <= 1.0e-8 {
        return (compute_bounds(vertices).center, 0.0);
    }
    (weighted_center / signed_volume, signed_volume.abs())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::procedural::create_box;

    fn assert_closed_mesh(fragment: &MeshFragment) {
        use std::collections::HashMap;

        let indices = &fragment.geometry.lod_indices[0];
        assert_eq!(indices.len() % 3, 0);
        assert!(indices.iter().all(|&index| (index as usize) < fragment.geometry.vertices.len()));
        assert!(fragment.volume_estimate > 0.0);

        // Surface vertices are intentionally duplicated at material/normal seams.
        // Compare quantized positions so this checks geometric watertightness, not index reuse.
        let quantize = |position: [f32; 3]| -> (i64, i64, i64) {
            (
                (position[0] * 100_000.0).round() as i64,
                (position[1] * 100_000.0).round() as i64,
                (position[2] * 100_000.0).round() as i64,
            )
        };
        let mut edge_counts: HashMap<((i64, i64, i64), (i64, i64, i64)), usize> = HashMap::new();
        for triangle in indices.chunks_exact(3) {
            for edge in 0..3 {
                let a = quantize(fragment.geometry.vertices[triangle[edge] as usize].position);
                let b = quantize(fragment.geometry.vertices[triangle[(edge + 1) % 3] as usize].position);
                let key = if a <= b { (a, b) } else { (b, a) };
                *edge_counts.entry(key).or_default() += 1;
            }
        }
        assert!(
            edge_counts.values().all(|&count| count == 2),
            "fragment contains open or non-manifold geometric edges: {:?}",
            edge_counts.iter().filter(|(_, count)| **count != 2).collect::<Vec<_>>()
        );
    }

    #[test]
    fn center_axis_slice_produces_two_closed_cube_halves() {
        let cube = create_box(Vec3::splat(1.0));
        let result = slice_mesh_by_plane(&cube, Vec3::X, 0.0).expect("cube should split");
        assert_closed_mesh(&result.positive);
        assert_closed_mesh(&result.negative);
        assert!((result.positive.volume_estimate - 4.0).abs() < 0.05);
        assert!((result.negative.volume_estimate - 4.0).abs() < 0.05);
        assert!((result.positive.centroid.x - 0.5).abs() < 0.05);
        assert!((result.negative.centroid.x + 0.5).abs() < 0.05);
    }

    #[test]
    fn oblique_plane_produces_two_non_empty_fragments() {
        let cube = create_box(Vec3::splat(1.0));
        let result = slice_mesh_by_plane(&cube, Vec3::new(1.0, 1.0, 0.35), 0.0)
            .expect("oblique plane should split cube");
        assert_closed_mesh(&result.positive);
        assert_closed_mesh(&result.negative);
    }

    #[test]
    fn plane_outside_cube_is_reported_without_corrupt_geometry() {
        let cube = create_box(Vec3::splat(1.0));
        assert_eq!(
            slice_mesh_by_plane(&cube, Vec3::X, 3.0).unwrap_err(),
            SliceError::PlaneDoesNotSplitMesh
        );
    }
}
