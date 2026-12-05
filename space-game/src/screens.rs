//! Menu, gameplay, and game-over state transitions.

use bevy::prelude::*;

/// Top-level state controlling which screens and gameplay systems are active.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, States)]
pub(crate) enum GameState {
    /// Title screen before a run begins.
    #[default]
    StartMenu,
    /// Active game simulation.
    Playing,
    /// Defeat screen after the player's health reaches zero.
    GameOver,
}

/// Root marker used to remove screen UI when changing states.
#[derive(Component)]
pub(crate) struct ScreenRoot;

/// Creates a full-screen menu with a subtitle and controls.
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

/// Displays the title screen and gameplay controls.
pub(crate) fn show_start_screen(commands: Commands) {
    spawn_screen(
        commands,
        "Ready for launch?",
        "Press Enter to start | W/S thrust | A/D turn | Mouse aim | F fire",
    );
}

/// Displays the game-over screen and restart instructions.
pub(crate) fn show_end_screen(commands: Commands) {
    spawn_screen(
        commands,
        "Game Over",
        "Press R to restart or Enter for the title",
    );
}

/// Removes all menu UI entities.
pub(crate) fn clear_screen(mut commands: Commands, screens: Query<Entity, With<ScreenRoot>>) {
    for entity in &screens {
        commands.entity(entity).despawn();
    }
}

/// Starts a new run when Enter is pressed on the title screen.
pub(crate) fn start_screen_input(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut next_state: ResMut<NextState<GameState>>,
) {
    if keyboard_input.just_pressed(KeyCode::Enter) {
        next_state.set(GameState::Playing);
    }
}

/// Restarts or returns to the title screen after defeat.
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
