//! Shared drawing: the soft discs everything is filled with, colors that glow, and the ripples
//! that run across the water when something is assimilated.

use bevy::gizmos::config::{DefaultGizmoConfigGroup, GizmoConfigStore, GizmoLineJoint};
use bevy::prelude::*;

/// The disc meshes every fill shares, of radius 1, scaled by their transform: a plain one, and
/// a soft one whose opacity fades out from the center, for halos and clouds.
#[derive(Resource)]
pub struct Disc(pub Handle<Mesh>, pub Handle<Mesh>);

pub struct RipplesPlugin;

impl Plugin for RipplesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Ripples>()
            .add_systems(PreStartup, make_disc)
            .add_systems(Update, draw_ripples);
    }
}

fn make_disc(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(Disc(
        meshes.add(Circle::new(1.0).mesh().resolution(48)),
        meshes.add(soft_disc(48)),
    ));
}

/// A disc of radius 1 whose vertex colors go from opaque at the center to clear at the rim,
/// through rings that make the fall-off soft rather than a cone.
fn soft_disc(sides: u32) -> Mesh {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Indices, PrimitiveTopology};
    const RINGS: [(f32, f32); 3] = [(0.3, 0.75), (0.62, 0.3), (1.0, 0.0)];
    let mut positions = vec![[0.0, 0.0, 0.0]];
    let mut colors = vec![[1.0, 1.0, 1.0, 1.0]];
    for (radius, alpha) in RINGS {
        for i in 0..sides {
            let a = i as f32 / sides as f32 * std::f32::consts::TAU;
            positions.push([a.cos() * radius, a.sin() * radius, 0.0]);
            colors.push([1.0, 1.0, 1.0, alpha]);
        }
    }
    let uvs: Vec<[f32; 2]> = positions
        .iter()
        .map(|p| [p[0] * 0.5 + 0.5, 0.5 - p[1] * 0.5])
        .collect();
    let normals = vec![[0.0, 0.0, 1.0]; positions.len()];
    let mut indices = Vec::new();
    for i in 0..sides {
        let j = (i + 1) % sides;
        indices.extend([0, 1 + i, 1 + j]);
    }
    for ring in 0..RINGS.len() as u32 - 1 {
        let inner = 1 + ring * sides;
        let outer = inner + sides;
        for i in 0..sides {
            let j = (i + 1) % sides;
            indices.extend([
                inner + i,
                outer + i,
                outer + j,
                inner + i,
                outer + j,
                inner + j,
            ]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}

pub fn setup_gizmos(mut store: ResMut<GizmoConfigStore>) {
    let (config, _) = store.config_mut::<DefaultGizmoConfigGroup>();
    config.line.width = 1.6;
    config.line.joints = GizmoLineJoint::Round(4);
}

/// A color from hue (degrees), saturation, lightness and alpha.
pub fn hsla(hue: f32, saturation: f32, lightness: f32, alpha: f32) -> Color {
    Color::hsla(hue.rem_euclid(360.0), saturation, lightness, alpha)
}

/// The same color brighter than white, so that the bloom makes it glow.
pub fn glow(color: Color, strength: f32) -> Color {
    let c = color.to_linear();
    Color::LinearRgba(LinearRgba::new(
        c.red * strength,
        c.green * strength,
        c.blue * strength,
        c.alpha,
    ))
}

/// A disc filled with a color of its own, which can then be faded or recolored.
pub fn spawn_fill(
    commands: &mut Commands,
    disc: &Disc,
    materials: &mut Assets<ColorMaterial>,
    color: Color,
    z: f32,
) -> (Entity, Handle<ColorMaterial>) {
    spawn_disc(commands, disc.0.clone(), materials, color, z)
}

/// A soft glow: opaque at the center, fading to nothing at its radius.
pub fn spawn_glow(
    commands: &mut Commands,
    disc: &Disc,
    materials: &mut Assets<ColorMaterial>,
    color: Color,
    z: f32,
) -> (Entity, Handle<ColorMaterial>) {
    spawn_disc(commands, disc.1.clone(), materials, color, z)
}

fn spawn_disc(
    commands: &mut Commands,
    mesh: Handle<Mesh>,
    materials: &mut Assets<ColorMaterial>,
    color: Color,
    z: f32,
) -> (Entity, Handle<ColorMaterial>) {
    let material = materials.add(ColorMaterial {
        color,
        alpha_mode: bevy::sprite_render::AlphaMode2d::Blend,
        ..default()
    });
    let entity = commands
        .spawn((
            Mesh2d(mesh),
            MeshMaterial2d(material.clone()),
            Transform::from_xyz(0.0, 0.0, z),
        ))
        .id();
    (entity, material)
}

pub struct Ripple {
    pub center: Vec2,
    pub age: f32,
    pub life: f32,
    pub from: f32,
    pub to: f32,
    pub color: Color,
}

#[derive(Resource, Default)]
pub struct Ripples(pub Vec<Ripple>);

impl Ripples {
    pub fn add(&mut self, center: Vec2, from: f32, to: f32, color: Color, life: f32) {
        self.0.push(Ripple {
            center,
            age: 0.0,
            life,
            from,
            to,
            color,
        });
    }
}

fn draw_ripples(time: Res<Time>, mut ripples: ResMut<Ripples>, mut gizmos: Gizmos) {
    let dt = time.delta_secs();
    ripples.0.retain_mut(|ripple| {
        ripple.age += dt;
        let t = (ripple.age / ripple.life).min(1.0);
        let eased = 1.0 - (1.0 - t).powi(3);
        let radius = ripple.from + (ripple.to - ripple.from) * eased;
        let alpha = (1.0 - t).powi(2) * ripple.color.alpha();
        gizmos
            .circle_2d(ripple.center, radius, ripple.color.with_alpha(alpha))
            .resolution(64);
        ripple.age < ripple.life
    });
}
