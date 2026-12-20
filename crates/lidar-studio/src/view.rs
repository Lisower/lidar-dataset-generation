use super::*;
use bevy::{asset::RenderAssetUsages, mesh::PrimitiveTopology};
use generation_core::{PointCloudTag, point_clouds::visual::point_cloud_mesh};

#[derive(Component)]
pub struct Layer(usize, bool);
#[derive(Component)]
pub struct ResultLayer;
#[derive(Resource)]
pub struct Counts(pub usize, pub usize);

pub fn geometry(scene: &ScanScene) -> Vec<(usize, Mesh)> {
    let mut counts = [0usize; 4];
    for t in scene.surfaces() {
        counts[class_id(t.class).min(3)] += 1
    }
    let mut out = vec![];
    for (k, n) in counts.into_iter().enumerate() {
        if n == 0 {
            continue;
        }
        let mut pos = Vec::new();
        let mut colors = Vec::new();
        let sun = Vec3::new(-0.55, 0.86, 0.25).normalize();
        for t in scene
            .surfaces()
            .iter()
            .filter(|t| class_id(t.class) == k)
            .step_by(n.div_ceil(480000))
        {
            let [a, b, c] = t.vertices;
            let normal = (b - a).cross(c - a).normalize_or_zero();
            let mut shade = 0.46 + 0.54 * sun.dot(normal).abs();
            if k == 0 {
                shade *= 0.74 + 0.05 * (a.x * 0.22 + a.z * 0.08).sin()
            }
            let color = match k {
                1 if t.mirror => 0x38789b,
                1 if normal.y.abs() > 0.4 => 0x8bacc7,
                2 if !t.foliage => 0x65a076,
                _ => COLORS[k],
            };
            let col = rgb(color).to_linear();
            pos.extend([a.to_array(), b.to_array(), c.to_array()]);
            colors.extend([[col.red * shade, col.green * shade, col.blue * shade, 1.]; 3]);
        }
        let mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        out.push((k, mesh));
    }
    out
}
pub fn refresh(
    mut s: ResMut<Studio>,
    mut cmd: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut layers: Query<(Entity, &Layer, &mut Visibility)>,
    result: Query<Entity, With<ResultLayer>>,
    mut counts: ResMut<Counts>,
) {
    let dirty = s.scene_dirty;
    let show = |layer: usize, points: bool, s: &Studio| {
        if s.layers[layer] && s.render == usize::from(points) {
            Visibility::Visible
        } else {
            Visibility::Hidden
        }
    };
    for (e, l, mut vis) in &mut layers {
        if dirty {
            cmd.entity(e).despawn()
        } else {
            let next = show(l.0, l.1, &s);
            if *vis != next {
                *vis = next
            }
        }
    }
    if dirty {
        s.scene_dirty = false;
        let data = s
            .world
            .as_mut()
            .map(|w| (std::mem::take(&mut w.meshes), w.scene.clone()));
        if let Some((geometry, scene)) = data {
            let mat = mats.add(StandardMaterial {
                unlit: true,
                cull_mode: None,
                ..default()
            });
            for (k, mesh) in geometry {
                cmd.spawn((
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(mat.clone()),
                    Layer(k, false),
                    show(k, false, &s),
                ));
            }
            let mut clouds: [PointCloud; 5] = default();
            for &p in scene
                .cloud
                .points
                .iter()
                .step_by(scene.cloud.len().div_ceil(350000).max(1))
            {
                clouds[class_id(p.class)].points.push(p)
            }
            for (k, cloud) in clouds.iter().enumerate() {
                if !cloud.is_empty() {
                    cmd.spawn((
                        Mesh3d(meshes.add(point_cloud_mesh(cloud))),
                        PointCloudTag,
                        Layer(k, true),
                        show(k, true, &s),
                    ));
                }
            }
        }
    }
    if s.result_dirty {
        s.result_dirty = false;
        for e in &result {
            cmd.entity(e).despawn();
        }
        let mut cloud = s.result();
        counts.0 = cloud.len();
        counts.1 = cloud
            .points
            .iter()
            .filter(|p| p.class == PointClass::LowNoise)
            .count();
        if s.render == 2 {
            cloud.points.retain(|p| s.layers[class_id(p.class)]);
            if !cloud.is_empty() {
                cmd.spawn((
                    Mesh3d(meshes.add(point_cloud_mesh(&cloud))),
                    PointCloudTag,
                    ResultLayer,
                    Visibility::Visible,
                ));
            }
        }
    }
}
pub fn camera(s: Res<Studio>, mut query: Query<(&mut Transform, &mut Projection), With<Camera3d>>) {
    let Ok((mut cam, mut projection)) = query.single_mut() else {
        return;
    };
    let rig = &s.rig;
    let mut fov = 54f32.to_radians();
    if rig.mode == 2
        && let Some(p) = s.path.get(s.frame)
    {
        cam.translation = p.position;
        cam.rotation = p.rotation;
        fov = if s.sampling.sphere {
            90f32.to_radians()
        } else {
            s.fixed().vertical_fov.min(150f32.to_radians())
        };
    } else if rig.mode == 1 {
        *cam = rig.free
    } else {
        let dir = Quat::from_euler(EulerRot::YXZ, rig.yaw, -rig.pitch, 0.) * Vec3::Z;
        *cam = Transform::from_translation(rig.target + dir * rig.distance)
            .looking_at(rig.target, Vec3::Y)
    }
    if let Projection::Perspective(ref mut p) = *projection
        && p.fov != fov
    {
        p.fov = fov
    }
}
pub fn gizmos(s: Res<Studio>, mut g: Gizmos) {
    let Some(w) = &s.world else { return };
    let b = w.bounds;
    let floor = b.min.y - 0.5;
    if s.rig.mode == 2 {
        return;
    }
    for i in -12..=12 {
        let d = i as f32 * 10.;
        let color = if i == 0 { rgb(0x355169) } else { rgb(0x1c3143) };
        g.line(Vec3::new(d, floor, -120.), Vec3::new(d, floor, 120.), color);
        g.line(Vec3::new(-120., floor, d), Vec3::new(120., floor, d), color);
    }
    if !s.show_path || s.path.is_empty() {
        return;
    }
    let gold = rgb(0xffb450);
    let mint = rgb(0x4cebc4);
    let faint = rgb(0x628bac);
    for pair in s.controls.windows(2) {
        g.line(pair[0].position, pair[1].position, faint)
    }
    for (i, key) in s.controls.iter().enumerate() {
        let p = key.position;
        let selected = i == s.active;
        let r = (s.rig.distance * 0.006).clamp(0.4, 2.);
        g.sphere(
            Isometry3d::from_translation(p),
            if selected { 1.35 * r } else { r },
            if selected { gold } else { mint },
        );
        if selected {
            g.line(p, Vec3::new(p.x, floor, p.z), gold)
        }
    }
    for pair in s.path.windows(2) {
        g.line(pair[0].position, pair[1].position, mint)
    }
    let pose = s.path[s.frame];
    let o = pose.position;
    g.sphere(Isometry3d::from_translation(o), 0.9, Color::WHITE);
    let c = s.fixed();
    let d = (b.radius() * 0.13).clamp(2., 14.);
    if s.sampling.sphere {
        g.sphere(Isometry3d::from_translation(o), d, mint);
        return;
    }
    let x = d * (c.horizontal_fov * 0.5).tan();
    let y = d * (c.vertical_fov * 0.5).tan();
    let factor = (d * 1.8 / x.max(y)).min(1.);
    let q = [(-x, -y), (x, -y), (x, y), (-x, y)]
        .map(|(x, y)| o + pose.rotation * Vec3::new(x, y, -d) * factor);
    for i in 0..4 {
        g.line(o, q[i], gold);
        g.line(q[i], q[(i + 1) % 4], gold)
    }
    for j in -2..=2 {
        let dir = pose.rotation * Vec3::new(j as f32 * x * 0.26, 0., -d);
        if let Ok(ray) = Dir3::new(dir)
            && let Some(h) = w.scene.pick(o, ray)
        {
            g.line(o, h, Color::srgba(1., 0.65, 0.1, 0.48));
        }
    }
}
