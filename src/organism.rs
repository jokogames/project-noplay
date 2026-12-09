//! The organism: a nucleus in a membrane, with what is left of a machine about it (a ring of
//! metal arcs, an antenna, two jointed legs). It stays at the center of the screen. On its own
//! (noplay) it drifts towards whatever catches its attention; in play it goes where the pointer
//! or the finger is held.
//!
//! What it meets it assimilates: the creature is drawn in, then becomes a part of it. Parts of
//! one kind share a ring and spread themselves evenly round it, so that every new one moves the
//! others into a symmetry with one more member; their colors settle into a palette built on the
//! organism's own hue. Past a few of a kind, a new one strengthens the existing parts instead of
//! adding another. Its outline changes with what it eats (see `shape`).

use crate::bridge;
use crate::creatures::{Kind, Npc};
use crate::draw::{Disc, Ripples, glow, hsla, spawn_fill, spawn_glow};
use crate::rng::{angle_delta, current, lerp_hue, wander};
use crate::shape::Shape;
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// The organism's radius at birth, in world units.
pub const BIRTH_RADIUS: f32 = 18.0;
/// How many parts of one kind it can carry before new ones only strengthen them.
const MAX_PER_KIND: u32 = 8;
const ABSORB_TIME: f32 = 1.8;
const GOLDEN_ANGLE: f32 = 2.399_963;
/// How many of the organism's radii the shorter side of the screen shows, in portrait or in
/// landscape alike: a phone held either way sees the organism at the same size.
const VIEW_RADII: f32 = 12.0;

pub struct OrganismPlugin;

impl Plugin for OrganismPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_player).add_systems(
            Update,
            (
                (input, steer, follow_camera).chain().in_set(CameraSet),
                (start_absorbing, absorb, layout_parts, draw_player)
                    .chain()
                    .after(CameraSet),
            ),
        );
    }
}

/// Everything that moves the view: what comes after it draws around where the view is now.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct CameraSet;

/// Where the view is and how much of the world it shows.
#[derive(Resource)]
pub struct View {
    pub center: Vec2,
    /// World units per screen unit (the shorter side of the screen is 1000 screen units).
    pub scale: f32,
    /// Half the size of the view, in world units.
    pub half: Vec2,
}

#[derive(Resource, Default)]
pub struct Control {
    /// Where the pointer last held the organism to go, in play.
    target: Option<Vec2>,
    /// What it is drifting towards, in noplay, and for how long it has been.
    chase: Option<Entity>,
    chase_time: f32,
}

#[derive(Component)]
pub struct Player {
    pub radius: f32,
    target_radius: f32,
    pub hue: f32,
    velocity: Vec2,
    heading: f32,
    spin: f32,
    counts: [u32; 6],
    total: u32,
    /// Its outline, eased towards what its diet makes of it.
    shape: Shape,
    halo: Handle<ColorMaterial>,
    body: Handle<ColorMaterial>,
    inner: Handle<ColorMaterial>,
    fills: [Entity; 4],
}

/// A creature being drawn into the organism.
#[derive(Component)]
pub struct Absorbing {
    t: f32,
    /// Where it was, relative to the organism, when it touched.
    from: Vec2,
    /// The angle it came in at, in the organism's own turning frame.
    angle: f32,
}

impl Absorbing {
    /// How opaque it still is.
    pub fn fade(&self) -> f32 {
        let x = ((self.t - 0.5) / 0.5).clamp(0.0, 1.0);
        1.0 - x * x * (3.0 - 2.0 * x)
    }

    /// How large it still is.
    pub fn shrink(&self) -> f32 {
        1.0 - 0.75 * ease(self.t)
    }
}

