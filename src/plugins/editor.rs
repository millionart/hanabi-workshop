//! Wires the editor systems and creates the initial demo document.

use bevy::{camera::visibility::RenderLayers, prelude::*};
use bevy::ecs::schedule::ScheduleLabel;
use bevy_egui::{EguiGlobalSettings, EguiSchedule};

#[derive(Component, ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct WorkshopCamera;

#[derive(Resource)]
pub(crate) struct Hosted;

use crate::{
    app_commands::AppCommandPlugin,
    document::{
        ActiveDocument, DocumentRoot, DocumentViewports, RenderLayerPool, ViewportSizeRequests,
    },
    edits::{EditPlugin, EditSystems},
    playback::PlaybackPlugin,
    plugins::{
        reconcile::{TexturePlaceholder, ViewportGridAssets, reconcile_documents},
        viewport_resize::apply_viewport_resizes,
    },
    ui::draw_editor_ui,
};

pub struct EditorPlugin;

impl Plugin for EditorPlugin {
    fn build(&self, app: &mut App) {
        let recents = if app.world().contains_resource::<Hosted>() {
            crate::effect_library::RecentFiles { session_only: true, ..default() }
        } else {
            crate::effect_library::load_recent_files()
        };
        app.init_resource::<ActiveDocument>()
            .init_resource::<RenderLayerPool>()
            .init_resource::<DocumentViewports>()
            .init_resource::<ViewportSizeRequests>()
            .init_resource::<crate::ui::DocumentDock>()
            .init_resource::<TexturePlaceholder>()
            .init_resource::<ViewportGridAssets>()
            .insert_resource(recents)
            .insert_resource(crate::effect_library::ExampleLibrary(
                crate::effect_library::discover_examples(),
            ))
            .add_plugins(EditPlugin)
            .add_plugins(AppCommandPlugin)
            .add_plugins(crate::confirm::ConfirmPlugin)
            .add_plugins(PlaybackPlugin)
            .add_plugins(crate::proxy::ProxyPlugin)
            .add_plugins(crate::plugins::shader_errors::ShaderErrorPlugin)
            .add_plugins(crate::modifier_registry::ModifierRegistryPlugin)
            .add_plugins(crate::plugins::modifier_gizmos::ModifierGizmoPlugin)
            .add_plugins(hanabi_effect_graph::EffectGraphPlugin)
            .add_plugins(crate::plugins::camera_control::CameraControlPlugin)
            .add_plugins(crate::thumbnail::ThumbnailPlugin)
            .add_plugins(crate::texture_preview::TexturePreviewPlugin)
            .add_plugins(crate::asset_library::TextureLibraryPlugin)
            .add_systems(
                Startup,
                (configure_egui, setup_primary_camera, create_document_root).chain(),
            )
            .add_systems(Startup, crate::ui::icons::install_fonts.after(setup_primary_camera))
            .add_systems(
                Update,
                (
                    reconcile_documents.after(EditSystems),
                    apply_viewport_resizes.after(reconcile_documents),
                    (crate::ui::handle_history_shortcuts, crate::ui::handle_file_shortcuts)
                        .run_if(workshop_has_input),
                ),
            )
            .add_systems(WorkshopCamera, draw_editor_ui.run_if(|camera: Single<&Camera, With<WorkshopCamera>>| camera.is_active));
    }
}

fn configure_egui(mut egui_global_settings: ResMut<EguiGlobalSettings>) {
    egui_global_settings.auto_create_primary_context = false;
}

fn setup_primary_camera(mut commands: Commands, hosted: Option<Res<Hosted>>) {
    commands.spawn((
        WorkshopCamera,
        EguiSchedule::new(WorkshopCamera),
        Camera2d,
        Camera {
            is_active: hosted.is_none(),
            order: if hosted.is_some() { 110 } else { 0 },
            clear_color: ClearColorConfig::None,
            ..default()
        },
        RenderLayers::none(),
    ));
}

fn create_document_root(mut commands: Commands, _hosted: Option<Res<Hosted>>) {
    let mut root = commands
        .spawn((
            Name::new("DocumentRoot"),
            Transform::default(),
            Visibility::default(),
        ));
    #[cfg(feature = "jackdaw")]
    if _hosted.is_some() {
        root.insert(jackdaw_extension::EditorEntity);
    }
    let id = root.id();
    commands.insert_resource(DocumentRoot(id));
}

fn workshop_has_input(
    hosted: Option<Res<Hosted>>,
    camera: Single<&Camera, With<WorkshopCamera>>,
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
) -> bool {
    hosted.is_none() || (camera.is_active && window.physical_cursor_position().is_some_and(|point| {
        camera.physical_viewport_rect().is_some_and(|rect| rect.as_rect().contains(point))
    }))
}
