//! A single replaceable draft. Neither the sampler nor the pin reads the
//! currently running world, which may still be visible behind the editor.
use super::{Btn, Creation, InputFocus, TEXT_MAIN};
use crate::{planet::atlas, terrain::Region};
use bevy::{
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on, poll_once},
};

#[derive(Component)]
pub(super) struct Map;
#[derive(Component)]
pub(super) struct Start;
#[derive(Component)]
pub(super) struct Summary;

pub(super) fn spawn(left: &mut ChildSpawnerCommands) {
    left.spawn((
        Button,
        Btn::OpenAtlas,
        // Keep the sheet's decorative grain behind the water and the pin.
        ZIndex(1),
        Node {
            width: Val::Percent(100.),
            aspect_ratio: Some(2.),
            flex_shrink: 0.,
            overflow: Overflow::clip(),
            ..default()
        },
        BorderRadius::all(Val::Px(4.)),
        BackgroundColor(Color::srgb(0.035, 0.11, 0.18)),
    ))
    .with_children(|frame| {
        frame
            .spawn((
                Map,
                ImageNode::default(),
                Visibility::Hidden,
                Node {
                    width: Val::Percent(100.),
                    height: Val::Percent(100.),
                    ..default()
                },
            ))
            .with_children(|map| {
                map.spawn((
                    Start,
                    atlas::pin_style(9.),
                    BorderRadius::MAX,
                    BorderColor(Color::WHITE),
                    BackgroundColor(Color::srgb(0.93, 0.22, 0.09)),
                ));
            });
    });
    left.spawn((
        Summary,
        Text::new("Memetakan dunia..."),
        TextFont {
            font_size: 11.5,
            ..default()
        },
        TEXT_MAIN,
    ));
}

#[derive(Default)]
pub(super) struct Draft {
    requested: Option<u64>,
    ready: Option<u64>,
    changed_at: f64,
    worker: Option<(u64, Task<atlas::Preview>)>,
}

pub(super) fn sync(
    creation: Res<Creation>,
    mut draft: Local<Draft>,
    time: Res<Time>,
    images: Option<ResMut<Assets<Image>>>,
    mut map: Query<(&mut ImageNode, &mut Visibility), With<Map>>,
    mut start: Query<&mut Node, With<Start>>,
    mut summary: Query<&mut Text, With<Summary>>,
) {
    if !creation.open {
        return;
    }
    let Some(mut images) = images else { return };
    let seed = creation.world();
    if draft.requested == Some(seed) && draft.ready == Some(seed) {
        return;
    }
    let (Ok((mut image, mut vis)), Ok(mut pin), Ok(mut label)) =
        (map.single_mut(), start.single_mut(), summary.single_mut())
    else {
        return;
    };
    if draft.requested != Some(seed) {
        draft.requested = Some(seed);
        draft.changed_at = time.elapsed_secs_f64();
        draft.ready = None;
        *vis = Visibility::Hidden;
        label.0.clear();
        label.0.push_str("Memetakan dunia...");
    }
    // Coalesce key repeats and finish at most one job before starting the
    // latest request. Dropping an already running CPU task cannot stop it.
    if let Some((key, task)) = draft.worker.as_mut() {
        let Some(result) = block_on(poll_once(task)) else {
            return;
        };
        let current = *key == seed;
        draft.worker = None;
        if current {
            let (x, y) = atlas::spot(Region(seed), IVec2::ZERO);
            pin.left = Val::Percent(100. * x);
            pin.top = Val::Percent(100. * y);
            image.image = images.add(result.image);
            *vis = Visibility::Inherited;
            label.0 = atlas::starting_climate(result.climate);
            draft.ready = Some(seed);
            return;
        }
    }
    if creation.focus == InputFocus::Seed && time.elapsed_secs_f64() - draft.changed_at < 0.25 {
        return;
    }
    draft.worker = Some((
        seed,
        AsyncComputeTaskPool::get().spawn(async move { atlas::preview(seed, 344) }),
    ));
}