/// A part of the organism, once a creature of its own.
#[derive(Component)]
pub struct Part {
    kind: Kind,
    /// Its place among the parts of its kind.
    order: u32,
    /// Where on the organism it is, eased towards its place in the symmetry.
    angle: f32,
    /// From 0 when it has just arrived to 1.
    grow: f32,
    /// Stronger each time a creature of its kind comes and there is no room for another part.
    level: f32,
    hue: f32,
    seed: f32,
    fills: Vec<(Entity, Handle<ColorMaterial>)>,
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Where each kind's ring starts, so that the rings interleave rather than line up.
fn kind_offset(kind: Kind) -> f32 {
    kind.index() as f32 * GOLDEN_ANGLE
}

/// How far round the color wheel from the organism's own hue a kind settles, in degrees: the
/// palette the parts share.
fn harmony(kind: Kind) -> f32 {
    match kind {
        Kind::Amoeba => 28.0,
        Kind::Flagellate => -32.0,
        Kind::Ciliate => 58.0,
        Kind::Cog => 0.0,
        Kind::Eye => 180.0,
        Kind::Diatom => -62.0,
    }
}

fn spawn_player(
    mut commands: Commands,
    disc: Res<Disc>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    windows: Query<&Window>,
) {
    let hue = bridge::pseudo_hue();
    let (halo, halo_material) = spawn_glow(
        &mut commands,
        &disc,
        &mut materials,
        hsla(hue, 0.7, 0.5, 0.2),
        1.0,
    );
    let (body, body_material) = spawn_fill(
        &mut commands,
        &disc,
        &mut materials,
        hsla(hue, 0.6, 0.45, 0.24),
        2.0,
    );
    let (inner, inner_material) = spawn_fill(
        &mut commands,
        &disc,
        &mut materials,
        hsla(hue, 0.5, 0.6, 0.1),
        2.5,
    );
    let (nucleus, _) = spawn_fill(
        &mut commands,
        &disc,
        &mut materials,
        glow(hsla(hue, 0.5, 0.75, 1.0), 2.6),
        4.0,
    );
    commands
        .spawn((
            Player {
                radius: BIRTH_RADIUS,
                target_radius: BIRTH_RADIUS,
                hue,
                velocity: Vec2::ZERO,
                heading: PI / 2.0,
                spin: 0.0,
                counts: [0; 6],
                total: 0,
                shape: Shape::default(),
                halo: halo_material,
                body: body_material,
                inner: inner_material,
                fills: [halo, body, inner, nucleus],
            },
            Transform::default(),
            Visibility::default(),
        ))
        .add_children(&[halo, body, inner, nucleus]);

    let scale = BIRTH_RADIUS * VIEW_RADII / 1000.0;
    let (w, h) = windows
        .single()
        .map(|w| (w.width(), w.height()))
        .unwrap_or((1280.0, 800.0));
    commands.insert_resource(View {
        center: Vec2::ZERO,
        scale,
        half: half_view(scale, w, h),
    });
}

fn half_view(scale: f32, width: f32, height: f32) -> Vec2 {
    let aspect = (width / height.max(1.0)).max(0.01);
    if aspect >= 1.0 {
        Vec2::new(500.0 * scale * aspect, 500.0 * scale)
    } else {
        Vec2::new(500.0 * scale, 500.0 * scale / aspect)
    }
}

fn input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    touches: Res<Touches>,
    windows: Query<&Window>,
    camera: Query<(&Camera, &GlobalTransform)>,
    mut control: ResMut<Control>,
) {
    if keys.just_pressed(KeyCode::Space) {
        bridge::set_noplay_state(!bridge::noplay());
    }
    if bridge::noplay() {
        control.target = None;
        return;
    }
    let Ok(window) = windows.single() else { return };
    let Ok((camera, camera_transform)) = camera.single() else {
        return;
    };
    let pointer = if mouse.pressed(MouseButton::Left) {
        window.cursor_position()
    } else {
        touches.first_pressed_position()
    };
    if let Some(pointer) = pointer
        && let Ok(world) = camera.viewport_to_world_2d(camera_transform, pointer)
    {
        control.target = Some(world);
    }
}

