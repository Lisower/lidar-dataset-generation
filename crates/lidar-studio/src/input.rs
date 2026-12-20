use super::*;
use bevy::input::mouse::MouseWheel;
use ui::A;

fn wrap(i: usize, delta: i32, count: usize) -> usize {
    (i as i32 + delta).rem_euclid(count.max(1) as i32) as usize
}
fn push(s: &mut Studio, pose: ScannerPose) {
    if s.controls.len() >= 96 {
        return;
    }
    if s.kind == 2 {
        s.kind = 1
    }
    if s.kind == 3 || s.kind == 5 {
        s.kind = 4
    }
    s.add = false;
    s.controls.push(pose);
    s.active = s.controls.len() - 1;
    s.rebuild()
}
fn action(s: &mut Studio, a: A, cam: &Transform) {
    use A::*;
    let limit = s.controls.len();
    let sample = &mut s.sampling;
    let cfg = &mut s.config;
    match a {
        Rays => sample.rays = !sample.rays,
        Sphere => sample.sphere = !sample.sphere,
        Density => {
            s.density = if s.density.is_some() {
                Option::None
            } else {
                Some(4.)
            }
        }
        Auto => s.auto = !s.auto,
        Step(d) => {
            if let Some(v) = &mut s.density {
                *v = (*v * 2f32.powi(d)).clamp(0.25, 512.)
            } else {
                cfg.sample_step = (cfg.sample_step + 0.05 * d as f32).clamp(0.05, 5.)
            }
        }
        H(d) | V(d) => {
            let fixed = s.fixed();
            s.auto = false;
            s.sampling.sphere = false;
            s.config.horizontal_fov = fixed.horizontal_fov.to_degrees().round().to_radians();
            s.config.vertical_fov = fixed.vertical_fov.to_degrees().round().to_radians();
            let angle = if matches!(a, H(_)) {
                &mut s.config.horizontal_fov
            } else {
                &mut s.config.vertical_fov
            };
            *angle = (angle.to_degrees() + 5. * d as f32)
                .clamp(5., 175.)
                .to_radians()
        }
        Noise(d) => {
            cfg.noise_probability = (cfg.noise_probability + 0.001 * d as f32).clamp(0., 1.)
        }
        Extent(d) => cfg.noise_extent = (cfg.noise_extent + 0.2 * d as f32).clamp(0., 50.),
        Scatter(d) => {
            sample.scatter = (sample.scatter + 0.05 * d as f32).clamp(0., 1. - sample.reflection)
        }
        Mirror(d) => {
            sample.reflection = (sample.reflection + 0.05 * d as f32).clamp(0., 1. - sample.scatter)
        }
        Gap(d) => sample.transmission = (sample.transmission + 0.05 * d as f32).clamp(0., 1.),
        Budget(d) => {
            sample.ray_budget = sample
                .ray_budget
                .saturating_add_signed(d as isize * 25000)
                .clamp(25000, 500000)
        }
        _ => {
            match a {
                Page(d) => s.page = wrap(s.page, d, s.presets.len().div_ceil(7)),
                Preset(i) if !s.busy() => {
                    s.selected = i;
                    s.reload()
                }
                SeedEdit => s.edit = Some(String::new()),
                Random if !s.busy() => {
                    s.seed = Seed::from_entropy().0 % 100000000;
                    s.reload()
                }
                Reload => s.reload(),
                Camera(i) => {
                    s.rig.free = *cam;
                    s.rig.mode = i;
                }
                Fit => s.reset_camera(),
                Path => s.show_path = !s.show_path,
                Render(i) => {
                    s.render = i;
                    s.result_dirty = true;
                    if i == 2 {
                        s.seek(s.frame)
                    }
                }
                Layer(i) => {
                    s.layers[i] = !s.layers[i];
                    s.result_dirty = true
                }
                Kind(d) => {
                    s.kind = wrap(s.kind, d, KINDS.len());
                    s.sampling.sphere = s.kind >= 4;
                    if s.kind <= 1 && limit >= 2 && limit <= 12 {
                        s.rebuild()
                    } else {
                        s.route()
                    }
                }
                Frames(d) => {
                    s.steps = s.steps.saturating_add_signed(d as isize).clamp(1, 96);
                    if s.kind >= 3 { s.route() } else { s.rebuild() }
                }
                Height(d) => {
                    let prev = s.height;
                    s.height = (s.height + 2. * d as f32).clamp(1., 300.);
                    for key in &mut s.controls {
                        key.position.y += s.height - prev
                    }
                    s.rebuild()
                }
                Clear if s.world.is_some() => {
                    s.controls.clear();
                    s.active = 0;
                    s.kind = 1;
                    s.frame = 0;
                    s.add = true;
                    s.show_path = true;
                    s.rig.mode = 0;
                    s.aim = true;
                    s.rebuild();
                    s.msg = "Поставьте первый узел".into();
                }
                New => {
                    s.route_seed += 1;
                    s.route()
                }
                Add => {
                    s.add = !s.add;
                    s.show_path = true;
                    s.rig.mode = 0
                }
                Record if s.world.is_some() => {
                    s.aim = false;
                    push(
                        s,
                        ScannerPose {
                            position: cam.translation,
                            rotation: cam.rotation,
                        },
                    )
                }
                Delete if limit > 0 => {
                    s.controls.remove(s.active);
                    s.active = s.active.min(limit.saturating_sub(2));
                    s.rebuild()
                }
                Aim => {
                    s.aim = !s.aim;
                    s.rebuild()
                }
                Select(d) => s.active = wrap(s.active, d, limit),
                Y(d) if limit > 0 => {
                    s.controls[s.active].position.y += d as f32;
                    s.rebuild()
                }
                Play => s.play(),
                Prev | Next => {
                    s.running = false;
                    s.render = 2;
                    s.seek(wrap(s.frame, if a == Prev { -1 } else { 1 }, s.path.len()))
                }
                Seek => {
                    s.running = false;
                    s.scrubbing = true;
                    s.render = 2;
                }
                Speed => {
                    s.speed = match s.speed as u32 {
                        1 => 3.,
                        3 => 6.,
                        6 => 12.,
                        _ => 1.,
                    }
                }
                One => {
                    s.composite = false;
                    s.running = false;
                    s.render = 2;
                    s.seek(s.frame)
                }
                Sum => {
                    s.composite = !s.composite;
                    s.result_dirty = true
                }
                Save | Export => s.msg = s.save(a == Save).unwrap_or_else(|e| e),
                Format => s.format_ply = !s.format_ply,
                _ => {}
            }
            return;
        }
    }
    s.invalidate();
    s.msg = "Параметры изменены".into()
}
pub fn events(
    mut state: ResMut<Studio>,
    window: Single<&Window>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut wheel: MessageReader<MouseWheel>,
    view: Single<(&Camera, &GlobalTransform, &Transform), With<Camera3d>>,
    counts: Res<view::Counts>,
    time: Res<Time>,
) {
    let s = &mut *state;
    let (cam, global, transform) = *view;
    let (w, h, scale) = ui::dims(&window);
    let dy = wheel.read().map(|e| e.y).sum::<f32>();
    if scale <= 0. || !window.focused {
        return;
    }
    let left = mouse.pressed(MouseButton::Left);
    if !left {
        s.dragging = false;
        s.scrubbing = false
    }
    if let Some(value) = &mut s.edit {
        for (digit, key) in [
            KeyCode::Digit0,
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
            KeyCode::Digit5,
            KeyCode::Digit6,
            KeyCode::Digit7,
            KeyCode::Digit8,
            KeyCode::Digit9,
        ]
        .iter()
        .enumerate()
        {
            if keys.just_pressed(*key) && value.len() < 9 {
                value.push_str(&digit.to_string())
            }
        }
        if keys.just_pressed(KeyCode::Backspace) {
            value.pop();
        }
        if keys.just_pressed(KeyCode::Enter) || mouse.just_pressed(MouseButton::Left) {
            if let Ok(n) = value.parse() {
                s.seed = n;
                s.reload()
            }
            s.edit = None;
        } else if keys.just_pressed(KeyCode::Escape) {
            s.edit = None
        }
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        s.add = false;
        s.dragging = false;
        s.running = false
    }
    for (key, a) in [
        (KeyCode::Space, A::Play),
        (KeyCode::ArrowLeft, A::Prev),
        (KeyCode::ArrowRight, A::Next),
        (KeyCode::Home, A::Fit),
        (KeyCode::Insert, A::Record),
        (KeyCode::Delete, A::Delete),
        (KeyCode::Tab, A::Camera((s.rig.mode + 1) % 3)),
    ] {
        if keys.just_pressed(key) {
            action(s, a, transform)
        }
    }
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    if s.rig.mode == 1 {
        let axis = |a, b| (keys.pressed(a) as i32 - keys.pressed(b) as i32) as f32;
        let velocity = Vec3::new(
            axis(KeyCode::KeyD, KeyCode::KeyA),
            axis(KeyCode::KeyE, KeyCode::KeyQ),
            axis(KeyCode::KeyS, KeyCode::KeyW),
        );
        s.rig.free.translation +=
            transform.rotation * velocity * time.delta_secs() * if shift { 70. } else { 18. };
    }
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    let p = cursor / scale;
    let delta = p - s.previous;
    s.previous = p;
    let inside = p.x > ui::LEFT && p.x < w - ui::RIGHT && p.y > ui::TOP && p.y < h - ui::BOTTOM;
    if mouse.just_pressed(MouseButton::Left) {
        if let Some(t) = ui::layout(s, w, h, &counts)
            .0
            .iter()
            .rev()
            .find(|t| t.action != A::None && t.rect.contains(p))
        {
            action(s, t.action, transform);
            if t.action != A::Seek {
                return;
            }
        } else if inside && s.show_path && s.rig.mode != 2 {
            if s.add {
                if let Ok(ray) = cam.viewport_to_world(global, cursor)
                    && let Some(world) = &s.world
                    && let Some(hit) = world.scene.pick(ray.origin, ray.direction)
                {
                    let point = hit + Vec3::Y * s.height;
                    push(s, ScannerPose::looking_at(point, hit));
                    s.add = false;
                } else {
                    s.msg = "Выберите поверхность".into()
                }
                return;
            }
            if let Some((i, _)) = s
                .controls
                .iter()
                .enumerate()
                .filter_map(|(i, key)| {
                    cam.world_to_viewport(global, key.position)
                        .ok()
                        .map(|q| (i, q.distance(cursor)))
                })
                .filter(|(_, d)| *d < 18. * scale)
                .min_by(|a, b| a.1.total_cmp(&b.1))
            {
                s.active = i;
                s.dragging = true;
                s.running = false;
                return;
            }
        }
    }
    if s.scrubbing {
        let (l, r) = ui::timeline(w);
        let n = ((p.x - l) / (r - l)).clamp(0., 1.) * s.path.len().saturating_sub(1) as f32;
        s.seek(n.round() as usize);
        return;
    }
    if p.x < ui::LEFT && dy != 0. {
        action(s, A::Page(if dy < 0. { 1 } else { -1 }), transform)
    }
    if !inside {
        return;
    }
    if s.dragging && left && delta != Vec2::ZERO && s.active < s.controls.len() {
        let key = &mut s.controls[s.active];
        if shift {
            key.position.y -= delta.y * s.rig.distance / 850.
        } else if let Ok(ray) = cam.viewport_to_world(global, cursor)
            && ray.direction.y.abs() > 0.01
        {
            let d = (key.position.y - ray.origin.y) / ray.direction.y;
            if (0.1..1000.).contains(&d) {
                key.position = ray.get_point(d)
            }
        }
        s.rebuild();
        return;
    }
    let right = mouse.pressed(MouseButton::Right);
    match s.rig.mode {
        0 => {
            s.rig.distance = (s.rig.distance * (-dy * 0.11).exp()).clamp(1., 1500.);
            if right || mouse.pressed(MouseButton::Middle) {
                s.rig.target +=
                    transform.rotation * Vec3::new(-delta.x, delta.y, 0.) * s.rig.distance / 850.;
            } else if left {
                s.rig.yaw -= delta.x * 0.006;
                s.rig.pitch = (s.rig.pitch + delta.y * 0.006).clamp(-1.5, 1.56)
            }
        }
        1 if right => {
            let (yaw, pitch, _) = transform.rotation.to_euler(EulerRot::YXZ);
            s.rig.free.rotation = Quat::from_euler(
                EulerRot::YXZ,
                yaw - delta.x * 0.005,
                (pitch - delta.y * 0.005).clamp(-1.55, 1.55),
                0.,
            );
        }
        _ => {}
    }
}
