//! The water: specks of matter drifting at several depths and a few great pale clouds far below.
//! They are placed on the screen rather than in the world, so they keep their size whatever the
//! zoom, and they slide by at a fraction of the organism's speed, which is what gives depth.

use crate::draw::{Disc, hsla, spawn_glow};
use crate::organism::{CameraSet, View};
use crate::rng::{Rng, wander};
use bevy::prelude::*;

/// The side of the square the specks repeat over, in screen units (the shorter side of the
/// screen is 1000 of them).
const TILE: f32 = 2600.0;

pub struct BackgroundPlugin;

impl Plugin for BackgroundPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(
            Update,
            (drift, draw_specks, place_clouds).chain().after(CameraSet),
        );
    }
}

struct Speck {
    at: Vec2,
    depth: f32,
    size: f32,
    phase: f32,
    hue: f32,
}

#[derive(Component)]
struct Cloud {
    at: Vec2,
    depth: f32,
    size: f32,
    phase: f32,
}

#[derive(Resource)]
struct Water {
    specks: Vec<Speck>,
    /// How far the view has moved, in screen units, for a layer of depth 1.
    offset: Vec2,
    last_center: Option<Vec2>,
}

fn setup(
    mut commands: Commands,
    mut rng: ResMut<Rng>,
    disc: Res<Disc>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    let specks = (0..260)
        .map(|_| {
            let depth = rng.range(0.15, 1.0);
            Speck {
                at: Vec2::new(rng.f() * TILE, rng.f() * TILE),
                depth,
                size: rng.range(0.6, 2.2) * (0.5 + depth),
                phase: rng.angle(),
                hue: rng.range(160.0, 215.0),
            }
        })
        .collect();
    commands.insert_resource(Water {
        specks,
        offset: Vec2::ZERO,
        last_center: None,
    });

    for _ in 0..9 {
        let hue = rng.range(170.0, 230.0);
        let (entity, _) = spawn_glow(
            &mut commands,
            &disc,
            &mut materials,
            hsla(hue, 0.6, 0.35, rng.range(0.05, 0.1)),
            -20.0,
        );
        commands.entity(entity).insert(Cloud {
            at: Vec2::new(rng.f() * TILE, rng.f() * TILE),
            depth: rng.range(0.05, 0.2),
            size: rng.range(260.0, 650.0),
            phase: rng.angle(),
        });
    }
}

fn wrap(p: Vec2) -> Vec2 {
    Vec2::new(p.x.rem_euclid(TILE), p.y.rem_euclid(TILE)) - Vec2::splat(TILE / 2.0)
}

fn drift(view: Res<View>, mut water: ResMut<Water>) {
    if let Some(last) = water.last_center {
        let moved = (view.center - last) / view.scale;
        water.offset += moved;
    }
    water.last_center = Some(view.center);
}

fn draw_specks(time: Res<Time>, view: Res<View>, water: Res<Water>, mut gizmos: Gizmos) {
    let t = time.elapsed_secs();
    for speck in &water.specks {
        let sway = Vec2::new(
            wander(t * 0.4, speck.phase),
            wander(t * 0.4, speck.phase + 7.0),
        ) * 14.0;
        let screen = wrap(speck.at - water.offset * speck.depth + sway);
        let world = view.center + screen * view.scale;
        let twinkle = 0.55 + 0.45 * (t * 0.7 + speck.phase).sin();
        let color = hsla(speck.hue, 0.5, 0.65, 0.16 * speck.depth * twinkle + 0.03);
        gizmos
            .circle_2d(world, speck.size * view.scale, color)
            .resolution(6);
    }
}

fn place_clouds(
    time: Res<Time>,
    view: Res<View>,
    water: Res<Water>,
    mut clouds: Query<(&Cloud, &mut Transform)>,
) {
    let t = time.elapsed_secs();
    for (cloud, mut transform) in &mut clouds {
        let screen = wrap(cloud.at - water.offset * cloud.depth);
        let world = view.center + screen * view.scale;
        let breathe = 1.0 + 0.08 * (t * 0.13 + cloud.phase).sin();
        transform.translation = world.extend(-20.0);
        transform.scale = Vec3::new(
            cloud.size * view.scale * breathe,
            cloud.size * view.scale / breathe,
            1.0,
        );
    }
}
