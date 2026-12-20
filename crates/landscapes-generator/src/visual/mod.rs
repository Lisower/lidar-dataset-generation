//! Визуализация ландшафта: меши рельефа и воды, облака точек.
//!
//! Иерархия сущностей: корень с маркером → сущности мешей (рельеф, вода) и
//! облаков точек (грунт, вода).
//! Вся геометрия строится в локальной системе с осью Z вверх; корень
//! поворачивается так, чтобы локальная вертикаль совпала с мировой (Y).

use bevy::asset::{Assets, RenderAssetUsages};
use bevy::color::Color;
use bevy::math::Vec3;
use bevy::mesh::{Indices, Mesh, PrimitiveTopology};
use bevy::pbr::{MeshMaterial3d, StandardMaterial};
use bevy::prelude::*;
use bevy_utils::visuals::materials::material;
use generation_core::point_clouds::visual::spawn_point_cloud;

use crate::generation::{FallsCurtain, Heightfield, Landscape, WaterField};

pub mod debug;

/// Маркер корневой сущности ландшафта (для перегенерации).
#[derive(Component, Debug, Clone, Copy)]
pub struct LandscapeRoot;

/// Маркер визуального меша (показывается в режиме
/// [`ViewMode::Visual`](generation_core::ViewMode)).
#[derive(Component, Debug, Clone, Copy)]
pub struct VisualMesh;

/// Маркер меша/сущности воды.
#[derive(Component, Debug, Clone, Copy)]
pub struct WaterMesh;

/// Маркер сущности облака точек (режим
/// [`ViewMode::PointCloud`](generation_core::ViewMode)).
#[derive(Component, Debug, Clone, Copy)]
pub struct PointCloudEntity;

/// Результат спавна ландшафта.
pub struct SpawnedLandscape {
    /// Корневая сущность.
    pub root: Entity,
    /// Все созданные сущности.
    pub entities: Vec<Entity>,
}

impl crate::GroundMaterial {
    pub fn color(self) -> Color {
        match self {
            Self::Earth => Color::srgb(0.42, 0.34, 0.25),
            Self::Sand => Color::srgb(0.80, 0.69, 0.45),
            Self::Rock => Color::srgb(0.42, 0.43, 0.46),
            Self::Sandstone => Color::srgb(0.71, 0.42, 0.27),
            Self::Snow => Color::srgb(0.92, 0.95, 0.99),
            Self::Ice => Color::srgb(0.57, 0.81, 0.91),
        }
    }
}

/// Спавн ландшафта в мир.
pub fn spawn_landscape(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    landscape: &Landscape,
) -> SpawnedLandscape {
    spawn_landscape_with_ground_color(
        commands,
        meshes,
        materials,
        landscape,
        landscape.config.material.color(),
    )
}

/// Reuse the existing terrain mesh with a scene-selected soil material.
pub fn spawn_landscape_with_ground_color(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    landscape: &Landscape,
    ground_color: Color,
) -> SpawnedLandscape {
    spawn_landscape_with_surface(commands, meshes, materials, landscape, ground_color, |_| {
        None
    })
}

/// Окрашивание участков существующего рельефа без накладных плоскостей.
/// Координаты передаются в метрах, цвет None сохраняет базовый материал.
pub fn spawn_landscape_with_surface(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    landscape: &Landscape,
    ground_color: Color,
    paint: impl Fn(Vec2) -> Option<Color>,
) -> SpawnedLandscape {
    let mut entities = Vec::new();

    let root = commands
        .spawn((
            LandscapeRoot,
            // Локальная вертикаль Z → мировая Y (как у зданий и растений).
            Transform::from_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
            Visibility::default(),
            Name::new("ландшафт"),
        ))
        .id();
    entities.push(root);

    // --- меш рельефа (визуальный режим) ---
    let mut ground_mesh = terrain_mesh(&landscape.heightfield);
    let colors: Vec<[f32; 4]> = landscape
        .heightfield
        .nodes()
        .map(|(_, _, p)| {
            let c = paint(p).unwrap_or(ground_color).to_linear();
            [c.red, c.green, c.blue, 1.0]
        })
        .collect();
    ground_mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    let ground_mesh = meshes.add(ground_mesh);
    let mut surface = material(Color::WHITE);
    surface.perceptual_roughness = match landscape.config.material {
        crate::GroundMaterial::Ice => 0.22,
        crate::GroundMaterial::Snow => 0.76,
        _ => 0.93,
    };
    let ground_material = materials.add(surface);
    let ground = commands
        .spawn((
            Mesh3d(ground_mesh),
            MeshMaterial3d(ground_material),
            VisualMesh,
            Visibility::default(),
        ))
        .id();
    entities.push(ground);
    commands.entity(root).add_child(ground);

    // --- меш воды ---
    if let Some(water_mesh) = water_mesh(
        &landscape.heightfield,
        &landscape.water,
        &landscape.water_walls,
    ) {
        let mesh = meshes.add(water_mesh);
        let material = materials.add(water_material());
        let water = commands
            .spawn((
                Mesh3d(mesh),
                MeshMaterial3d(material),
                VisualMesh,
                WaterMesh,
                Visibility::default(),
            ))
            .id();
        entities.push(water);
        commands.entity(root).add_child(water);
    }

    // --- облака точек (режим облака точек) ---
    if !landscape.ground_cloud.is_empty() {
        let cloud = spawn_point_cloud(commands, meshes, &landscape.ground_cloud);
        commands.entity(cloud).insert(PointCloudEntity);
        entities.push(cloud);
        commands.entity(root).add_child(cloud);
    }
    if !landscape.water_cloud.is_empty() {
        let cloud = spawn_point_cloud(commands, meshes, &landscape.water_cloud);
        commands.entity(cloud).insert(PointCloudEntity);
        entities.push(cloud);
        commands.entity(root).add_child(cloud);
    }

    SpawnedLandscape { root, entities }
}