fn steer(
    time: Res<Time>,
    mut control: ResMut<Control>,
    view: Res<View>,
    mut player: Query<(&mut Player, &mut Transform), Without<Npc>>,
    npcs: Query<(Entity, &Transform), (With<Npc>, Without<Absorbing>)>,
) {
    let Ok((mut player, mut transform)) = player.single_mut() else {
        return;
    };
    let dt = time.delta_secs().min(0.1);
    let t = time.elapsed_secs();
    let at = transform.translation.truncate();
    let growth = (player.radius / BIRTH_RADIUS).sqrt();
    let cruise = 50.0 * growth;

    let desired = if bridge::noplay() {
        // Curiosity: keep to one creature for a while, then look around again.
        control.chase_time += dt;
        let lost = control.chase.is_none_or(|e| npcs.get(e).is_err());
        if lost || control.chase_time > 14.0 {
            let forward = Vec2::from_angle(player.heading);
            let reach = view.half.length() * 1.5;
            control.chase = npcs
                .iter()
                .map(|(e, tr)| {
                    let to = tr.translation.truncate() - at;
                    let d = to.length();
                    let facing = forward.dot(to / d.max(0.001));
                    (e, d - facing * player.radius * 4.0, d)
                })
                .filter(|(_, _, d)| *d < reach)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(e, _, _)| e);
            control.chase_time = 0.0;
        }
        // Its mood: sometimes eager, sometimes almost still.
        let mood = 0.6 + 0.4 * wander(t * 0.15, 3.3);
        let wobble = Vec2::from_angle(player.heading + PI / 2.0) * wander(t * 0.7, 9.1) * 0.35;
        match control.chase.and_then(|e| npcs.get(e).ok()) {
            Some((_, target)) => {
                let to = target.translation.truncate() - at;
                (to.normalize_or_zero() + wobble) * cruise * mood
            }
            None => {
                let roam = player.heading + wander(t * 0.3, 1.7) * 0.8;
                Vec2::from_angle(roam) * cruise * 0.5 * mood
            }
        }
    } else {
        match control.target {
            Some(target) => {
                let to = target - at;
                let d = to.length();
                if d < player.radius * 0.3 {
                    Vec2::ZERO
                } else {
                    to / d * cruise * 1.3 * (d / (player.radius * 2.5)).min(1.0)
                }
            }
            None => Vec2::ZERO,
        }
    };

    let drift = current(at, t) * 3.0 * growth;
    let velocity = player.velocity.lerp(desired + drift, (dt * 1.2).min(1.0));
    player.velocity = velocity;
    transform.translation += (velocity * dt).extend(0.0);
    if velocity.length() > 2.0 {
        let towards = velocity.to_angle();
        let delta = angle_delta(player.heading, towards);
        player.heading += delta * (dt * 1.5).min(1.0);
    }
    player.spin += dt * 0.05;
    let grow = (player.target_radius - player.radius) * (dt * 0.5).min(1.0);
    player.radius += grow;
    let diet = Shape::from_counts(&player.counts);
    player.shape.ease_towards(&diet, dt * 0.35);
}

fn follow_camera(
    time: Res<Time>,
    mut view: ResMut<View>,
    windows: Query<&Window>,
    player: Query<(&Player, &Transform), Without<Camera>>,
    mut camera: Query<(&mut Transform, &mut Projection), With<Camera>>,
) {
    let Ok((player, player_transform)) = player.single() else {
        return;
    };
    let Ok((mut transform, mut projection)) = camera.single_mut() else {
        return;
    };
    let dt = time.delta_secs().min(0.1);
    let target = player.radius * VIEW_RADII / 1000.0;
    view.scale += (target - view.scale) * (dt * 0.4).min(1.0);
    view.center = player_transform.translation.truncate();
    if let Ok(window) = windows.single() {
        view.half = half_view(view.scale, window.width(), window.height());
    }
    transform.translation = view.center.extend(transform.translation.z);
    if let Projection::Orthographic(ortho) = projection.as_mut() {
        ortho.scale = view.scale;
    }
}

