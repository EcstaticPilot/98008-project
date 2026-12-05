use bevy::prelude::*;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, States)]
pub(crate) enum GameState {
    #[default]
    StartMenu,
    Playing,
    GameOver,
}

#[derive(Component)]
pub(crate) struct ScreenRoot;

fn spawn_screen(mut commands: Commands, subtitle: &'static str, instructions: &'static str) {
    commands
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: px(18),
                ..default()
            },
            BackgroundColor(Color::srgb(0.015, 0.02, 0.05)),
            ScreenRoot,
        ))
        .with_children(|screen| {
            screen.spawn((
                Text::new("space game"),
                TextFont {
                    font_size: FontSize::Px(72.0),
                    ..default()
                },
                TextColor(Color::srgb(0.65, 0.88, 1.0)),
            ));
            screen.spawn((
                Text::new(subtitle),
                TextFont {
                    font_size: FontSize::Px(32.0),
                    ..default()
                },
                TextColor(Color::WHITE),
            ));
            screen.spawn((
                Text::new(instructions),
                TextFont {
                    font_size: FontSize::Px(20.0),
                    ..default()
                },
                TextColor(Color::srgb(0.72, 0.78, 0.86)),
            ));
        });
}

pub(crate) fn show_start_screen(commands: Commands) {
    spawn_screen(
        commands,
        "Ready for launch?",
        "Press Enter to start | W/S thrust | A/D turn | Mouse aim | F fire",
    );
}

pub(crate) fn show_end_screen(commands: Commands) {
    spawn_screen(
        commands,
        "Game Over",
        "Press R to restart or Enter for the title",
    );
}

pub(crate) fn clear_screen(mut commands: Commands, screens: Query<Entity, With<ScreenRoot>>) {
    for entity in &screens {
        commands.entity(entity).despawn();
    }
}

pub(crate) fn start_screen_input(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if keyboard_input.just_pressed(KeyCode::Enter) {
        next_state.set(GameState::Playing);
    }
}

pub(crate) fn end_screen_input(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if keyboard_input.just_pressed(KeyCode::KeyR) {
        next_state.set(GameState::Playing);
    } else if keyboard_input.just_pressed(KeyCode::Enter) {
        next_state.set(GameState::StartMenu);
    }
}
