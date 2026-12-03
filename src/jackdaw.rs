use std::path::PathBuf;

use bevy::{
    camera::Viewport,
    prelude::*,
    ui::{UiGlobalTransform, UiSystems},
    window::PrimaryWindow,
};
use bevy_egui::{EguiContextSettings, EguiPlugin};
use bevy_hanabi::HanabiPlugin;
use jackdaw_editor_core::{inspector::file_card::SelectedFile, project::ProjectRoot};
use jackdaw_extension::prelude::*;

use crate::{
    app_commands::AppCommand,
    plugins::editor::{EditorPlugin, Hosted, WorkshopCamera},
};

const PANEL: &str = "hanabi.workshop";

/// Hosts the Workshop document editor and particle preview in a Jackdaw dock tab.
#[derive(Default)]
pub struct HanabiWorkshopExtension;

impl JackdawExtension for HanabiWorkshopExtension {
    fn id(&self) -> String {
        PANEL.into()
    }
    fn label(&self) -> String {
        "Hanabi Workshop".into()
    }

    fn register(&self, ctx: &mut ExtensionRegistrar<'_>) {
        ctx.register_window(
            WindowDescriptor::new(PANEL)
                .with_name("Hanabi Workshop")
                .with_build(|panel| {
                    panel.spawn((
                        WorkshopPanel,
                        Node {
                            width: percent(100),
                            height: percent(100),
                            ..default()
                        },
                    ));
                }),
        )
        .register_operator::<OpenHanabiEffect>()
        .register_menu_entry::<OpenHanabiEffect>(TopLevelMenu::Tools);
    }

    fn app_plugin(&self) -> Option<Box<dyn Plugin>> {
        Some(Box::new(|app: &mut App| {
            if !app.is_plugin_added::<EguiPlugin>() {
                app.add_plugins(EguiPlugin::default());
            }
            if !app.is_plugin_added::<HanabiPlugin>() {
                app.add_plugins(HanabiPlugin);
            }
            if !app.is_plugin_added::<hanabi_effect_graph::scene_depth::SceneDepthPlugin>() {
                app.add_plugins(hanabi_effect_graph::scene_depth::SceneDepthPlugin);
            }
            app.insert_resource(Hosted)
                .add_plugins(EditorPlugin)
                .add_systems(PostUpdate, fit_panel.after(UiSystems::Layout));
        }))
    }
}

#[derive(Component)]
struct WorkshopPanel;

fn fit_panel(
    panels: Query<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility), With<WorkshopPanel>>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut camera: Single<(&mut Camera, &mut EguiContextSettings), With<WorkshopCamera>>,
) {
    let bounds = panels.iter().find_map(|(node, transform, visible)| {
        if !visible.get() || node.size().min_element() < 1.0 {
            return None;
        }
        let half = node.size() * 0.5;
        let min = (transform.translation - half)
            .round()
            .as_uvec2()
            .min(window.physical_size());
        let max = (transform.translation + half)
            .round()
            .as_uvec2()
            .min(window.physical_size());
        let size = max.saturating_sub(min);
        (size.min_element() > 0).then_some(Viewport {
            physical_position: min,
            physical_size: size,
            ..default()
        })
    });
    camera.0.is_active = bounds.is_some();
    camera.1.capture_pointer_input = bounds.is_some();
    camera.0.viewport = bounds;
}

#[operator(
    id = "hanabi.open",
    label = "Open Hanabi Effect",
    name = "OpenHanabiEffect",
    allows_undo = false,
    params(path(
        String,
        default = "",
        doc = "Effect path relative to the project assets."
    ))
)]
fn open_hanabi_effect(
    params: In<OperatorParameters>,
    project: Option<Res<ProjectRoot>>,
    selection: Query<&SelectedFile>,
    mut commands: Commands,
    mut files: MessageWriter<AppCommand>,
) -> OperatorResult {
    let Some(project) = project else {
        return OperatorResult::Cancelled;
    };
    let root = project.assets_dir();
    let path = params
        .as_str("path")
        .filter(|p| !p.is_empty())
        .map(|p| root.join(p))
        .or_else(|| {
            selection
                .iter()
                .map(|f| &f.path)
                .find(|p| p.extension().is_some_and(|e| e == "hnb"))
                .cloned()
        })
        .or_else(|| {
            rfd::FileDialog::new()
                .set_directory(&root)
                .add_filter("Hanabi effect", &["hnb"])
                .pick_file()
        });
    let Some(path) = path.and_then(|p: PathBuf| p.canonicalize().ok()) else {
        return OperatorResult::Cancelled;
    };
    if !path.is_file() || path.extension().is_none_or(|e| e != "hnb") {
        return OperatorResult::Cancelled;
    }
    files.write(AppCommand::OpenFile(path));
    commands.queue(|world: &mut World| {
        jackdaw_editor_core::open_window_in_default_area_if_absent(world, PANEL)
    });
    OperatorResult::Finished
}

#[cfg(feature = "jdext")]
#[unsafe(no_mangle)]
pub fn jackdaw_extension_ctor() -> Box<dyn JackdawExtension> {
    Box::new(HanabiWorkshopExtension)
}
