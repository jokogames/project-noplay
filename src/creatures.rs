//! The other small beings of the water: six kinds, each with its own shape and its own way of
//! moving, born out of sight around the organism and gone again once it has left them far behind.

use crate::draw::{Disc, glow, hsla, spawn_fill, spawn_glow};
use crate::organism::{Absorbing, CameraSet, Player, View};
use crate::rng::{Rng, angle_delta, current, wander};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// A soft wandering blob. Becomes a vacuole, orbiting inside.
    Amoeba,
    /// A darting cell with a whip of a tail. Becomes a flagellum.
    Flagellate,
    /// A round cell fringed with hairs. Becomes a tuft of cilia on the membrane.
    Ciliate,
    /// A tiny machine, a cog that moves in straight lines and turns at right angles. Becomes a
    /// gear, meshing with the others.
    Cog,
    /// A shy photoreceptor that turns towards the organism and slips away. Becomes an eye.
    Eye,
    /// A glassy hexagonal shell, nearly still. Becomes a plate of the outer shell.
    Diatom,
}

pub const KINDS: [Kind; 6] = [
    Kind::Amoeba,
    Kind::Flagellate,
    Kind::Ciliate,
    Kind::Cog,
    Kind::Eye,
    Kind::Diatom,
];

impl Kind {
    pub fn index(self) -> usize {
        match self {
            Kind::Amoeba => 0,
            Kind::Flagellate => 1,
            Kind::Ciliate => 2,
            Kind::Cog => 3,
            Kind::Eye => 4,
            Kind::Diatom => 5,
        }
    }

    fn weight(self) -> f32 {
        match self {
            Kind::Amoeba => 3.0,
            Kind::Flagellate => 2.0,
            Kind::Ciliate => 2.0,
            Kind::Cog => 1.5,
            Kind::Eye => 1.2,
            Kind::Diatom => 1.6,
        }
    }

    pub fn hue(self, rng: &mut Rng) -> f32 {
        match self {
            Kind::Amoeba => rng.range(135.0, 170.0),
            Kind::Flagellate => rng.range(28.0, 50.0),
            Kind::Ciliate => rng.range(300.0, 335.0),
            Kind::Cog => rng.range(190.0, 210.0),
            Kind::Eye => rng.range(255.0, 280.0),
            Kind::Diatom => rng.range(50.0, 66.0),
        }
    }

    pub fn saturation(self) -> f32 {
        match self {
            Kind::Cog => 0.25,
            Kind::Diatom => 0.55,
            _ => 0.7,
        }
    }

    fn size(self) -> f32 {
        match self {
            Kind::Amoeba => 11.0,
            Kind::Flagellate => 7.0,
            Kind::Ciliate => 9.0,
            Kind::Cog => 8.0,
            Kind::Eye => 8.0,
            Kind::Diatom => 10.0,
        }
    }

    fn speed(self) -> f32 {
        match self {
            Kind::Amoeba => 9.0,
            Kind::Flagellate => 32.0,
            Kind::Ciliate => 16.0,
            Kind::Cog => 22.0,
            Kind::Eye => 12.0,
            Kind::Diatom => 3.0,
        }
    }
}

#[derive(Component)]
pub struct Npc {
    pub kind: Kind,
    pub radius: f32,
    pub hue: f32,
    pub seed: f32,
    pub velocity: Vec2,
    pub heading: f32,
    /// What the creature is doing, for those that move in steps (the cog).
    timer: f32,
    moving: bool,
    turn_to: f32,
    /// The fills it is drawn with, and the opacity each had at birth, to fade them.
    pub fills: Vec<(Entity, Handle<ColorMaterial>, f32)>,
    pupil: Option<Entity>,
}

pub struct CreaturesPlugin;

impl Plugin for CreaturesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, first_creatures)
            .add_systems(Update, (populate, behave, draw).chain().after(CameraSet));
    }
}

/// How many creatures live around the organism at once.
const POPULATION: usize = 30;

fn first_creatures(
    mut commands: Commands,
    mut rng: ResMut<Rng>,
    disc: Res<Disc>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    view: Res<View>,
    player: Query<&Player>,
) {
    let Ok(player) = player.single() else { return };
    for _ in 0..POPULATION / 2 {
        let distance = rng.range(player.radius * 4.0, view.half.length() * 1.1);
        let at = view.center + Vec2::from_angle(rng.angle()) * distance;
        spawn(
            &mut commands,
            &mut rng,
            &disc,
            &mut materials,
            at,
            player.radius,
        );
    }
}

