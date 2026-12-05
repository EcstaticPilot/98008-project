//! Menu, gameplay, and game-over state transitions.

use bevy::{picking::hover::Hovered, prelude::*, ui::Pressed, ui_widgets::Button as UiButton};

use crate::components::{PlayerWeaponSelection, WeaponChoice};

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

#[derive(Component)]
pub(crate) struct WeaponSelectionButton(WeaponChoice);

#[derive(Component)]
pub(crate) struct SelectedWeaponText;

/// Creates a full-screen menu with a subtitle and controls.
fn spawn_screen(
    mut commands: Commands,
    subtitle: &'static str,
    instructions: &'static str,
    weapon_choice: Option<WeaponChoice>,
) {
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
            if let Some(selected_weapon) = weapon_choice {
                screen.spawn((
                    Text::new("Choose your weapon (click or press 1 / 2)"),
                    TextFont {
                        font_size: FontSize::Px(20.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.72, 0.78, 0.86)),
                ));
                screen
                    .spawn((Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: px(16),
                        ..default()
                    },))
                    .with_children(|choices| {
                        for choice in [WeaponChoice::Laser, WeaponChoice::Missile] {
                            choices
                                .spawn((
                                    UiButton,
                                    Hovered::default(),
                                    WeaponSelectionButton(choice),
                                    Node {
                                        width: px(180),
                                        height: px(54),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        border_radius: BorderRadius::MAX,
                                        ..default()
                                    },
                                    BackgroundColor(weapon_choice_color(
                                        choice,
                                        selected_weapon,
                                        false,
                                        false,
                                    )),
                                ))
                                .with_children(|button| {
                                    button.spawn((
                                        Text::new(choice.label()),
                                        TextFont {
                                            font_size: FontSize::Px(24.0),
                                            ..default()
                                        },
                                        TextColor(Color::WHITE),
                                    ));
                                });
                        }
                    });
                screen.spawn((
                    Text::new(format!("Selected weapon: {}", selected_weapon.label())),
                    TextFont {
                        font_size: FontSize::Px(18.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.65, 1.0, 0.7)),
                    SelectedWeaponText,
                ));
            }
        });
}

/// Displays the title screen and gameplay controls.
pub(crate) fn show_start_screen(commands: Commands, selection: Res<PlayerWeaponSelection>) {
    spawn_screen(
        commands,
        "Ready for launch?",
        "Press Enter to start | W/S thrust | A/D turn | Mouse aim | F fire",
        Some(selection.0),
    );
}

/// Displays the game-over screen and restart instructions.
pub(crate) fn show_end_screen(commands: Commands) {
    spawn_screen(
        commands,
        "Game Over",
        "Press R to restart or Enter for the title",
        None,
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

/// Handles weapon selection from title-screen buttons or number keys.
pub(crate) fn weapon_selection_input(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut selection: ResMut<PlayerWeaponSelection>,
    mut buttons: Query<(
        &WeaponSelectionButton,
        Has<Pressed>,
        &Hovered,
        &mut BackgroundColor,
    )>,
    mut selected_text: Single<&mut Text, With<SelectedWeaponText>>,
) {
    if keyboard_input.just_pressed(KeyCode::Digit1) {
        selection.0 = WeaponChoice::Laser;
    } else if keyboard_input.just_pressed(KeyCode::Digit2) {
        selection.0 = WeaponChoice::Missile;
    }

    for (button, pressed, _, _) in &mut buttons {
        if pressed {
            selection.0 = button.0;
        }
    }

    for (button, pressed, hovered, mut background) in &mut buttons {
        background.0 = weapon_choice_color(button.0, selection.0, pressed, hovered.get());
    }

    let text = format!("Selected weapon: {}", selection.0.label());
    if selected_text.0 != text {
        selected_text.0 = text;
    }
}

fn weapon_choice_color(
    choice: WeaponChoice,
    selected: WeaponChoice,
    pressed: bool,
    hovered: bool,
) -> Color {
    if choice == selected {
        Color::srgb(0.15, 0.48, 0.28)
    } else if pressed || hovered {
        Color::srgb(0.12, 0.22, 0.32)
    } else {
        Color::srgb(0.07, 0.1, 0.16)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_screen_weapon_button_updates_the_selected_loadout() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>();
        app.init_resource::<PlayerWeaponSelection>();
        app.add_systems(Update, weapon_selection_input);
        let label = app
            .world_mut()
            .spawn((Text::new("Selected weapon: Laser"), SelectedWeaponText))
            .id();
        app.world_mut().spawn((
            UiButton,
            Pressed,
            Hovered::default(),
            WeaponSelectionButton(WeaponChoice::Missile),
            Node::default(),
            BackgroundColor(Color::WHITE),
        ));

        app.update();

        assert_eq!(
            app.world().resource::<PlayerWeaponSelection>().0,
            WeaponChoice::Missile
        );
        assert_eq!(
            app.world().get::<Text>(label).unwrap().0,
            "Selected weapon: Missile"
        );
    }

    #[test]
    fn number_keys_select_title_screen_loadout() {
        let mut app = App::new();
        app.init_resource::<ButtonInput<KeyCode>>();
        app.init_resource::<PlayerWeaponSelection>();
        app.add_systems(Update, weapon_selection_input);
        app.world_mut()
            .spawn((Text::new("Selected weapon: Laser"), SelectedWeaponText));
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Digit2);

        app.update();

        assert_eq!(
            app.world().resource::<PlayerWeaponSelection>().0,
            WeaponChoice::Missile
        );
    }
}