fn start_absorbing(
    mut commands: Commands,
    mut ripples: ResMut<Ripples>,
    player: Query<(&Player, &Transform), Without<Npc>>,
    npcs: Query<(Entity, &Npc, &Transform), Without<Absorbing>>,
) {
    let Ok((player, player_transform)) = player.single() else {
        return;
    };
    let at = player_transform.translation.truncate();
    for (entity, npc, transform) in &npcs {
        let to = transform.translation.truncate() - at;
        if to.length() < player.radius * 0.95 + npc.radius * 0.6 {
            commands.entity(entity).insert(Absorbing {
                t: 0.0,
                from: to,
                angle: to.to_angle() - player.spin,
            });
            ripples.add(
                transform.translation.truncate(),
                npc.radius,
                npc.radius * 3.0,
                hsla(npc.hue, npc.kind.saturation(), 0.7, 0.6),
                1.2,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn absorb(
    mut commands: Commands,
    time: Res<Time>,
    disc: Res<Disc>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut ripples: ResMut<Ripples>,
    mut player: Query<(Entity, &mut Player, &Transform), Without<Npc>>,
    mut npcs: Query<(Entity, &Npc, &mut Transform, &mut Absorbing)>,
    mut parts: Query<&mut Part>,
) {
    let Ok((player_entity, mut player, player_transform)) = player.single_mut() else {
        return;
    };
    let at = player_transform.translation.truncate();
    let dt = time.delta_secs().min(0.1);
    for (entity, npc, mut transform, mut absorbing) in &mut npcs {
        absorbing.t += dt / ABSORB_TIME;
        let inside = Vec2::from_angle(absorbing.angle + player.spin) * player.radius * 0.55;
        let relative = absorbing.from.lerp(inside, ease(absorbing.t));
        transform.translation = (at + relative).extend(0.5);
        let fade = absorbing.fade();
        for (_, material, alpha) in &npc.fills {
            if let Some(mut material) = materials.get_mut(material) {
                material.color.set_alpha(alpha * fade);
            }
        }
        if absorbing.t < 1.0 {
            continue;
        }

        // Assimilated.
        commands.entity(entity).despawn();
        let kind = npc.kind;
        let index = kind.index();
        player.total += 1;
        player.hue = lerp_hue(player.hue, npc.hue, 0.05);
        player.target_radius = BIRTH_RADIUS * (1.0 + 0.045 * player.total as f32).sqrt();
        bridge::set_assimilated(player.total);
        ripples.add(
            at,
            player.radius,
            player.radius * 1.9,
            glow(hsla(player.hue + harmony(kind), 0.6, 0.7, 0.5), 1.5),
            2.4,
        );

        if player.counts[index] < MAX_PER_KIND {
            let fills = part_fills(&mut commands, &disc, &mut materials, kind, npc.hue);
            let children: Vec<Entity> = fills.iter().map(|(e, _)| *e).collect();
            let part = commands
                .spawn((
                    Part {
                        kind,
                        order: player.counts[index],
                        angle: absorbing.angle,
                        grow: 0.0,
                        level: 1.0,
                        hue: npc.hue,
                        seed: npc.seed,
                        fills,
                    },
                    Transform::default(),
                    Visibility::default(),
                ))
                .id();
            commands.entity(player_entity).add_child(part);
            for child in children {
                commands.entity(player_entity).add_child(child);
            }
            player.counts[index] += 1;
        } else if let Some(mut weakest) = parts
            .iter_mut()
            .filter(|p| p.kind == kind && p.level < 2.2)
            .min_by(|a, b| a.level.total_cmp(&b.level))
        {
            weakest.level += 0.2;
            weakest.hue = lerp_hue(weakest.hue, npc.hue, 0.4);
        }
    }
}

fn part_fills(
    commands: &mut Commands,
    disc: &Disc,
    materials: &mut Assets<ColorMaterial>,
    kind: Kind,
    hue: f32,
) -> Vec<(Entity, Handle<ColorMaterial>)> {
    match kind {
        Kind::Amoeba => vec![spawn_fill(
            commands,
            disc,
            materials,
            hsla(hue, 0.6, 0.5, 0.0),
            3.0,
        )],
        Kind::Eye => vec![
            spawn_fill(commands, disc, materials, hsla(hue, 0.25, 0.88, 0.0), 3.2),
            spawn_fill(commands, disc, materials, hsla(hue, 0.8, 0.6, 0.0), 3.4),
        ],
        _ => Vec::new(),
    }
}

fn layout_parts(time: Res<Time>, player: Query<&Player>, mut parts: Query<&mut Part>) {
    let Ok(player) = player.single() else { return };
    let dt = time.delta_secs().min(0.1);
    for mut part in &mut parts {
        let n = player.counts[part.kind.index()].max(1) as f32;
        let place = kind_offset(part.kind) + part.order as f32 * TAU / n;
        let delta = angle_delta(part.angle, place);
        part.angle += delta * (dt * 0.6).min(1.0);
        part.grow = (part.grow + dt * 0.4).min(1.0);
        let settle = (player.hue + harmony(part.kind)).rem_euclid(360.0);
        part.hue = lerp_hue(part.hue, settle, (dt * 0.12).min(1.0));
    }
}

/// The membrane's radius at an angle: the outline its diet gave it, breathing, rippling, and
/// stretching as the organism swims.
fn membrane(player: &Player, angle: f32, t: f32) -> f32 {
    let r = player.radius;
    let speed = (player.velocity.length() / (60.0 * (r / BIRTH_RADIUS).sqrt())).min(1.0);
    let relative = angle - player.heading;
    let ripple = 0.045 * (3.0 * angle + t * 1.1).sin()
        + 0.03 * (5.0 * angle - t * 0.7 + 1.3).sin()
        + 0.02 * (2.0 * angle + t * 0.4).sin();
    r * (player.shape.outline(relative, angle - player.spin, t)
        + ripple * player.shape.suppleness()
        + 0.07 * speed * (2.0 * relative).cos())
}

fn arc(gizmos: &mut Gizmos, center: Vec2, radius: f32, from: f32, span: f32, color: Color) {
    let steps = 20;
    gizmos.linestrip_2d(
        (0..=steps)
            .map(|i| center + Vec2::from_angle(from + span * i as f32 / steps as f32) * radius),
        color,
    );
}

fn draw_player(
    time: Res<Time>,
    control: Res<Control>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    player: Query<(&Player, &Transform)>,
    parts: Query<&Part>,
    mut fills: Query<&mut Transform, (Without<Player>, Without<Npc>)>,
    mut gizmos: Gizmos,
) {
    let Ok((player, transform)) = player.single() else {
        return;
    };
    let t = time.elapsed_secs();
    let at = transform.translation.truncate();
    let r = player.radius;
    let hue = player.hue;

    // The membrane, twice: the outer skin and a fainter one inside it.
    let skin: Vec<Vec2> = (0..=96)
        .map(|i| {
            let a = i as f32 / 96.0 * TAU;
            at + Vec2::from_angle(a) * membrane(player, a, t)
        })
        .collect();
    gizmos.linestrip_2d(skin, hsla(hue, 0.7, 0.74, 0.9));
    let under: Vec<Vec2> = (0..=64)
        .map(|i| {
            let a = i as f32 / 64.0 * TAU;
            at + Vec2::from_angle(a) * membrane(player, a + 0.4, t - 1.0) * 0.88
        })
        .collect();
    gizmos.linestrip_2d(under, hsla(hue, 0.6, 0.7, 0.22));

    // Its fills.
    // The body's fills are discs: stretch them into the ellipse that best covers the outline.
    let reach = |relative: f32| {
        let a = player.heading + relative;
        player.shape.outline(relative, a - player.spin, t)
    };
    let (front, back) = (reach(0.0), reach(PI));
    let along = (front + back) / 2.0;
    let across = (reach(PI / 2.0) + reach(-PI / 2.0)) / 2.0;
    let shift = Vec2::from_angle(player.heading) * (front - back) / 2.0 * r;
    let turn = Quat::from_rotation_z(player.heading);
    let beat = 1.0 + 0.07 * (t * 1.6).sin() + 0.04 * (t * 3.2).sin().max(0.0);
    let sizes = [r * 2.6, r * 1.02, r * 0.6, r * 0.2 * beat];
    for (i, (entity, size)) in player.fills.iter().zip(sizes).enumerate() {
        if let Ok(mut fill) = fills.get_mut(*entity) {
            // The nucleus stays round and centered.
            let (sx, sy, offset) = if i < 3 {
                (along, across, shift)
            } else {
                (1.0, 1.0, Vec2::ZERO)
            };
            fill.scale = Vec3::new(size * sx, size * sy, 1.0);
            fill.rotation = turn;
            fill.translation = offset.extend(fill.translation.z);
        }
    }
    for (handle, color) in [
        (&player.halo, hsla(hue, 0.7, 0.5, 0.2)),
        (&player.body, hsla(hue, 0.6, 0.42, 0.24)),
        (&player.inner, hsla(hue, 0.5, 0.6, 0.1)),
    ] {
        if let Some(mut material) = materials.get_mut(handle) {
            material.color = color;
        }
    }

    // What is left of the machine: a ring of metal arcs about the nucleus, an antenna that
    // points the way, two jointed legs paddling.
    let steel = glow(Color::hsla(195.0, 0.25, 0.78, 0.85), 1.5);
    for i in 0..3 {
        let from = t * 0.6 + i as f32 * TAU / 3.0;
        arc(&mut gizmos, at, r * 0.36, from, 1.25, steel);
    }
    let forward = player.heading + 0.12 * (t * 0.9).sin();
    let base = at + Vec2::from_angle(forward) * membrane(player, forward, t);
    let tip = at + Vec2::from_angle(forward) * r * 1.5;
    gizmos.line_2d(base, tip, steel.with_alpha(0.6));
    gizmos.circle_2d(tip, r * 0.06, glow(hsla(hue, 0.6, 0.7, 1.0), 3.0));
    let pace = t * (1.5 + player.velocity.length() / (r * 0.6));
    for side in [-1.0f32, 1.0] {
        let a = player.heading + side * PI * 0.72;
        let hip = at + Vec2::from_angle(a) * membrane(player, a, t);
        let swing = (pace + side * 1.4).sin() * 0.45;
        let knee = hip + Vec2::from_angle(a + side * 0.4 + swing) * r * 0.32;
        let foot = knee + Vec2::from_angle(a + side * 1.1 + swing * 1.4) * r * 0.28;
        gizmos.linestrip_2d([hip, knee, foot], steel.with_alpha(0.55));
        gizmos.circle_2d(knee, r * 0.03, steel);
    }

    // The parts.
    for part in &parts {
        let g = ease(part.grow) * part.level;
        let alpha = ease(part.grow);
        let sat = part.kind.saturation();
        let color = hsla(part.hue, sat, 0.72, 0.85 * alpha);
        let bright = glow(hsla(part.hue, sat, 0.65, alpha), 2.0);
        let a = part.angle + player.spin;
        let d = Vec2::from_angle(a);
        let seed = part.seed;
        match part.kind {
            Kind::Amoeba => {
                let orbit = a + t * 0.12;
                let local = Vec2::from_angle(orbit) * r * (0.52 + 0.04 * (t * 0.5 + seed).sin());
                let size = r * 0.12 * g;
                gizmos.circle_2d(at + local, size, color).resolution(20);
                gizmos
                    .circle_2d(at + local, size * 0.3, bright)
                    .resolution(10);
                if let Some((entity, handle)) = part.fills.first() {
                    if let Ok(mut fill) = fills.get_mut(*entity) {
                        fill.translation = local.extend(3.0);
                        fill.scale = Vec3::new(size, size, 1.0);
                    }
                    if let Some(mut m) = materials.get_mut(handle) {
                        m.color = hsla(part.hue, sat, 0.5, 0.3 * alpha);
                    }
                }
            }
            Kind::Flagellate => {
                let root = at + d * membrane(player, a, t);
                let side = d.perp();
                let length = r * 1.15 * g;
                let points: Vec<(Vec2, Color)> = (0..=20)
                    .map(|i| {
                        let s = i as f32 / 20.0;
                        let wave = (s * 7.0 - t * 6.0 + seed).sin() * r * 0.14 * s * g;
                        (
                            root + d * s * length + side * wave,
                            color.with_alpha(0.85 * alpha * (1.0 - s * 0.9)),
                        )
                    })
                    .collect();
                gizmos.linestrip_gradient_2d(points);
            }
            Kind::Ciliate => {
                for k in 0..5 {
                    let ak = a + (k as f32 - 2.0) * 0.09;
                    let root = at + Vec2::from_angle(ak) * membrane(player, ak, t);
                    let beat = (t * 4.5 - k as f32 * 0.7 + seed).sin();
                    let tip = root + Vec2::from_angle(ak + beat * 0.35) * r * 0.24 * g;
                    gizmos.line_2d(root, tip, color.with_alpha(0.7 * alpha));
                }
            }
            Kind::Cog => {
                let center = at + d * r * 0.76;
                let size = r * 0.11 * g;
                let turn_way = if part.order % 2 == 0 { 1.0 } else { -1.0 };
                let turn = t * 1.1 * turn_way + seed;
                let metal = glow(hsla(part.hue, sat, 0.78, alpha), 1.6);
                gizmos.circle_2d(center, size, metal).resolution(16);
                gizmos.circle_2d(center, size * 0.35, color).resolution(8);
                for k in 0..7 {
                    let dk = Vec2::from_angle(turn + k as f32 / 7.0 * TAU);
                    gizmos.line_2d(center + dk * size, center + dk * size * 1.45, metal);
                }
            }
            Kind::Eye => {
                let local = d * r * 0.62;
                let size = r * 0.1 * g;
                let look = Vec2::from_angle(player.heading) * size * 0.45;
                let blink = ((t * 0.29 + seed).sin() > 0.985) as u8 as f32;
                gizmos.circle_2d(at + local, size, color).resolution(20);
                if let [(white, white_handle), (pupil, pupil_handle)] = part.fills.as_slice() {
                    if let Ok(mut fill) = fills.get_mut(*white) {
                        fill.translation = local.extend(3.2);
                        fill.scale = Vec3::new(size, size * (1.0 - blink * 0.9), 1.0);
                    }
                    if let Ok(mut fill) = fills.get_mut(*pupil) {
                        fill.translation = (local + look).extend(3.4);
                        fill.scale = Vec3::new(size * 0.45, size * 0.45 * (1.0 - blink), 1.0);
                    }
                    if let Some(mut m) = materials.get_mut(white_handle) {
                        m.color = hsla(part.hue, 0.25, 0.88, 0.85 * alpha);
                    }
                    if let Some(mut m) = materials.get_mut(pupil_handle) {
                        m.color = glow(hsla(part.hue + 180.0, 0.8, 0.55, alpha), 2.5);
                    }
                }
            }
            Kind::Diatom => {
                let n = player.counts[part.kind.index()].max(1) as f32;
                let span = TAU / n * 0.62 * ease(part.grow);
                let radius = r * (1.2 + 0.06 * (part.level - 1.0));
                arc(&mut gizmos, at, radius, a - span / 2.0, span, bright);
                arc(
                    &mut gizmos,
                    at,
                    radius * 0.95,
                    a - span * 0.45,
                    span * 0.9,
                    color.with_alpha(0.3 * alpha),
                );
                for end in [a - span / 2.0, a + span / 2.0] {
                    let e = Vec2::from_angle(end);
                    gizmos.line_2d(at + e * radius * 0.93, at + e * radius, color);
                }
            }
        }
    }

    // In play, where it is going.
    if let Some(target) = control.target
        && target.distance(at) > r * 0.5
    {
        let pulse = 0.5 + 0.5 * (t * 3.0).sin();
        gizmos
            .circle_2d(
                target,
                r * (0.25 + 0.05 * pulse),
                hsla(hue, 0.5, 0.8, 0.25 + 0.15 * pulse),
            )
            .resolution(24);
    }
}
