//! Визуализация растений: превращение [`PlantScene`] в дерево сущностей Bevy.
//!
//! Иерархия: корень сцены «растения»
//! → каждое расставленное растение/луг травы (с `Transform` и `Occupancy`) →
//! его части («ветки», «листва», «пучок травы») → меш и дочернее облако точек.
//!
//! Деревья и кусты спавнятся по одному мешу/облаку на часть. Трава — весь луг
//! одним «холстом»: общий визуальный меш на цвет и одно общее облако точек на
//! все пучки (позиции вплавлены в вершины). В режиме экземпляров (`GrassField`)
//! геометрия тоже общая на вариант и цвет, а экземпляры лишь ссылаются на неё.

use bevy::asset::Assets;
use bevy::mesh::Mesh;
use bevy::pbr::{MeshMaterial3d, StandardMaterial};
use bevy::prelude::*;
use bevy_utils::visuals::materials::{material, material_double_sided};
use bevy_utils::visuals::meshes::mesh_from_polygons;
use generation_core::PointCloud;
use generation_core::geometry::Polygon;
use generation_core::occupancy::Occupancy;
use generation_core::point_clouds::visual::spawn_point_cloud;

use crate::generation::{Part, PlacedTuft, PlantScene};

pub mod debug;

/// Shared handles allow Bevy's automatic mesh instancing. One mesh/material per
/// variant and color (including child parts such as corn tassels/cobs and
/// sunflower petals/disk/seeds), one combined cloud, and no per-instance geometry
/// allocations. All instances use exact ground elevations (no height bands).
pub fn spawn_grass_instances(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    field: &crate::generation::instances::GrassField,
) -> SpawnedPlants {
    let root = commands
        .spawn((
            PlantsRoot,
            Transform::from_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
            Visibility::default(),
            Name::new("трава: экземпляры"),
        ))
        .id();
    let mut entities = vec![root];
    if field.is_empty() {
        return SpawnedPlants { root, entities };
    }
    // Each variant may contain several colored parts (corn cobs/tassels, sunflower
    // petals/disk/seeds). Flatten descendant parts, merge faces by color, and build
    // one shared mesh/material per color for the whole variant.
    let variants: Vec<Vec<(Handle<Mesh>, Handle<StandardMaterial>)>> = field
        .variants
        .iter()
        .map(|tuft| {
            let mut parts = Vec::new();
            collect_part_faces(&tuft.part, Mat4::IDENTITY, &mut parts);
            let mut by_color: Vec<(Color, Vec<Polygon>)> = Vec::new();
            for (color, faces) in parts {
                if faces.is_empty() {
                    continue;
                }
                if let Some((_, merged)) =
                    by_color.iter_mut().find(|(existing, _)| *existing == color)
                {
                    merged.extend(faces);
                } else {
                    by_color.push((color, faces));
                }
            }
            by_color
                .into_iter()
                .map(|(color, faces)| {
                    (
                        meshes.add(mesh_from_polygons(&faces)),
                        materials.add(material_double_sided(color)),
                    )
                })
                .collect()
        })
        .collect();
    for instance in &field.instances {
        let parts = &variants[instance.variant];
        let transform = Transform::from_translation(instance.position)
            .with_rotation(Quat::from_rotation_z(instance.rotation))
            .with_scale(Vec3::splat(instance.scale));
        if let [(mesh, material)] = parts.as_slice() {
            let entity = commands
                .spawn((
                    PlacedTuftMarker,
                    VisualMesh,
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material.clone()),
                    transform,
                    Visibility::default(),
                ))
                .id();
            commands.entity(root).add_child(entity);
            entities.push(entity);
            continue;
        }
        let entity = commands
            .spawn((
                PlacedTuftMarker,
                transform,
                Visibility::default(),
                Name::new("пучок травы"),
            ))
            .id();
        commands.entity(root).add_child(entity);
        entities.push(entity);
        for (mesh, material) in parts {
            let mesh_entity = commands
                .spawn((
                    VisualMesh,
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::default(),
                    Visibility::default(),
                ))
                .id();
            commands.entity(entity).add_child(mesh_entity);
            entities.push(mesh_entity);
        }
    }
    let cloud = field.point_cloud();
    if !cloud.is_empty() {
        let entity = spawn_point_cloud(commands, meshes, &cloud);
        commands.entity(entity).insert(PointCloudEntity);
        commands.entity(root).add_child(entity);
        entities.push(entity);
    }
    SpawnedPlants { root, entities }
}