fn populate(
    mut commands: Commands,
    mut rng: ResMut<Rng>,
    disc: Res<Disc>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    view: Res<View>,
    player: Query<&Player>,
    npcs: Query<(Entity, &Transform), (With<Npc>, Without<Absorbing>)>,
) {
    let Ok(player) = player.single() else { return };
    let reach = view.half.length();
    let mut alive = 0;
    for (entity, transform) in &npcs {
        if transform.translation.truncate().distance(view.center) > reach * 2.6 {
            commands.entity(entity).despawn();
        } else {
            alive += 1;
        }
    }
    // One at a time, so that they keep arriving rather than all at once.
    if alive < POPULATION {
        let at = view.center + Vec2::from_angle(rng.angle()) * rng.range(reach * 1.1, reach * 1.8);
        spawn(
            &mut commands,
            &mut rng,
            &disc,
            &mut materials,
            at,
            player.radius,
        );
    }
}

pub fn pick_kind(rng: &mut Rng) -> Kind {
    let total: f32 = KINDS.iter().map(|k| k.weight()).sum();
    let mut x = rng.f() * total;
    for kind in KINDS {
        x -= kind.weight();
        if x <= 0.0 {
            return kind;
        }
    }
    Kind::Amoeba
}

fn spawn(
    commands: &mut Commands,
    rng: &mut Rng,
    disc: &Disc,
    materials: &mut Assets<ColorMaterial>,
    at: Vec2,
    player_radius: f32,
) {
    let kind = pick_kind(rng);
    let hue = kind.hue(rng);
    let growth = (player_radius / crate::organism::BIRTH_RADIUS).sqrt();
    let radius = kind.size() * rng.range(0.8, 1.25) * growth;
    let saturation = kind.saturation();

    let mut fills = Vec::new();
    let (halo, halo_material) = spawn_glow(
        commands,
        disc,
        materials,
        hsla(hue, saturation, 0.5, 0.16),
        -2.0,
    );
    fills.push((halo, halo_material, 0.16));
    let body_alpha = match kind {
        Kind::Eye => 0.55,
        Kind::Cog => 0.12,
        Kind::Diatom => 0.1,
        _ => 0.22,
    };
    let body_light = if kind == Kind::Eye { 0.18 } else { 0.45 };
    let (body, body_material) = spawn_fill(
        commands,
        disc,
        materials,
        hsla(hue, saturation, body_light, body_alpha),
        -1.0,
    );
    fills.push((body, body_material, body_alpha));
    let mut pupil = None;
    if kind == Kind::Eye {
        let (entity, material) = spawn_fill(
            commands,
            disc,
            materials,
            glow(hsla(hue + 20.0, 0.8, 0.7, 1.0), 3.0),
            -0.5,
        );
        fills.push((entity, material, 1.0));
        pupil = Some(entity);
    }

    let children: Vec<Entity> = fills.iter().map(|(e, _, _)| *e).collect();
    let heading = rng.angle();
    commands
        .spawn((
            Npc {
                kind,
                radius,
                hue,
                seed: rng.range(0.0, 100.0),
                velocity: Vec2::ZERO,
                heading,
                timer: rng.range(0.0, 2.0),
                moving: true,
                turn_to: heading,
                fills,
                pupil,
            },
            Transform::from_translation(at.extend(0.0)),
            Visibility::default(),
        ))
        .add_children(&children);
}

