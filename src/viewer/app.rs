use std::f32::consts::FRAC_PI_2;

// ====================
// Bevy stuff.
// ====================
use bevy::app::AppExit;
use bevy::asset::RenderAssetUsages;
use bevy::camera::{ClearColorConfig, Hdr, ScalingMode};
use bevy::core_pipeline::core_3d::{AlphaMask3d, Opaque3d};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin};
use bevy::input::mouse::{MouseMotion, MouseWheel};
use bevy::log::LogPlugin;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::picking::hover::Hovered;
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::render_phase::ViewBinnedRenderPhases;
use bevy::render::settings::{RenderCreation, WgpuFeatures, WgpuSettings};
use bevy::render::sync_world::MainEntity;
use bevy::render::{Extract, ExtractSchedule, RenderApp, RenderPlugin};
use bevy::ui::{BackgroundColor as UiBackgroundColor, BorderColor, Pressed, Val};
use bevy::ui_widgets::{Activate, Button as UiButton, observe};
use bevy::window::WindowResolution;
// ====================
// Particles.
// ====================
use bevy_hanabi::graph::{Expr, ScalarValue, Value};
use bevy_hanabi::{
    ConformToSphereModifier,
    EffectAsset,
    EffectMaterial,
    EffectProperties,
    EffectSpawner,
    HanabiMainCamera,
    HanabiPlugin,
    OrientModifier,
    ParticleEffect,
    SetPositionCone3dModifier,
    SetPositionSphereModifier,
    VectorType,
};

// ====================
// Editor.
// ====================
use crate::shared::proto::deserialize_effect_asset;
use crate::viewer::particles::ParticleTextures;
use crate::viewer::server::{ServerPlugin, ViewerCommandEvent};

const DEFAULT_FONT: &str = crate::common::VIEWER_FONT;
const PIXELS_PER_UNIT: f32 = 3.0;

/// Component to track force field sources for gizmo rendering
#[derive(Component)]
pub struct ForceFieldSource
{
    pub origin:         Vec3,
    pub radius:         f32,
    pub influence_dist: f32,
}

/// Component to mark force field gizmo entities
#[derive(Component)]
pub struct ForceFieldGizmo;

/// Component marker for visual bounding box entities
#[derive(Component)]
pub struct VisualBbox
{
    pub min: Vec3,
    pub max: Vec3,
}

pub fn viewer_main()
{
    let mut wgpu_settings = WgpuSettings::default();
    wgpu_settings
        .features
        .set(WgpuFeatures::VERTEX_WRITABLE_STORAGE, true);

    App::new()
        .add_plugins(
            DefaultPlugins
                .set(LogPlugin {
                    level: bevy::log::Level::INFO,
                    filter: "wgpu=error,naga=warn".to_string(),
                    ..default()
                })
                .set(RenderPlugin {
                    render_creation: RenderCreation::Automatic(Box::new(wgpu_settings)),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Drakkar VFX :: Viewer".to_string(),
                        position: WindowPosition::Automatic,
                        resolution: WindowResolution::new(800, 800),
                        ..default()
                    }),
                    ..default()
                }),
        )
        .add_plugins(HanabiPlugin)
        .add_plugins(HanabiBinnedPhaseCleanupPlugin)
        .add_plugins(FrameTimeDiagnosticsPlugin::default())
        .add_plugins(ServerPlugin)
        .init_resource::<CameraController>()
        .init_resource::<ViewerSettings>()
        .init_resource::<ParticleStats>()
        .init_resource::<BackgroundColor>()
        .init_resource::<ViewerState>()
        .add_systems(Startup, sys_setup)
        .add_systems(
            Update,
            (
                sys_sync_view_mode,
                sys_camera_controller_system,
                sys_input_system,
                sys_particle_stats,
                sys_ui_text,
                sys_update_grid_gizmos,
                sys_update_grid,
                sys_handle_server_commands,
                sys_update_background,
                sys_button_hover_effects,
                sys_close_on_esc,
            ),
        )
        .add_systems(Update, sys_render_force_field_gizmos)
        .run();
}

/// Workaround for upstream `bevy_hanabi 0.20` leaving stale `TemporaryRenderEntity` handles
/// in Bevy's retained `AlphaMask3d`/`Opaque3d` binned render phases when effects despawn or swap.
struct HanabiBinnedPhaseCleanupPlugin;

impl Plugin for HanabiBinnedPhaseCleanupPlugin
{
    fn build(&self, app: &mut App)
    {
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app.add_systems(ExtractSchedule, sys_prune_hanabi_binned_phases);
        }
    }
}