/// Маркер корневой сущности всей сцены растений.
#[derive(Component, Debug, Clone, Copy)]
pub struct PlantsRoot;

/// Маркер расставленного дерева/куста.
#[derive(Component, Debug, Clone, Copy)]
pub struct PlacedPlantMarker;

/// Маркер расставленного пучка травы.
#[derive(Component, Debug, Clone, Copy)]
pub struct PlacedTuftMarker;

/// Маркер сущности визуального меша (режим `ViewMode::Visual`).
#[derive(Component, Debug, Clone, Copy)]
pub struct VisualMesh;

/// Маркер сущности облака точек (режим `ViewMode::PointCloud`).
#[derive(Component, Debug, Clone, Copy)]
pub struct PointCloudEntity;

/// Имя части (для отладки и будущего UI).
#[derive(Component)]
pub struct PartMarker(pub &'static str);

/// Результат спавна сцены.
pub struct SpawnedPlants {
    /// Корневая сущность.
    pub root: Entity,
    /// Все созданные сущности (для очистки при перегенерации).
    pub entities: Vec<Entity>,
}

/// Спавн всей сцены растений в мир.
pub fn spawn_plant_scene(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    scene: &PlantScene,
) -> SpawnedPlants {
    let mut entities = Vec::new();

    // Генерация идёт в локальной системе с осью Z вверх; в мире Bevy
    // вертикаль — ось Y. Поворот переводит локальную вертикаль в мировую.
    let root = commands
        .spawn((
            PlantsRoot,
            Transform::from_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
            Visibility::default(),
            Name::new("растения"),
        ))
        .id();
    entities.push(root);

    for placed in &scene.plants {
        let occupancy = Occupancy::circle(placed.position, placed.plant.extent * 0.9);
        let transform =
            Transform::from_translation(Vec3::new(placed.position.x, placed.position.y, 0.0))
                .with_rotation(Quat::from_rotation_z(placed.rotation));
        let entity = commands
            .spawn((
                PlacedPlantMarker,
                occupancy,
                transform,
                Visibility::default(),
                Name::new("растение"),
            ))
            .id();
        entities.push(entity);
        commands.entity(root).add_child(entity);
        spawn_part(
            commands,
            meshes,
            materials,
            entity,
            &placed.plant.root,
            &mut entities,
        );
    }

    if !scene.tufts.is_empty() {
        spawn_grass_field(
            commands,
            meshes,
            materials,
            root,
            &scene.tufts,
            &mut entities,
        );
    }

    SpawnedPlants { root, entities }
}

/// Весь луг травы одним визуальным мешом и одним облаком точек.
///
/// Вместо сущности на каждый пучок собираем все полигоны и все точки облака
/// в один общий меш (позиция и поворот каждого пучка вплавлены в вершины под
/// локальную ось Z вверх; общий поворот Z→Y даст корень сцены). Материал
/// визуального меша и материал облака — по одному на весь луг.
/// 

fn collect_part_faces(
    part: &Part,
    parent_mat: Mat4,
    faces_by_color: &mut Vec<(Color, Vec<Polygon>)>,
) {
    let mat = parent_mat * part.transform.to_matrix();

    if !part.faces.is_empty() {
        let transformed: Vec<Polygon> = part
            .faces
            .iter()
            .map(|poly| transform_polygon(poly, mat))
            .collect();

        faces_by_color.push((part.color, transformed));
    }

    for child in &part.children {
        collect_part_faces(child, mat, faces_by_color);
    }
}

fn spawn_grass_field(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    root: Entity,
    tufts: &[PlacedTuft],
    entities: &mut Vec<Entity>,
) {
    let mut faces_by_color: Vec<(Color, Vec<Polygon>)> = Vec::new();
    let mut cloud = PointCloud::default();
    if let Some(first) = tufts.first() {
        cloud.default_class = first.tuft.part.cloud.default_class;
    }
    for placed in tufts {
        let mat = Mat4::from_rotation_translation(
            Quat::from_rotation_z(placed.rotation),
            Vec3::new(placed.position.x, placed.position.y, 0.0),
        );
        collect_part_faces(
            &placed.tuft.part,
            mat,
            &mut faces_by_color,
        );
        // Сохраняем классы точек: трансформируем копию и сливаем в общее облако.
        let mut c = placed.tuft.part.cloud.clone();
        c.transform_by(mat);
        cloud.merge(&c);
    }

    let entity = commands
        .spawn((
            PlacedTuftMarker,
            Transform::default(),
            Visibility::default(),
            Name::new("луг травы"),
        ))
        .id();
    entities.push(entity);
    commands.entity(root).add_child(entity);

    for (color, faces) in faces_by_color {
        if faces.is_empty() {
            continue;
        }

        let mesh = meshes.add(mesh_from_polygons(&faces));
        let material = materials.add(material_double_sided(color));

        let mesh_entity = commands
            .spawn((
                Mesh3d(mesh),
                MeshMaterial3d(material),
                VisualMesh,
                Visibility::default(),
            ))
            .id();

        entities.push(mesh_entity);
        commands.entity(entity).add_child(mesh_entity);
    }

    if !cloud.is_empty() {
        let cloud_entity = spawn_point_cloud(commands, meshes, &cloud);
        commands.entity(cloud_entity).insert(PointCloudEntity);
        entities.push(cloud_entity);
        commands.entity(entity).add_child(cloud_entity);
    }
}

/// Повернуть и сместить полигон матрицей (жёсткое преобразование сохраняет
/// ориентацию, поэтому нормали пересчитывать не нужно).
fn transform_polygon(poly: &Polygon, mat: Mat4) -> Polygon {
    let points: Vec<Vec3> = poly
        .points()
        .iter()
        .map(|p| mat.transform_point3(*p))
        .collect();
    Polygon::from_points(points)
}

/// Рекурсивный спавн части.
fn spawn_part(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    parent: Entity,
    part: &Part,
    entities: &mut Vec<Entity>,
) {
    let entity = commands
        .spawn((part.transform, PartMarker(part.name), Visibility::default()))
        .id();
    entities.push(entity);
    commands.entity(parent).add_child(entity);

    // Визуальный меш.
    if !part.faces.is_empty() {
        let mesh = meshes.add(mesh_from_polygons(&part.faces));
        let material = if part.double_sided {
            material_double_sided(part.color)
        } else {
            material(part.color)
        };
        let material = materials.add(material);

        let mesh_entity = commands
            .spawn((
                Mesh3d(mesh),
                MeshMaterial3d(material),
                VisualMesh,
                Visibility::default(),
            ))
            .id();
        entities.push(mesh_entity);
        commands.entity(entity).add_child(mesh_entity);
    }

    // Облако точек.
    if !part.cloud.is_empty() {
        let cloud_entity = spawn_point_cloud(commands, meshes, &part.cloud);
        commands.entity(cloud_entity).insert(PointCloudEntity);
        entities.push(cloud_entity);
        commands.entity(entity).add_child(cloud_entity);
    }

    for child in &part.children {
        spawn_part(commands, meshes, materials, entity, child, entities);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generation::instances::{GrassField, GrassInstance};
    use bevy::ecs::world::CommandQueue;
    use generation_core::Seed;

    #[test]
    fn grass_instances_render_all_colored_child_parts() {
        for (preset, colors) in [(crate::PlantPreset::Corn, 5), (crate::PlantPreset::Sunflower, 6)]
        {
            let config = crate::resolve(preset, Seed::new(0));
            let mut field = GrassField::variants(&[config], 1, Seed::new(0));
            field.instances.push(GrassInstance {
                variant: 0,
                position: Vec3::ZERO,
                rotation: 0.0,
                scale: 1.0,
            });
            let mut world = World::new();
            let mut queue = CommandQueue::default();
            let mut meshes = Assets::<Mesh>::default();
            let mut materials = Assets::<StandardMaterial>::default();
            spawn_grass_instances(
                &mut Commands::new(&mut queue, &world),
                &mut meshes,
                &mut materials,
                &field,
            );
            queue.apply(&mut world);
            assert_eq!(materials.len(), colors, "{preset:?}");
            assert_eq!(meshes.len(), colors + 1, "{preset:?}: meshes + point cloud");
            assert_eq!(
                world
                    .query::<&MeshMaterial3d<StandardMaterial>>()
                    .iter(&world)
                    .count(),
                colors,
                "{preset:?}"
            );
        }
    }
}
