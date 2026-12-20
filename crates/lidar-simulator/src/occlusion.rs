//! Двусторонние пересечения луча с геометрией. Пробелы между точками облака
//! не становятся отверстиями для лучей; листья BVH содержат до 8 треугольников.
use bevy::prelude::*;

use generation_core::PointClass;

#[derive(Clone, Copy)]
pub struct Surface {
    pub vertices: [Vec3; 3],
    pub class: PointClass,
    pub foliage: bool,
    pub mirror: bool,
}
impl Surface {
    pub fn new(vertices: [Vec3; 3], class: PointClass) -> Self {
        Self {
            vertices,
            class,
            foliage: false,
            mirror: class == PointClass::Water,
        }
    }
}
#[derive(Clone, Copy)]
pub(crate) struct Hit {
    pub distance: f32,
    pub surface: Surface,
}

// A single backing array avoids retaining spare capacity in every BVH leaf.
pub(crate) struct Occlusion {
    pub(crate) triangles: Vec<Surface>,
    nodes: Vec<Node>,
}
struct Node {
    min: Vec3,
    max: Vec3,
    branch: Option<(usize, usize, usize)>,
}
impl Occlusion {
    pub fn bounds(&self) -> Option<crate::trajectory::SceneBounds> {
        let node = &self.nodes[0];
        node.min
            .is_finite()
            .then_some(crate::trajectory::SceneBounds {
                min: node.min,
                max: node.max,
            })
    }
    pub fn new(mut triangles: Vec<Surface>) -> Self {
        let mut nodes = Vec::with_capacity(triangles.len() / 3 + 1);
        Self::build(&mut triangles, &mut nodes);
        Self { triangles, nodes }
    }
    fn build(triangles: &mut [Surface], nodes: &mut Vec<Node>) -> usize {
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        for triangle in triangles.iter() {
            for &p in &triangle.vertices {
                min = min.min(p);
                max = max.max(p);
            }
        }
        let ix = nodes.len();
        nodes.push(Node {
            min,
            max,
            branch: None,
        });
        if triangles.len() > 8 {
            let extent = max - min;
            let axis = if extent.x >= extent.y && extent.x >= extent.z {
                0
            } else if extent.y >= extent.z {
                1
            } else {
                2
            };
            let mid = triangles.len() / 2;
            triangles.select_nth_unstable_by(mid, |a, b| {
                let (a, b) = (&a.vertices, &b.vertices);
                let ca = a[0][axis] + a[1][axis] + a[2][axis];
                let cb = b[0][axis] + b[1][axis] + b[2][axis];
                ca.total_cmp(&cb)
            });
            let (l, r) = triangles.split_at_mut(mid);
            let left = Self::build(l, nodes);
            let right = Self::build(r, nodes);
            nodes[ix].branch = Some((left, right, axis));
        }
        ix
    }
    pub fn trace(&self, origin: Vec3, direction: Vec3, limit: f32, penetrate: bool) -> Option<Hit> {
        self.visit(0, &self.triangles, origin, direction, limit, penetrate)
    }
    fn visit(
        &self,
        id: usize,
        triangles: &[Surface],
        origin: Vec3,
        direction: Vec3,
        mut limit: f32,
        penetrate: bool,
    ) -> Option<Hit> {
        let node = &self.nodes[id];
        let mut near = 0.0_f32;
        let mut far = limit;
        for axis in 0..3 {
            if direction[axis].abs() < 1e-8 {
                if origin[axis] < node.min[axis] || origin[axis] > node.max[axis] {
                    return None;
                }
            } else {
                let a = (node.min[axis] - origin[axis]) / direction[axis];
                let b = (node.max[axis] - origin[axis]) / direction[axis];
                near = near.max(a.min(b));
                far = far.min(a.max(b));
            }
            if near > far {
                return None;
            }
        }
        if let Some((l, r, axis)) = node.branch {
            let (left, right) = triangles.split_at(triangles.len() / 2);
            let (first, second) = if direction[axis] < 0. {
                ((r, right), (l, left))
            } else {
                ((l, left), (r, right))
            };
            let hit = self.visit(first.0, first.1, origin, direction, limit, penetrate);
            return self
                .visit(
                    second.0,
                    second.1,
                    origin,
                    direction,
                    hit.map_or(limit, |h| h.distance),
                    penetrate,
                )
                .or(hit);
        }
        let mut best = None;
        for &surface in triangles {
            if penetrate && surface.foliage {
                continue;
            }
            let [a, b, c] = surface.vertices;
            let e1 = b - a;
            let e2 = c - a;
            let h = direction.cross(e2);
            let det = e1.dot(h);
            if det.abs() < 1e-8 {
                continue;
            }
            let s = origin - a;
            let u = s.dot(h) / det;
            let q = s.cross(e1);
            let v = direction.dot(q) / det;
            let t = e2.dot(q) / det;
            if u >= -1e-6 && v >= -1e-6 && u + v <= 1.0 + 1e-6 && t > 1e-5 && t < limit {
                limit = t;
                best = Some(Hit {
                    distance: t,
                    surface,
                });
            }
        }
        best
    }
}