fn sys_prune_hanabi_binned_phases(
    active: Extract<Query<Entity, With<ParticleEffectEntity>>>,
    mut removed: Extract<RemovedComponents<ParticleEffectEntity>>,
    mut alpha_mask_phases: ResMut<ViewBinnedRenderPhases<AlphaMask3d>>,
    mut opaque_phases: ResMut<ViewBinnedRenderPhases<Opaque3d>>,
)
{
    for entity in active.iter().chain(removed.read()) {
        let main_entity = MainEntity::from(entity);
        for phase in alpha_mask_phases.values_mut() {
            phase.remove(main_entity);
        }
        for phase in opaque_phases.values_mut() {
            phase.remove(main_entity);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewMode
{
    #[default]
    D2,
    D3,
}

#[derive(Component)]
pub struct ViewerWorldCamera;

#[derive(Component)]
pub struct ViewerCamera2d;

#[derive(Component)]
pub struct ViewerCamera3d;

#[derive(Component)]
pub struct ViewModeButtonText;

#[derive(Component)]
pub struct GridLine;

#[derive(Component)]
pub enum UiText
{
    ParticleCount,
    Bbox,
    Fps,
    Controls,
    SpawnerInfo,
    TimingInfo,
    EmptyState,
    ErrorState,
}

#[derive(Component)]
pub struct ParticleEffectEntity;

#[derive(Component)]
pub enum ButtonType
{
    DarkBackground,
    LightBackground,
    Gizmos,
    Grid,
    ViewMode,
}

#[derive(Resource, Default)]
pub struct ViewerState
{
    pub has_asset:     bool,
    pub error_message: Option<String>,
}

fn sys_close_on_esc(kb: Res<ButtonInput<KeyCode>>, mut exit: MessageWriter<AppExit>)
{
    if kb.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
}

fn sys_sync_view_mode(
    mut cmds: Commands,
    viewer_settings: Res<ViewerSettings>,
    mut last_mode: Local<Option<ViewMode>>,
    mut cam2d_query: Query<(Entity, &mut Camera), (With<ViewerCamera2d>, Without<ViewerCamera3d>)>,
    mut cam3d_query: Query<(Entity, &mut Camera), (With<ViewerCamera3d>, Without<ViewerCamera2d>)>,
    mut mode_text_query: Query<&mut Text, With<ViewModeButtonText>>,
)
{
    if *last_mode == Some(viewer_settings.view_mode) {
        return;
    }
    *last_mode = Some(viewer_settings.view_mode);
    let is_3d = viewer_settings.view_mode == ViewMode::D3;

    if let Ok((e2d, mut c2d)) = cam2d_query.single_mut() {
        c2d.is_active = !is_3d;
        if is_3d {
            cmds.entity(e2d)
                .remove::<(HanabiMainCamera, IsDefaultUiCamera)>();
        } else {
            cmds.entity(e2d)
                .insert((HanabiMainCamera, IsDefaultUiCamera));
        }
    }
    if let Ok((e3d, mut c3d)) = cam3d_query.single_mut() {
        c3d.is_active = is_3d;
        if is_3d {
            cmds.entity(e3d)
                .insert((HanabiMainCamera, IsDefaultUiCamera));
        } else {
            cmds.entity(e3d)
                .remove::<(HanabiMainCamera, IsDefaultUiCamera)>();
        }
    }
    for mut text in mode_text_query.iter_mut() {
        **text = if is_3d { "3D" } else { "2D" }.to_string();
    }
}

fn sys_camera_controller_system(
    kb: Res<ButtonInput<KeyCode>>,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    mut mouse_motion: MessageReader<MouseMotion>,
    mut scroll: MessageReader<MouseWheel>,
    viewer_settings: Res<ViewerSettings>,
    mut cam2d_query: Query<
        (&mut Transform, &mut Projection),
        (With<ViewerCamera2d>, Without<ViewerCamera3d>),
    >,
    mut cam3d_query: Query<&mut Transform, (With<ViewerCamera3d>, Without<ViewerCamera2d>)>,
    mut camera_controller: ResMut<CameraController>,
    time: Res<Time>,
)
{
    const CAMERA_SPEED: f32 = 200.0;
    const ZOOM_SPEED: f32 = 2.0;
    const SMOOTHING_FACTOR: f32 = 8.0;
    const ORBIT_SPEED: f32 = 1.6;

    let dt = time.delta_secs();

    match viewer_settings.view_mode {
        ViewMode::D2 => {
            mouse_motion.clear();
            let mut dir = Vec2::ZERO;
            if kb.pressed(KeyCode::KeyW) || kb.pressed(KeyCode::ArrowUp) {
                dir.y += 1.0;
            }
            if kb.pressed(KeyCode::KeyS) || kb.pressed(KeyCode::ArrowDown) {
                dir.y -= 1.0;
            }
            if kb.pressed(KeyCode::KeyA) || kb.pressed(KeyCode::ArrowLeft) {
                dir.x -= 1.0;
            }
            if kb.pressed(KeyCode::KeyD) || kb.pressed(KeyCode::ArrowRight) {
                dir.x += 1.0;
            }

            if dir.length() > 0.0 {
                dir = dir.normalize();
                let zoom = camera_controller.zoom;
                camera_controller.position += dir * CAMERA_SPEED * zoom * dt;
            }

            let mut zoom_delta = 0.0;
            if kb.pressed(KeyCode::KeyQ) {
                zoom_delta += ZOOM_SPEED * dt;
            }
            if kb.pressed(KeyCode::KeyE) {
                zoom_delta -= ZOOM_SPEED * dt;
            }

            if zoom_delta != 0.0 {
                camera_controller.zoom *= (1.0_f32 + zoom_delta).max(0.1);
                camera_controller.zoom = camera_controller
                    .zoom
                    .clamp(camera_controller.min_zoom, camera_controller.max_zoom);
            }

            for wheel in scroll.read() {
                let zoom_delta = wheel.y * ZOOM_SPEED * dt;
                camera_controller.zoom *= (1.0_f32 - zoom_delta).max(0.1);
                camera_controller.zoom = camera_controller
                    .zoom
                    .clamp(camera_controller.min_zoom, camera_controller.max_zoom);
            }

            if let Ok((mut camera_transform, mut projection)) = cam2d_query.single_mut() {
                let target = camera_controller.position.extend(0.0);
                let current = camera_transform.translation;
                let smoothed = current.lerp(target, (SMOOTHING_FACTOR * dt).min(1.0));
                camera_transform.translation = smoothed;
                if let Projection::Orthographic(ref mut ortho) = *projection {
                    ortho.scale = camera_controller.zoom / PIXELS_PER_UNIT;
                }
            }
        }
        ViewMode::D3 => {
            if kb.pressed(KeyCode::KeyA) || kb.pressed(KeyCode::ArrowLeft) {
                camera_controller.yaw -= ORBIT_SPEED * dt;
            }
            if kb.pressed(KeyCode::KeyD) || kb.pressed(KeyCode::ArrowRight) {
                camera_controller.yaw += ORBIT_SPEED * dt;
            }
            if kb.pressed(KeyCode::KeyW) || kb.pressed(KeyCode::ArrowUp) {
                camera_controller.pitch = (camera_controller.pitch + ORBIT_SPEED * dt).min(1.35);
            }
            if kb.pressed(KeyCode::KeyS) || kb.pressed(KeyCode::ArrowDown) {
                camera_controller.pitch = (camera_controller.pitch - ORBIT_SPEED * dt).max(-1.35);
            }
            if camera_controller.auto_orbit {
                camera_controller.yaw += 0.45 * dt;
            }

            for motion in mouse_motion.read() {
                if mouse_buttons.pressed(MouseButton::Left) {
                    camera_controller.yaw -= motion.delta.x * 0.008;
                    camera_controller.pitch =
                        (camera_controller.pitch + motion.delta.y * 0.008).clamp(-1.35, 1.35);
                }
            }

            if kb.pressed(KeyCode::KeyQ) {
                camera_controller.distance *= (1.0 + ZOOM_SPEED * dt).max(0.1);
            }
            if kb.pressed(KeyCode::KeyE) {
                camera_controller.distance *= (1.0 - ZOOM_SPEED * dt).max(0.1);
            }
            for wheel in scroll.read() {
                camera_controller.distance *= (1.0 - wheel.y * ZOOM_SPEED * dt).max(0.1);
            }
            camera_controller.distance = camera_controller.distance.clamp(10.0, 250.0);

            if let Ok(mut transform) = cam3d_query.single_mut() {
                let offset = camera_controller.orbit_offset();
                *transform = Transform::from_translation(camera_controller.orbit_target + offset)
                    .looking_at(camera_controller.orbit_target, Vec3::Y);
            }
        }
    }
}

fn sys_input_system(
    kb: Res<ButtonInput<KeyCode>>,
    mut viewer_settings: ResMut<ViewerSettings>,
    mut camera_controller: ResMut<CameraController>,
)
{
    if kb.just_pressed(KeyCode::KeyG) {
        viewer_settings.show_grid = !viewer_settings.show_grid;
    }
    if kb.just_pressed(KeyCode::KeyB) {
        viewer_settings.show_bbox = !viewer_settings.show_bbox;
    }
    if kb.just_pressed(KeyCode::KeyI) {
        viewer_settings.show_stats = !viewer_settings.show_stats;
    }
    if kb.just_pressed(KeyCode::KeyV) {
        viewer_settings.view_mode = match viewer_settings.view_mode {
            ViewMode::D2 => ViewMode::D3,
            ViewMode::D3 => ViewMode::D2,
        };
    }
    if kb.just_pressed(KeyCode::KeyO) {
        camera_controller.auto_orbit = !camera_controller.auto_orbit;
    }
    if kb.just_pressed(KeyCode::KeyR) {
        let auto_orbit = camera_controller.auto_orbit;
        *camera_controller = CameraController {
            auto_orbit,
            ..Default::default()
        };
    }
}

fn sys_particle_stats(
    mut particle_stats: ResMut<ParticleStats>,
    time: Res<Time>,
    particle_query: Query<(Entity, &EffectSpawner)>,
)
{
    let current_time = time.elapsed_secs_f64();
    let delta_time = time.delta_secs();

    particle_stats.particle_count = 0;
    particle_stats.bbox_size = Vec2::new(32.0, 32.0);

    if let Some((_entity, spawner)) = particle_query.iter().next() {
        // TODO: update particle count
        let spawn_count = spawner.spawn_count;
        if spawner.settings.is_once() {
            particle_stats.spawner_type = "Once".to_string();
        } else {
            particle_stats.spawner_type = "Rate".to_string();
        }
        particle_stats.effect_age += delta_time;
        particle_stats.total_spawned = particle_stats.total_spawned.saturating_add(spawn_count);
    } else {
        // TODO: update particle count
        particle_stats.spawner_type = "None".to_string();
    }
    particle_stats.last_update_time = current_time;
}

fn sys_ui_text(
    viewer_settings: Res<ViewerSettings>,
    particle_stats: Res<ParticleStats>,
    viewer_state: Res<ViewerState>,
    time: Res<Time>,
    diagnostics: Res<DiagnosticsStore>,
    mut ui_text_query: Query<(&mut Text, &UiText)>,
)
{
    for (mut text, ui_text) in ui_text_query.iter_mut() {
        let value = match ui_text {
            UiText::ParticleCount => {
                if viewer_settings.show_stats && viewer_state.has_asset {
                    format!("Particles: {}", particle_stats.particle_count)
                } else {
                    String::new()
                }
            }
            UiText::SpawnerInfo => {
                if viewer_settings.show_stats && viewer_state.has_asset {
                    format!(
                        "Spawner: {} | Total: {}",
                        particle_stats.spawner_type, particle_stats.total_spawned
                    )
                } else {
                    String::new()
                }
            }
            UiText::TimingInfo => {
                if viewer_settings.show_stats && viewer_state.has_asset {
                    let current_time = time.elapsed_secs_f64();
                    let sin_time = current_time.sin();
                    format!("Time: {:.1}s | Sin(time): {:.3}", current_time, sin_time)
                } else {
                    String::new()
                }
            }
            UiText::Bbox => {
                if viewer_settings.show_bbox && viewer_state.has_asset {
                    format!(
                        "BBox: {:.1}x{:.1}",
                        particle_stats.bbox_size.x, particle_stats.bbox_size.y
                    )
                } else {
                    String::new()
                }
            }
            UiText::Fps => {
                if viewer_settings.show_stats {
                    if let Some(fps) = diagnostics.get(&FrameTimeDiagnosticsPlugin::FPS) {
                        if let Some(value) = fps.smoothed() {
                            format!("FPS: {:.1}", value)
                        } else {
                            "FPS: --".to_string()
                        }
                    } else {
                        "FPS: --".to_string()
                    }
                } else {
                    String::new()
                }
            }
            UiText::Controls => {
                "WASD: Move/Orbit | Q/E: Zoom | V: 2D/3D | G: Grid | B: BBox | O: Orbit | R: Reset | Esc: Exit"
                    .to_string()
            }
            UiText::EmptyState => {
                if !viewer_state.has_asset && viewer_state.error_message.is_none() {
                    "No particle effect loaded.\nOpen a .hanabi file from the editor to view it here."
                        .to_string()
                } else {
                    String::new()
                }
            }
            UiText::ErrorState => {
                if let Some(ref error) = viewer_state.error_message {
                    format!("Error loading effect:\n{}", error)
                } else {
                    String::new()
                }
            }
        };
        **text = value;
    }
}

fn sys_update_grid(
    viewer_settings: Res<ViewerSettings>,
    grid_query: Query<Entity, With<GridLine>>,
    grid_label_query: Query<Entity, With<GridLabel>>,
    mut cmds: Commands,
)
{
    let visibility = if viewer_settings.view_mode == ViewMode::D2 && viewer_settings.show_grid {
        Visibility::Visible
    } else {
        Visibility::Hidden
    };
    for entity in grid_query.iter() {
        cmds.entity(entity).insert(visibility);
    }
    for entity in grid_label_query.iter() {
        cmds.entity(entity).insert(visibility);
    }
}

fn is_3d_effect(asset: &EffectAsset, path: Option<&str>) -> bool
{
    if let Some(p) = path {
        let lower = p.to_ascii_lowercase();
        if lower.contains("_3d") || lower.contains("3d_") || lower.contains("-3d") {
            return true;
        }
    }
    let lower_name = asset.name.to_ascii_lowercase();
    if lower_name.contains("3d") {
        return true;
    }
    for modifier in asset.init_modifiers() {
        let r = modifier.as_reflect();
        if r.downcast_ref::<SetPositionSphereModifier>().is_some()
            || r.downcast_ref::<SetPositionCone3dModifier>().is_some()
        {
            return true;
        }
    }
    for modifier in asset.render_modifiers() {
        if modifier
            .as_reflect()
            .downcast_ref::<OrientModifier>()
            .is_some()
        {
            return true;
        }
    }
    false
}

fn sys_handle_server_commands(
    mut events: MessageReader<ViewerCommandEvent>,
    mut cmds: Commands,
    mut effects: ResMut<Assets<EffectAsset>>,
    mut viewer_state: ResMut<ViewerState>,
    mut viewer_settings: ResMut<ViewerSettings>,
    particle_textures: Option<Res<ParticleTextures>>,
    asset_server: Res<AssetServer>,
    query_effects: Query<Entity, With<ParticleEffectEntity>>,
    query_force_fields: Query<Entity, With<ForceFieldSource>>,
)
{
    for event in events.read() {
        match event {
            ViewerCommandEvent::OpenAsset { asset } => {
                let mut asset = asset.clone();
                if asset.spawner.period().range()[0] > 3.0 {
                    asset.spawner.set_period(1.0.into());
                }

                viewer_settings.view_mode = if is_3d_effect(&asset, None) {
                    ViewMode::D3
                } else {
                    ViewMode::D2
                };

                spawn_effect(
                    &mut cmds,
                    &mut effects,
                    &asset,
                    particle_textures.as_deref(),
                    &asset_server,
                    &query_effects,
                    &query_force_fields,
                );
                viewer_state.has_asset = true;
                viewer_state.error_message = None;
            }

            ViewerCommandEvent::OpenAssetFile { path: file_path } => {
                match std::fs::read_to_string(file_path) {
                    Ok(content) => match deserialize_effect_asset(&content) {
                        Ok(mut effect) => {
                            if effect.spawner.period().range()[0] > 3.0 {
                                effect.spawner.set_period(1.0.into());
                            }

                            viewer_settings.view_mode =
                                if is_3d_effect(&effect, Some(file_path.as_str())) {
                                    ViewMode::D3
                                } else {
                                    ViewMode::D2
                                };

                            spawn_effect(
                                &mut cmds,
                                &mut effects,
                                &effect,
                                particle_textures.as_deref(),
                                &asset_server,
                                &query_effects,
                                &query_force_fields,
                            );
                            viewer_state.has_asset = true;
                            viewer_state.error_message = None;
                        }
                        Err(e) => {
                            error!("Failed to parse effect file {}: {}", file_path, e);
                            viewer_state.has_asset = false;
                            viewer_state.error_message = Some(format!("Parse error: {}", e));
                        }
                    },
                    Err(e) => {
                        error!("Failed to read effect file {}: {}", file_path, e);
                        viewer_state.has_asset = false;
                        viewer_state.error_message = Some(format!("File read error: {}", e));
                    }
                }
            }
        }
    }
}

fn literal_vec3(module: &bevy_hanabi::Module, handle: bevy_hanabi::ExprHandle) -> Vec3
{
    match module.get(handle) {
        Some(Expr::Literal(lit)) => match lit.value {
            Value::Vector(vector) if vector.vector_type() == VectorType::VEC3F => {
                let values = vector.get_all::<f32>();
                Vec3::new(values[0], values[1], values[2])
            }
            _ => Vec3::ZERO,
        },
        _ => Vec3::ZERO,
    }
}

fn literal_f32(module: &bevy_hanabi::Module, handle: bevy_hanabi::ExprHandle) -> f32
{
    match module.get(handle) {
        Some(Expr::Literal(lit)) => match lit.value {
            Value::Scalar(ScalarValue::Float(f)) => f,
            Value::Scalar(ScalarValue::Int(i)) => i as f32,
            _ => 0.0,
        },
        _ => 0.0,
    }
}

fn spawn_effect(
    cmds: &mut Commands,
    effects: &mut Assets<EffectAsset>,
    asset: &EffectAsset,
    particle_textures: Option<&ParticleTextures>,
    asset_server: &AssetServer,
    query_effects: &Query<Entity, With<ParticleEffectEntity>>,
    query_force_fields: &Query<Entity, With<ForceFieldSource>>,
)
{
    for entity in query_effects.iter() {
        cmds.entity(entity).despawn();
    }
    for entity in query_force_fields.iter() {
        cmds.entity(entity).despawn();
    }
    let handle = effects.add(asset.clone());
    let mut entity_cmds = cmds.spawn((
        ParticleEffect::new(handle),
        EffectProperties::default(),
        Transform::from_xyz(0.0, 0.0, 0.0),
        Visibility::Visible,
        ParticleEffectEntity,
    ));

    let texture_layout = asset.module().texture_layout();
    if !texture_layout.layout.is_empty()
        && let Some(textures) = particle_textures
    {
        let images = texture_layout
            .layout
            .iter()
            .map(|slot| textures.resolve(&slot.name, asset_server))
            .collect();
        entity_cmds.insert(EffectMaterial { images });
    }

    let module = asset.module();
    for modifier in asset.update_modifiers() {
        if let Some(conform) = modifier
            .as_reflect()
            .downcast_ref::<ConformToSphereModifier>()
        {
            let origin = literal_vec3(module, conform.origin);
            let radius = literal_f32(module, conform.radius);
            let influence_dist = literal_f32(module, conform.influence_dist);
            cmds.spawn((
                ForceFieldSource {
                    origin,
                    radius,
                    influence_dist,
                },
                Transform::from_translation(origin),
                Visibility::Visible,
            ));
        }
    }
}

fn sys_setup(
    mut cmds: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut images: ResMut<Assets<Image>>,
    asset_server: Res<AssetServer>,
    camera_controller: Res<CameraController>,
)
{
    cmds.insert_resource(ParticleTextures::build(&mut images));
    let clear_color = ClearColorConfig::Custom(Color::srgb_u8(4, 4, 10));

    let projection = OrthographicProjection {
        scale: 1.0 / PIXELS_PER_UNIT,
        near: -200.0,
        far: 200.0,
        scaling_mode: ScalingMode::WindowSize,
        ..OrthographicProjection::default_2d()
    };
    cmds.spawn((
        ViewerCamera2d,
        ViewerWorldCamera,
        Camera2d,
        HanabiMainCamera,
        IsDefaultUiCamera,
        Hdr,
        Camera {
            order: 0,
            is_active: true,
            clear_color,
            ..default()
        },
        Projection::Orthographic(projection),
        Transform::from_translation(Vec3::ZERO),
        Tonemapping::Linear,
        Bloom::default(),
    ));

    let orbit_offset = camera_controller.orbit_offset();
    cmds.spawn((
        ViewerCamera3d,
        ViewerWorldCamera,
        Camera3d::default(),
        Hdr,
        Camera {
            order: 0,
            is_active: false,
            clear_color,
            ..default()
        },
        Projection::Perspective(PerspectiveProjection {
            fov: 45.0_f32.to_radians(),
            near: 0.1,
            far: 1000.0,
            ..default()
        }),
        Transform::from_translation(camera_controller.orbit_target + orbit_offset)
            .looking_at(camera_controller.orbit_target, Vec3::Y),
        Tonemapping::Linear,
        Bloom::default(),
    ));

    setup_ui(&mut cmds, &asset_server);
    setup_grid(&mut cmds, &mut meshes, &mut materials, &asset_server);
}

fn on_button_activate(
    activate: On<Activate>,
    buttons: Query<&ButtonType>,
    mut background_color: ResMut<BackgroundColor>,
    mut viewer_settings: ResMut<ViewerSettings>,
)
{
    let Ok(button_type) = buttons.get(activate.entity) else {
        return;
    };
    match button_type {
        ButtonType::DarkBackground => *background_color = BackgroundColor::dark(),
        ButtonType::LightBackground => *background_color = BackgroundColor::light(),
        ButtonType::Gizmos => viewer_settings.show_bbox = !viewer_settings.show_bbox,
        ButtonType::Grid => viewer_settings.show_grid = !viewer_settings.show_grid,
        ButtonType::ViewMode => {
            viewer_settings.view_mode = match viewer_settings.view_mode {
                ViewMode::D2 => ViewMode::D3,
                ViewMode::D3 => ViewMode::D2,
            };
        }
    }
}

fn setup_ui(cmds: &mut Commands, asset_server: &AssetServer)
{
    let font_handle: Handle<Font> = asset_server.load(DEFAULT_FONT);

    let text_font = TextFont {
        font: font_handle.clone().into(),
        font_size: FontSize::Px(14.0),
        ..default()
    };
    let text_color = TextColor(Color::srgba(0.8, 0.8, 0.8, 0.6));

    let text_font_small = TextFont {
        font: font_handle.clone().into(),
        font_size: FontSize::Px(10.0),
        ..default()
    };
    let text_color_small = TextColor(Color::srgba(0.8, 0.8, 0.8, 1.0));

    let empty_state_font = TextFont {
        font: font_handle.clone().into(),
        font_size: FontSize::Px(16.0),
        ..default()
    };
    let empty_state_color = TextColor(Color::srgba(0.6, 0.6, 0.6, 0.8));

    let error_state_font = TextFont {
        font: font_handle.clone().into(),
        font_size: FontSize::Px(14.0),
        ..default()
    };
    let error_state_color = TextColor(Color::srgba(1.0, 0.3, 0.3, 0.9));

    cmds.spawn((
        Text::new("Particles: 0"),
        text_font.clone(),
        text_color,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(10.0),
            top: Val::Px(10.0),
            ..default()
        },
        UiText::ParticleCount,
    ));

    cmds.spawn((
        Text::new("BBox: 0x0"),
        text_font.clone(),
        text_color,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(10.0),
            top: Val::Px(30.0),
            ..default()
        },
        UiText::Bbox,
    ));

    cmds.spawn((
        Text::new("Spawner: Rate | Total: 0"),
        text_font.clone(),
        text_color,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(10.0),
            top: Val::Px(50.0),
            ..default()
        },
        UiText::SpawnerInfo,
    ));

    cmds.spawn((
        Text::new("Time: 0.0s | Sin(time): 0.000"),
        text_font.clone(),
        text_color,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(10.0),
            top: Val::Px(70.0),
            ..default()
        },
        UiText::TimingInfo,
    ));

    cmds.spawn((
        Text::new("FPS: --"),
        text_font.clone(),
        text_color,
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(10.0),
            top: Val::Px(10.0),
            ..default()
        },
        UiText::Fps,
    ));

    cmds.spawn((
        Text::new("Controls:"),
        text_font_small,
        text_color_small,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(10.0),
            bottom: Val::Px(10.0),
            ..default()
        },
        UiText::Controls,
    ));

    cmds.spawn((
        Text::new("No effect loaded"),
        empty_state_font,
        empty_state_color,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(20.0),
            right: Val::Px(20.0),
            top: Val::Px(20.0),
            bottom: Val::Px(20.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        UiText::EmptyState,
    ));

    cmds.spawn((
        Text::new(""),
        error_state_font,
        error_state_color,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(20.0),
            right: Val::Px(20.0),
            top: Val::Px(20.0),
            bottom: Val::Px(20.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        UiText::ErrorState,
    ));

    let buttons = [
        (
            "Gray",
            80.0,
            Color::srgb_u8(54, 57, 64),
            ButtonType::LightBackground,
            false,
        ),
        (
            "Dark",
            10.0,
            Color::srgb_u8(50, 50, 50),
            ButtonType::DarkBackground,
            false,
        ),
        (
            "Gizmos",
            150.0,
            Color::srgb_u8(60, 60, 60),
            ButtonType::Gizmos,
            false,
        ),
        (
            "Grid",
            220.0,
            Color::srgb_u8(60, 60, 60),
            ButtonType::Grid,
            false,
        ),
        (
            "2D",
            290.0,
            Color::srgb_u8(56, 74, 110),
            ButtonType::ViewMode,
            true,
        ),
    ];

    for (label, right, bg_color, button_type, is_mode_btn) in buttons {
        let entity = cmds
            .spawn((
                UiButton,
                Hovered::default(),
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Px(60.0),
                    height: Val::Px(25.0),
                    right: Val::Px(right),
                    bottom: Val::Px(10.0),
                    border: UiRect::all(Val::Px(1.0)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                UiBackgroundColor(bg_color),
                BorderColor::all(Color::srgb_u8(100, 100, 100)),
                button_type,
                observe(on_button_activate),
            ))
            .id();
        let text_entity = cmds
            .spawn((
                Text::new(label),
                TextFont {
                    font: font_handle.clone().into(),
                    font_size: FontSize::Px(14.0),
                    ..default()
                },
                TextColor(Color::WHITE),
                ChildOf(entity),
            ))
            .id();
        if is_mode_btn {
            cmds.entity(text_entity).insert(ViewModeButtonText);
        }
    }
}

fn setup_grid(
    cmds: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ColorMaterial>,
    asset_server: &AssetServer,
)
{
    let grid_material = materials.add(ColorMaterial::from(Color::srgba(0.3, 0.3, 0.3, 0.2)));
    let sub_grid_material = materials.add(ColorMaterial::from(Color::srgba(0.2, 0.2, 0.2, 0.15)));
    let line_mesh = meshes.add(Rectangle::new(0.5, 2000.0));
    let line_mesh_h = meshes.add(Rectangle::new(2000.0, 0.5));
    let sub_line_mesh = meshes.add(Rectangle::new(0.25, 2000.0));
    let sub_line_mesh_h = meshes.add(Rectangle::new(2000.0, 0.25));
    let grid_size = 32.0;
    let subdivisions = 4;
    let small_grid_size = grid_size / subdivisions as f32;
    let range = 1024.0;
    let mut x = -range;
    while x <= range {
        cmds.spawn((
            Mesh2d(line_mesh.clone()),
            MeshMaterial2d(grid_material.clone()),
            Transform::from_xyz(x, 0.0, -1.0),
            Visibility::Hidden,
            GridLine,
        ));
        x += grid_size;
    }
    let mut y = -range;
    while y <= range {
        cmds.spawn((
            Mesh2d(line_mesh_h.clone()),
            MeshMaterial2d(grid_material.clone()),
            Transform::from_xyz(0.0, y, -1.0),
            Visibility::Hidden,
            GridLine,
        ));
        y += grid_size;
    }
    let mut x = -range;
    while x <= range {
        if (x / grid_size).fract().abs() > 0.01 {
            cmds.spawn((
                Mesh2d(sub_line_mesh.clone()),
                MeshMaterial2d(sub_grid_material.clone()),
                Transform::from_xyz(x, 0.0, -1.0),
                Visibility::Hidden,
                GridLine,
            ));
        }
        x += small_grid_size;
    }
    let mut y = -range;
    while y <= range {
        if (y / grid_size).fract().abs() > 0.01 {
            cmds.spawn((
                Mesh2d(sub_line_mesh_h.clone()),
                MeshMaterial2d(sub_grid_material.clone()),
                Transform::from_xyz(0.0, y, -1.0),
                Visibility::Hidden,
                GridLine,
            ));
        }
        y += small_grid_size;
    }
    let label_font = TextFont {
        font: asset_server.load(DEFAULT_FONT).into(),
        font_size: FontSize::Px(gizmo_constants::GRID_LABEL_FONT_SIZE),
        ..default()
    };
    let label_color = TextColor(Color::srgba(
        gizmo_constants::GRID_LABEL_COLOR.0,
        gizmo_constants::GRID_LABEL_COLOR.1,
        gizmo_constants::GRID_LABEL_COLOR.2,
        gizmo_constants::GRID_LABEL_COLOR.3,
    ));
    let mut label_x = -range;
    while label_x <= range {
        let mut label_y = -range;
        while label_y <= range {
            let label_text = format!("({:.0},{:.0})", label_x, label_y);
            let label_xyz = Vec3::new(
                label_x + gizmo_constants::GRID_LABEL_OFFSET_X,
                label_y + gizmo_constants::GRID_LABEL_OFFSET_Y,
                0.0,
            );
            cmds.spawn((
                Text2d::new(label_text),
                label_font.clone(),
                label_color,
                TextLayout::justify(Justify::Center),
                Transform {
                    translation: label_xyz,
                    scale: Vec3::splat(gizmo_constants::GRID_LABEL_SCALE),
                    ..default()
                },
                Visibility::Hidden,
                GridLabel,
            ));
            label_y += grid_size;
        }
        label_x += grid_size;
    }
}

#[derive(Resource)]
pub struct CameraController
{
    pub position:     Vec2,
    pub zoom:         f32,
    pub min_zoom:     f32,
    pub max_zoom:     f32,
    pub yaw:          f32,
    pub pitch:        f32,
    pub distance:     f32,
    pub orbit_target: Vec3,
    pub auto_orbit:   bool,
}

impl CameraController
{
    pub fn orbit_offset(&self) -> Vec3
    {
        Vec3::new(
            self.pitch.cos() * self.yaw.sin(),
            self.pitch.sin(),
            self.pitch.cos() * self.yaw.cos(),
        ) * self.distance
    }
}

impl Default for CameraController
{
    fn default() -> Self
    {
        Self {
            position:     Vec2::ZERO,
            zoom:         0.8,
            min_zoom:     0.1,
            max_zoom:     10.0,
            yaw:          0.65,
            pitch:        0.42,
            distance:     52.0,
            orbit_target: Vec3::new(0.0, 5.0, 0.0),
            auto_orbit:   false,
        }
    }
}

/// Settings for the particle editor viewer
#[derive(Resource)]
pub struct ViewerSettings
{
    // Active camera view mode
    pub view_mode: ViewMode,

    // Visual elements
    pub show_grid:         bool,
    pub show_bbox:         bool,
    pub grid_size:         f32,
    pub grid_subdivisions: u32,

    // Stats display toggle
    pub show_stats: bool,

    // Stats layout
    pub stats_panel_width: f32,
    pub compact_stats:     bool,
}

impl Default for ViewerSettings
{
    fn default() -> Self
    {
        Self {
            view_mode:         ViewMode::D2,
            show_grid:         false,
            show_bbox:         true,
            grid_size:         32.0,
            grid_subdivisions: 4,
            show_stats:        true,
            stats_panel_width: 250.0,
            compact_stats:     false,
        }
    }
}

// Statistics about the particle effect being displayed
#[derive(Resource)]
pub struct ParticleStats
{
    // Basic particle info
    pub particle_count: u32,
    pub bbox_size:      Vec2,

    // Spawner information
    pub total_spawned: u32,    // Total particles spawned since start
    pub spawner_type:  String, // "Once", "Rate", "Burst", etc.

    // Effect timing
    pub effect_age:         f32, // How long effect has been running (seconds)
    pub estimated_lifetime: f32, // Estimated particle lifetime (seconds)

    // Update timing
    pub last_update_time: f64, // When stats were last updated
}

impl Default for ParticleStats
{
    fn default() -> Self
    {
        Self {
            particle_count:     0,
            bbox_size:          Vec2::new(32.0, 32.0),
            total_spawned:      0,
            spawner_type:       String::from("Unknown"),
            effect_age:         0.0,
            estimated_lifetime: 5.0,
            last_update_time:   0.0,
        }
    }
}

/// Component marker for grid coordinate labels
#[derive(Component)]
pub struct GridLabel;

/// State for tracking bbox rendering to avoid recreation every frame
#[derive(Default)]
pub struct BboxState
{
    material: Option<Handle<ColorMaterial>>,
    meshes:   Option<BboxMeshes>,
}

/// Cached meshes for bbox rendering
struct BboxMeshes
{
    top:    Handle<Mesh>,
    bottom: Handle<Mesh>,
    left:   Handle<Mesh>,
    right:  Handle<Mesh>,
}

/// Creates a line mesh between two 2D points
pub fn create_line_mesh(start: Vec2, end: Vec2) -> Mesh
{
    let mut mesh = Mesh::new(PrimitiveTopology::LineList, RenderAssetUsages::default());
    let vertices = vec![[start.x, start.y, 0.0], [end.x, end.y, 0.0]];
    let indices = vec![0u32, 1u32];
    let uvs = vec![[0.0, 0.0], [1.0, 0.0]];
    let normals = vec![[0.0, 0.0, 1.0], [0.0, 0.0, 1.0]];
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vertices);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_indices(Indices::U32(indices));
    mesh
}

/// System that manages visual bounding box rendering
pub fn sys_update_grid_gizmos(
    mut cmds: Commands,
    viewer_settings: Res<ViewerSettings>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    visual_bbox_query: Query<Entity, With<VisualBbox>>,
    mut bbox_state: Local<BboxState>,
)
{
    if viewer_settings.view_mode == ViewMode::D2 && viewer_settings.show_bbox {
        if visual_bbox_query.is_empty() {
            if bbox_state.material.is_none() {
                let line_color = Color::srgba(
                    gizmo_constants::BBOX_COLOR.0,
                    gizmo_constants::BBOX_COLOR.1,
                    gizmo_constants::BBOX_COLOR.2,
                    gizmo_constants::BBOX_COLOR.3,
                );
                bbox_state.material = Some(materials.add(ColorMaterial::from(line_color)));
            }

            if bbox_state.meshes.is_none() {
                let half_size = gizmo_constants::BBOX_HALF_SIZE;

                let top_mesh = create_line_mesh(
                    Vec2::new(-half_size, half_size),
                    Vec2::new(half_size, half_size),
                );
                let bottom_mesh = create_line_mesh(
                    Vec2::new(-half_size, -half_size),
                    Vec2::new(half_size, -half_size),
                );
                let left_mesh = create_line_mesh(
                    Vec2::new(-half_size, -half_size),
                    Vec2::new(-half_size, half_size),
                );
                let right_mesh = create_line_mesh(
                    Vec2::new(half_size, -half_size),
                    Vec2::new(half_size, half_size),
                );

                let bbox_meshes = BboxMeshes {
                    top:    meshes.add(top_mesh),
                    bottom: meshes.add(bottom_mesh),
                    left:   meshes.add(left_mesh),
                    right:  meshes.add(right_mesh),
                };
                bbox_state.meshes = Some(bbox_meshes);
            }

            let Some(material) = bbox_state.material.as_ref() else {
                return;
            };
            let Some(bbox_meshes) = bbox_state.meshes.as_ref() else {
                return;
            };
            let parent = cmds
                .spawn((
                    Transform::from_xyz(0.0, 0.0, gizmo_constants::BBOX_Z_ORDER),
                    Visibility::default(),
                    VisualBbox {
                        min: Vec3::new(
                            -gizmo_constants::BBOX_HALF_SIZE,
                            -gizmo_constants::BBOX_HALF_SIZE,
                            0.0,
                        ),
                        max: Vec3::new(
                            gizmo_constants::BBOX_HALF_SIZE,
                            gizmo_constants::BBOX_HALF_SIZE,
                            0.0,
                        ),
                    },
                ))
                .id();

            for mesh_handle in [
                bbox_meshes.top.clone(),
                bbox_meshes.bottom.clone(),
                bbox_meshes.left.clone(),
                bbox_meshes.right.clone(),
            ] {
                cmds.spawn((
                    Mesh2d(mesh_handle),
                    MeshMaterial2d(material.clone()),
                    ChildOf(parent),
                ));
            }
        }
    } else if !visual_bbox_query.is_empty() {
        for entity in visual_bbox_query.iter() {
            cmds.entity(entity).despawn();
        }
    }
}

/// System to update background color based on UI button interactions
pub fn sys_update_background(
    mut camera_query: Query<&mut Camera, With<ViewerWorldCamera>>,
    background_color: Res<BackgroundColor>,
)
{
    for mut camera in camera_query.iter_mut() {
        camera.clear_color = ClearColorConfig::Custom(background_color.color);
    }
}

/// System to handle button hover effects
pub fn sys_button_hover_effects(
    mut button_query: Query<
        (&Hovered, Has<Pressed>, &mut UiBackgroundColor, &ButtonType),
        With<UiButton>,
    >,
)
{
    for (hovered, pressed, mut background_color, button_type) in button_query.iter_mut() {
        background_color.0 = match (pressed, hovered.get()) {
            (true, _) => match button_type {
                ButtonType::DarkBackground => Color::srgb_u8(40, 40, 40),
                ButtonType::LightBackground => Color::srgb_u8(44, 47, 54),
                ButtonType::Gizmos | ButtonType::Grid => Color::srgb_u8(50, 50, 50),
                ButtonType::ViewMode => Color::srgb_u8(44, 60, 92),
            },
            (false, true) => match button_type {
                ButtonType::DarkBackground => Color::srgb_u8(70, 70, 70),
                ButtonType::LightBackground => Color::srgb_u8(74, 77, 84),
                ButtonType::Gizmos | ButtonType::Grid => Color::srgb_u8(80, 80, 80),
                ButtonType::ViewMode => Color::srgb_u8(72, 94, 138),
            },
            (false, false) => match button_type {
                ButtonType::DarkBackground => Color::srgb_u8(50, 50, 50),
                ButtonType::LightBackground => Color::srgb_u8(54, 57, 64),
                ButtonType::Gizmos | ButtonType::Grid => Color::srgb_u8(60, 60, 60),
                ButtonType::ViewMode => Color::srgb_u8(56, 74, 110),
            },
        };
    }
}

/// Constants for gizmo rendering
pub mod gizmo_constants
{
    pub const BBOX_SIZE: f32 = 32.0;
    pub const BBOX_HALF_SIZE: f32 = BBOX_SIZE / 2.0;
    pub const BBOX_COLOR: (f32, f32, f32, f32) = (0.0, 1.0, 0.3, 0.35);
    pub const BBOX_Z_ORDER: f32 = 1.0;

    pub const GRID_LABEL_FONT_SIZE: f32 = 15.0;
    pub const GRID_LABEL_SCALE: f32 = 0.13;
    pub const GRID_LABEL_COLOR: (f32, f32, f32, f32) = (0.6, 0.6, 0.6, 0.12);
    pub const GRID_LABEL_OFFSET_X: f32 = 7.0;
    pub const GRID_LABEL_OFFSET_Y: f32 = 2.5;
    pub const MAX_GRID_SIZE_FOR_LABELS: f32 = 200.0;
}

/// Background color for the viewer
#[derive(Resource)]
pub struct BackgroundColor
{
    pub color: Color,
}

impl Default for BackgroundColor
{
    fn default() -> Self
    {
        Self {
            color: Color::srgb_u8(4, 4, 10),
        }
    }
}

impl BackgroundColor
{
    pub fn dark() -> Self
    {
        Self {
            color: Color::srgb_u8(4, 4, 10),
        }
    }

    pub fn light() -> Self
    {
        Self {
            color: Color::srgb_u8(54, 57, 64),
        }
    }
}

/// System to render 2D/3D force field and 3D floor grid gizmos
pub fn sys_render_force_field_gizmos(
    viewer_settings: Res<ViewerSettings>,
    force_field_query: Query<&ForceFieldSource>,
    mut gizmos: Gizmos,
)
{
    match viewer_settings.view_mode {
        ViewMode::D2 => {
            if !viewer_settings.show_bbox {
                return;
            }
            for force_field in force_field_query.iter() {
                let isometry = Isometry2d::from_translation(force_field.origin.truncate());
                let outer_radius = force_field.radius + force_field.influence_dist;
                if outer_radius > 0.0 {
                    gizmos.circle_2d(isometry, outer_radius, Color::srgba(0.8, 0.4, 1.0, 0.07));
                }

                if force_field.radius > 0.0 {
                    gizmos.circle_2d(
                        isometry,
                        force_field.radius,
                        Color::srgba(0.6, 0.2, 0.8, 0.07),
                    );
                }
            }
        }
        ViewMode::D3 => {
            if viewer_settings.show_bbox || viewer_settings.show_grid {
                let floor_iso = Isometry3d::from_rotation(Quat::from_rotation_x(FRAC_PI_2));
                gizmos
                    .grid(
                        floor_iso,
                        UVec2::splat(20),
                        Vec2::splat(4.0),
                        Color::srgba(0.45, 0.5, 0.58, 0.24),
                    )
                    .outer_edges();
                gizmos.line(
                    Vec3::new(-40.0, 0.02, 0.0),
                    Vec3::new(40.0, 0.02, 0.0),
                    Color::srgba(0.85, 0.25, 0.25, 0.45),
                );
                gizmos.line(
                    Vec3::new(0.0, 0.02, -40.0),
                    Vec3::new(0.0, 0.02, 40.0),
                    Color::srgba(0.25, 0.45, 0.9, 0.45),
                );
                gizmos.line(
                    Vec3::ZERO,
                    Vec3::new(0.0, 12.0, 0.0),
                    Color::srgba(0.25, 0.85, 0.35, 0.45),
                );
            }
            if !viewer_settings.show_bbox {
                return;
            }
            for force_field in force_field_query.iter() {
                let isometry = Isometry3d::from_translation(force_field.origin);
                let outer_radius = force_field.radius + force_field.influence_dist;
                if outer_radius > 0.0 {
                    gizmos.sphere(isometry, outer_radius, Color::srgba(0.8, 0.4, 1.0, 0.14));
                }
                if force_field.radius > 0.0 {
                    gizmos.sphere(
                        isometry,
                        force_field.radius,
                        Color::srgba(0.6, 0.2, 0.8, 0.18),
                    );
                }
            }
        }
    }
}