/// Меш рельефа из поля высот (общие вершины, сглаженные нормали).
pub fn terrain_mesh(hf: &Heightfield) -> Mesh {
    let n = hf.n;
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(hf.values.len());
    let mut normals = vec![Vec3::ZERO; hf.values.len()];
    let mut indices: Vec<u32> = Vec::with_capacity((n - 1).saturating_mul(n - 1) * 6);

    for (i, j, p) in hf.nodes() {
        positions.push([p.x, p.y, hf.values[hf.index(i, j)]]);
    }

    for j in 0..n - 1 {
        for i in 0..n - 1 {
            let a = hf.index(i, j) as u32;
            let b = hf.index(i + 1, j) as u32;
            let c = hf.index(i + 1, j + 1) as u32;
            let d = hf.index(i, j + 1) as u32;
            indices.extend([a, b, c, a, c, d]);

            let pa = Vec3::new(
                positions[a as usize][0],
                positions[a as usize][1],
                positions[a as usize][2],
            );
            let pb = Vec3::new(
                positions[b as usize][0],
                positions[b as usize][1],
                positions[b as usize][2],
            );
            let pc = Vec3::new(
                positions[c as usize][0],
                positions[c as usize][1],
                positions[c as usize][2],
            );
            let pd = Vec3::new(
                positions[d as usize][0],
                positions[d as usize][1],
                positions[d as usize][2],
            );

            let n1 = (pb - pa).cross(pc - pa);
            let n2 = (pc - pa).cross(pd - pa);
            for corner in [a, b, c] {
                normals[corner as usize] += n1;
            }
            for corner in [a, c, d] {
                normals[corner as usize] += n2;
            }
        }
    }

    let normals: Vec<[f32; 3]> = normals
        .into_iter()
        .map(|v| {
            if v.length_squared() > 1e-12 {
                v.normalize().to_array()
            } else {
                Vec3::Z.to_array()
            }
        })
        .collect();

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// Меш воды: ячейки сетки, в которых вся вода присутствует; высота углов —
/// своя у каждого (ровная вода, ленты наклонных рек и стенки водопадов
/// получаются естественно). Ячейки с частичной водой отбрасываются (край
/// уреза слегка «пикселизируется»). Каскады соединяются теми же ячейками:
/// отдельная смещённая стенка давала разрывы у верхнего края водопада.
/// shortcut: падение занимает одну ячейку сетки; для нависающих скал нужен объёмный рельеф.
pub fn water_mesh(
    hf: &Heightfield,
    water: &WaterField,
    _curtains: &[FallsCurtain],
) -> Option<Mesh> {
    let n = hf.n;
    let wet = |i: usize, j: usize| water.levels.get(hf.index(i, j)).copied().flatten();

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    for j in 0..n - 1 {
        for i in 0..n - 1 {
            let ws = [wet(i, j), wet(i + 1, j), wet(i + 1, j + 1), wet(i, j + 1)];
            let [Some(w00), Some(w10), Some(w11), Some(w01)] = ws else {
                continue;
            };
            let p00 = hf.node_xy(i, j);
            let p10 = hf.node_xy(i + 1, j);
            let p11 = hf.node_xy(i + 1, j + 1);
            let p01 = hf.node_xy(i, j + 1);

            // Два треугольника: (00,10,11) и (00,11,01).
            let v00 = Vec3::new(p00.x, p00.y, w00);
            let v10 = Vec3::new(p10.x, p10.y, w10);
            let v11 = Vec3::new(p11.x, p11.y, w11);
            let v01 = Vec3::new(p01.x, p01.y, w01);

            let base = positions.len() as u32;
            let n1 = (v10 - v00).cross(v11 - v00);
            let n2 = (v11 - v00).cross(v01 - v00);
            let n1 = if n1.length_squared() < 1e-12 {
                Vec3::Z
            } else {
                n1.normalize()
            };
            let n2 = if n2.length_squared() < 1e-12 {
                Vec3::Z
            } else {
                n2.normalize()
            };

            for v in [v00, v10, v11, v00, v11, v01] {
                positions.push(v.to_array());
            }
            normals.push(n1.to_array());
            normals.push(n1.to_array());
            normals.push(n1.to_array());
            normals.push(n2.to_array());
            normals.push(n2.to_array());
            normals.push(n2.to_array());
            indices.extend([base, base + 1, base + 2, base + 3, base + 4, base + 5]);
        }
    }

    if positions.is_empty() {
        return None;
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_indices(Indices::U32(indices));
    Some(mesh)
}

/// Материал воды: полупрозрачный, слегка блестящий, видимый с обеих сторон.
pub fn water_material() -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgba(0.16, 0.35, 0.72, 0.55),
        perceptual_roughness: 0.1,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    }
}

/// Полуразмер карты для грубой настройки камеры.
pub fn map_half_size(landscape: &Landscape) -> f32 {
    landscape.heightfield.size_m * 0.5
}