fn behave(
    time: Res<Time>,
    mut rng: ResMut<Rng>,
    player: Query<(&Player, &Transform), Without<Npc>>,
    mut npcs: Query<(&mut Npc, &mut Transform), Without<Absorbing>>,
) {
    let Ok((player, player_transform)) = player.single() else {
        return;
    };
    let player_at = player_transform.translation.truncate();
    let dt = time.delta_secs().min(0.1);
    let t = time.elapsed_secs();
    let growth = (player.radius / crate::organism::BIRTH_RADIUS).sqrt();

    for (mut npc, mut transform) in &mut npcs {
        let at = transform.translation.truncate();
        let speed = npc.kind.speed() * growth;
        let seed = npc.seed;
        let mut desired = match npc.kind {
            Kind::Cog => {
                // Straight runs, pauses, quarter turns.
                npc.timer -= dt;
                if npc.timer <= 0.0 {
                    npc.moving = !npc.moving;
                    npc.timer = if npc.moving {
                        rng.range(1.2, 2.6)
                    } else {
                        rng.range(0.6, 1.4)
                    };
                    if !npc.moving {
                        let side = if rng.f() < 0.5 { 1.0 } else { -1.0 };
                        npc.turn_to = npc.heading + side * PI / 2.0;
                    }
                }
                if !npc.moving {
                    let delta = angle_delta(npc.heading, npc.turn_to);
                    npc.heading += delta * (dt * 4.0).min(1.0);
                    Vec2::ZERO
                } else {
                    Vec2::from_angle(npc.heading) * speed
                }
            }
            Kind::Flagellate => {
                // Darts: bursts of speed with the beat of its tail.
                npc.heading += wander(t * 0.8, seed) * dt * 1.6;
                let beat = 0.5 + 0.5 * (t * 2.2 + seed).sin().max(0.0);
                Vec2::from_angle(npc.heading) * speed * beat
            }
            _ => {
                npc.heading += wander(t * 0.5, seed) * dt * 0.8;
                Vec2::from_angle(npc.heading) * speed
            }
        };
        // The eye slips away from the organism when it comes close, never far.
        let away = at - player_at;
        let distance = away.length();
        if npc.kind == Kind::Eye && distance < player.radius * 5.0 && distance > 0.1 {
            let shy = 1.0 - distance / (player.radius * 5.0);
            desired += away / distance * speed * 1.8 * shy;
        }
        desired += current(at, t) * 4.0 * growth;
        npc.velocity = npc.velocity.lerp(desired, (dt * 1.5).min(1.0));
        transform.translation += (npc.velocity * dt).extend(0.0);
    }
}

/// Points around a closed wobbling outline.
fn blob(center: Vec2, radius: f32, t: f32, seed: f32, wobble: f32, count: usize) -> Vec<Vec2> {
    (0..=count)
        .map(|i| {
            let a = i as f32 / count as f32 * TAU;
            let r = radius
                * (1.0
                    + wobble * (3.0 * a + t * 0.9 + seed).sin()
                    + wobble * 0.6 * (2.0 * a - t * 1.3 + seed * 2.0).sin());
            center + Vec2::from_angle(a) * r
        })
        .collect()
}

fn polygon(center: Vec2, radius: f32, sides: usize, rotation: f32) -> Vec<Vec2> {
    (0..=sides)
        .map(|i| center + Vec2::from_angle(rotation + i as f32 / sides as f32 * TAU) * radius)
        .collect()
}

fn draw(
    time: Res<Time>,
    player: Query<&Transform, (With<Player>, Without<Npc>)>,
    npcs: Query<(&Npc, &Transform, Option<&Absorbing>)>,
    mut fills: Query<&mut Transform, (Without<Npc>, Without<Player>)>,
    mut gizmos: Gizmos,
) {
    let t = time.elapsed_secs();
    let player_at = player
        .single()
        .map(|p| p.translation.truncate())
        .unwrap_or_default();
    for (npc, transform, absorbing) in &npcs {
        let at = transform.translation.truncate();
        let fade = absorbing.map_or(1.0, |a| a.fade());
        let shrink = absorbing.map_or(1.0, |a| a.shrink());
        let r = npc.radius * shrink;
        let color = hsla(npc.hue, npc.kind.saturation(), 0.68, 0.75 * fade);
        let bright = glow(hsla(npc.hue, npc.kind.saturation(), 0.62, fade), 2.2);
        let seed = npc.seed;

        // The fills: a halo, the body, and for the eye its pupil.
        let mut body_scale = Vec2::splat(r);
        let mut body_rotation = 0.0;
        match npc.kind {
            Kind::Amoeba => {
                gizmos.linestrip_2d(blob(at, r, t, seed, 0.12, 32), color);
                gizmos.circle_2d(
                    at + Vec2::from_angle(t * 0.3 + seed) * r * 0.3,
                    r * 0.18,
                    bright,
                );
                body_scale = Vec2::new(
                    r * (1.0 + 0.08 * (t * 0.9 + seed).sin()),
                    r * (1.0 - 0.08 * (t * 0.9 + seed).sin()),
                );
            }
            Kind::Flagellate => {
                let forward = Vec2::from_angle(npc.heading);
                let side = forward.perp();
                gizmos.ellipse_2d(
                    Isometry2d::new(at, Rot2::radians(npc.heading)),
                    Vec2::new(r, r * 0.55),
                    color,
                );
                let tail: Vec<Vec2> = (0..=16)
                    .map(|i| {
                        let s = i as f32 / 16.0;
                        let wave = (s * 9.0 - t * 12.0 + seed).sin() * r * 0.45 * s;
                        at - forward * (r + s * r * 2.6) + side * wave
                    })
                    .collect();
                gizmos.linestrip_2d(tail, color.with_alpha(0.5 * fade));
                gizmos.circle_2d(at + forward * r * 0.4, r * 0.16, bright);
                body_scale = Vec2::new(r, r * 0.55);
                body_rotation = npc.heading;
            }
            Kind::Ciliate => {
                gizmos.circle_2d(at, r, color).resolution(28);
                for i in 0..18 {
                    let a = i as f32 / 18.0 * TAU + t * 0.2;
                    let beat = (a * 3.0 - t * 5.0 + seed).sin() * 0.35;
                    let base = at + Vec2::from_angle(a) * r;
                    let tip = at + Vec2::from_angle(a + beat * 0.25) * r * (1.35 + beat * 0.1);
                    gizmos.line_2d(base, tip, color.with_alpha(0.55 * fade));
                }
                gizmos.circle_2d(at, r * 0.3, bright);
            }
            Kind::Cog => {
                let turn = npc.heading + t * if npc.moving { 2.0 } else { 0.4 };
                gizmos.circle_2d(at, r * 0.7, bright).resolution(24);
                gizmos.circle_2d(at, r * 0.25, color).resolution(12);
                for i in 0..8 {
                    let a = turn + i as f32 / 8.0 * TAU;
                    let d = Vec2::from_angle(a);
                    let p = d.perp() * r * 0.12;
                    gizmos.linestrip_2d(
                        [
                            at + d * r * 0.7 - p,
                            at + d * r - p,
                            at + d * r + p,
                            at + d * r * 0.7 + p,
                        ],
                        bright,
                    );
                }
                // Its eye: a dot showing where it goes.
                gizmos.circle_2d(
                    at + Vec2::from_angle(npc.heading) * r * 0.45,
                    r * 0.08,
                    bright,
                );
                body_scale = Vec2::splat(r * 0.7);
            }
            Kind::Eye => {
                gizmos.circle_2d(at, r, color).resolution(28);
                gizmos
                    .circle_2d(at, r * 1.12, color.with_alpha(0.25 * fade))
                    .resolution(28);
                // The pupil turns towards the organism.
                if let Some(pupil) = npc.pupil
                    && let Ok(mut pupil) = fills.get_mut(pupil)
                {
                    let look = (player_at - at).normalize_or_zero() * 0.4;
                    let blink = ((t * 0.37 + seed).sin() > 0.97) as u8 as f32;
                    pupil.translation = (look * r).extend(0.5);
                    pupil.scale = Vec3::new(r * 0.38, r * 0.38 * (1.0 - blink * 0.85), 1.0);
                }
            }
            Kind::Diatom => {
                let turn = t * 0.15 + seed;
                gizmos.linestrip_2d(polygon(at, r, 6, turn), bright);
                gizmos.linestrip_2d(polygon(at, r * 0.55, 6, turn + PI / 6.0), color);
                for i in 0..6 {
                    let d = Vec2::from_angle(turn + i as f32 / 6.0 * TAU);
                    gizmos.line_2d(
                        at + d * r * 0.55,
                        at + d * r * 0.95,
                        color.with_alpha(0.4 * fade),
                    );
                }
                body_scale = Vec2::splat(r * 0.9);
            }
        }

        // The halo and the body: children of the creature, so in its own frame.
        for (index, (entity, _, _)) in npc.fills.iter().enumerate() {
            if Some(*entity) == npc.pupil {
                continue;
            }
            let Ok(mut fill) = fills.get_mut(*entity) else {
                continue;
            };
            if index == 0 {
                fill.scale = Vec3::new(r * 2.4, r * 2.4, 1.0);
            } else {
                fill.scale = body_scale.extend(1.0);
                fill.rotation = Quat::from_rotation_z(body_rotation);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_matches_kinds_order() {
        for (i, kind) in KINDS.iter().enumerate() {
            assert_eq!(kind.index(), i);
        }
    }
}
