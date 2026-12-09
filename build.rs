use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// Milestone 1 C source files from `vendor/ZoidsLegacyDecomp/src` that compile
/// cleanly to native x86_64 with minimal preprocessing. Files with ARM assembly
/// or 64-bit pointer-in-struct/array layout hazards are overridden in `native_shims/`.
const DECOMP_M1_SOURCES: &[&str] = &[
    // Battle
    "battle/add_battle_effect.c",
    "battle/append_battle_action_selection.c",
    "battle/apply_battle_equipment_effects.c",
    "battle/append_random_battle_action.c",
    "battle/build_battle_action_choices.c",
    "battle/calculate_battle_damage.c",
    "battle/calculate_battle_hit_rate.c",
    "battle/build_battle_equipment_stats.c",
    "battle/get_battle_row_distance.c",
    "battle/is_battle_target_in_range.c",
    "battle/apply_battle_derived_stat_effects.c",
    "battle/apply_battle_passive_equipment_effects.c",
    "battle/apply_battle_recovery_effect.c",
    "battle/apply_battle_stat_effects.c",
    "battle/build_battle_action_candidates.c",
    "battle/build_battle_target_preview.c",
    "battle/check_battle_result_and_play_story_scenes.c",
    "battle/choose_random_battle_action.c",
    "battle/clear_battle_rules.c",
    "battle/clear_battle_unit_effects.c",
    "battle/configure_battle_unit_sprites.c",
    "battle/create_battle_unit_sprites.c",
    "battle/start_battle_camera_transition.c",
    "battle/update_battle_unit_sprite_motion.c",
    "battle/combinations/is_battle_combination_formation_valid.c",
    "battle/combinations/is_player_combination_formation_valid.c",
    "battle/combinations/animate_battle_combination_departure.c",
    "battle/combinations/animate_battle_combination_arrival.c",
    "battle/combinations/reset_battle_combination_presentation.c",
    "events/commands/event_combine_battle_zoids.c",
    "events/commands/event_call_scene_function.c",
    "events/scenes/play_battle_background_scroll_scene.c",
    "events/scenes/shake_field_camera_and_decrease_bg1_scroll_y.c",
    "events/scenes/play_rotating_triangle_white_flash_transition.c",
    "events/scenes/play_blitz_tiger_launch_scene.c",
    "events/scenes/play_death_meteor_power_scene.c",
    "events/scenes/play_death_meteor_juno_copy_scene.c",
    "events/scenes/play_death_meteor_defeat_scene.c",
    "events/scenes/play_arcadia_time_space_unit_destruction_scene.c",
    "events/scenes/play_arcadia_time_space_unit_reveal_scene.c",
    "events/scenes/play_zero_panzer_launch_scene.c",
    "events/scenes/run_scene_bg1_distortion_task.c",
    "events/scenes/play_world_map_distortion_scene.c",
    "events/scenes/run_scene_obj_palette_red_pulse_task.c",
    "events/scenes/run_scene_expanding_alpha_pulse_task.c",
    "events/scenes/run_scene_horizontal_streak_emitter_task.c",
    "graphics/update_sprites_and_build_oam.c",
    "graphics/update_bobbing_projected_sprite.c",
    "graphics/update_half_scale_projected_sprite.c",
    "graphics/wave_scroll_callback.c",
    "battle/apply_battle_auxiliary_pilot_effects.c",
    "battle/show_battle_unit_status_viewer.c",
    "battle/get_battle_pilot_display_name.c",
    "battle/deck_commands/append_deck_command_catalog_rows.c",
    "battle/deck_commands/append_selected_deck_command_rows.c",
    "battle/deck_commands/edit_player_deck_commands.c",
    "battle/deck_commands/select_player_battle_deck_command.c",
    "battle/roll_battle_action_outcomes.c",
    "zoids/update_pilot_abilities.c",
    "battle/process_battle_outcome_and_rewards.c",
    "zoids/get_zoid_base_form_id.c",
    "zoids/update_pulse_effects_from_emotion_growth.c",
    "zoids/add_pulse_effect.c",
    "graphics/initialize_zero_schneider_body_sprites.c",
    "graphics/update_zero_schneider_body_sprites.c",
    "graphics/initialize_berserk_fury_body_sprites.c",
    "graphics/update_berserk_fury_body_sprites.c",
    "graphics/initialize_strum_fury_body_sprites.c",
    "graphics/update_strum_fury_body_sprites.c",
    "graphics/initialize_rr_pile_bunker_body_sprites.c",
    "graphics/initialize_cannonry_molga_body_sprites.c",
    "graphics/initialize_blitz_tiger_body_sprites.c",
    "graphics/update_blitz_tiger_body_sprites.c",
    "events/commands/event_set_battle_fuzor_component_models.c",
    "events/commands/event_load_battle_scene_model.c",
    "events/commands/event_load_battle_scene_model_from_player_pilot.c",
    "events/commands/event_create_battle_equipment_sprite.c",
    "events/commands/event_play_battle_equipment_animation.c",
    "events/commands/event_play_battle_mounted_equipment_animation.c",
    "events/commands/event_play_battle_impact_animation.c",
    "events/commands/event_play_battle_model_equipment_impact_animation.c",
    "events/commands/event_request_battle_phalanx_volley.c",
    "events/commands/event_request_battle_speed_lines.c",
    "battle/reset_battle_animation.c",
    "battle/start_battle_scene_animation.c",
    "battle/start_battle_impact_animation.c",
    "battle/start_battle_no_impact_animation.c",
    "battle/start_battle_stationary_no_impact_animation.c",
    "battle/get_battle_animation_result.c",
    "battle/set_battle_animation_camera_mode.c",
    "battle/start_battle_speed_line_background.c",
    "battle/start_battle_shield_impact_animation.c",
    "battle/start_battle_sliding_impact_animation.c",
    "battle/start_battle_equipment_animation.c",
    "battle/reset_battle_animation_resource_allocation.c",
    "battle/reset_zoid_equipment_animation.c",
    "battle/reset_battle_background_shake.c",
    "battle/request_battle_background_shake_stop.c",
    "battle/start_battle_background_shake.c",
    "battle/reset_battle_scanline_window.c",
    "battle/start_battle_scanline_window.c",
    "battle/start_battle_scanline_window_closing.c",
    "battle/is_zoid_equipment_animation_ready.c",
    "battle/no_op_battle_target_selection_icon_update.c",
    "battle/destroy_battle_target_selection_icons.c",
    "battle/start_battle_animation.c",
    "battle/battle_scene_entry.c",
    "battle/battle_scene_equipment_selection.c",
    "battle/battle_scene_target_selection.c",
    "battle/battle_scene_action_commit.c",
    "battle/battle_scene_attack.c",
    "battle/battle_scene_target_reaction.c",
    "battle/battle_scene_combination.c",
    "game/modes/run_battle_scene.c",
    // Battle animation effect callbacks and their helpers.
    "battle/create_battle_animation_sprite.c",
    "battle/play_battle_animation_sound.c",
    "battle/create_battle_angled_projectile_sprite.c",
    "battle/update_battle_projectile_debris_effect.c",
    "battle/update_battle_fast_projectile_debris_effect.c",
    "battle/update_battle_purple_ring_wave_effect.c",
    "battle/update_battle_purple_ring_impact_effect.c",
    "battle/update_battle_charged_beam_effect.c",
    "battle/update_battle_charged_beam_spark_effect.c",
    "battle/update_battle_charged_beam_particle_effect.c",
    "battle/update_battle_charged_cyan_orb_projectile_effect.c",
    "battle/update_battle_charged_cyan_beam_effect.c",
    "battle/initialize_battle_charged_cyan_beam_effect.c",
    "battle/initialize_battle_cyan_beam_sine_impact_trail_effect.c",
    "battle/update_battle_cyan_beam_sine_impact_trail_effect.c",
    "battle/update_battle_palette_cycling_beam_sine_impact_trail_effect.c",
    "battle/update_battle_thin_beam_ray_impact_effect.c",
    "battle/initialize_battle_cyan_particle_white_flash_effect.c",
    "battle/update_battle_cyan_particle_white_flash_effect.c",
    "battle/update_battle_rising_missile_impact_fragment_fan_effect.c",
    "battle/update_battle_flame_arc_particle_and_ring_projectile_effect.c",
    "battle/initialize_battle_falling_streak_impact_spark_effect.c",
    "battle/update_battle_falling_streak_impact_spark_effect.c",
    "battle/initialize_battle_falling_streak_ground_attachment_effect.c",
    "battle/update_battle_falling_streak_ground_attachment_effect.c",
    "battle/update_battle_cyan_column_white_fade_explosion_with_initial_shake_effect.c",
    "battle/update_battle_cyan_column_white_fade_explosion_effect.c",
    "battle/update_battle_slash_spark_and_fragment_effect.c",
    "battle/update_battle_cyan_paired_slash_spark_and_fragment_effect.c",
    "battle/update_battle_purple_paired_slash_spark_effect.c",
    "battle/update_battle_purple_paired_slash_spark_and_fragment_effect.c",
    "battle/update_battle_facing_strike_particle_and_fragment_effect.c",
    "battle/update_battle_facing_strike_particle_and_delayed_fragment_effect.c",
    "battle/update_battle_facing_horizontal_slash_fragment_and_particle_effect.c",
    "battle/update_battle_lightning_particle_and_streak_effect.c",
    "battle/update_battle_lightning_streak_impact_effect.c",
    "battle/update_battle_lightning_streak_and_particle_impact_effect.c",
    "battle/update_battle_lightning_fade_at_sort_priority3_effect.c",
    "battle/update_battle_lightning_fade_effect.c",
    "battle/initialize_battle_lightning_fade_at_sort_priority3_effect.c",
    "battle/update_battle_lightning_fade_spark_and_particle_effect.c",
    "battle/update_battle_selectable_missile_motion_effect.c",
    "battle/update_battle_selectable_missile_impact_effect.c",
    "battle/update_battle_selectable_falling_missile_impact_effect.c",
    "battle/initialize_battle_random_offset_selectable_missile_trail_effect.c",
    "battle/update_battle_random_offset_selectable_rising_missile_trail_effect.c",
    "battle/update_battle_random_offset_selectable_falling_missile_ground_impact_effect.c",
    "battle/update_battle_random_fireball_burst_with_initial_shake_effect.c",
    "battle/update_battle_random_fireball_burst_effect.c",
    "battle/initialize_battle_random_fireball_burst_with_initial_shake_effect.c",
    "battle/initialize_battle_random_fireball_burst_effect.c",
    "battle/update_battle_single_sprite_effect.c",
    "battle/update_battle_random_height_projectile_effect.c",
    "battle/update_battle_random_height_yellow_streak_projectile_effect.c",
    "battle/update_battle_fixed_x_cyan_beam_effect.c",
    "battle/update_battle_fixed_x_thin_cyan_beam_effect.c",
    "battle/update_battle_offset_lightning_effect.c",
    "battle/update_battle_fixed_x_palette_cycling_beam_effect.c",
    "battle/update_battle_beam_strip_effect.c",
    "battle/update_battle_screen_width_purple_ring_effect.c",
    "battle/update_battle_screen_width_beam_effect.c",
    "battle/update_battle_beam_impact_trail_effect.c",
    "battle/update_battle_screen_width_beam_impact_effect.c",
    "battle/initialize_battle_screen_width_beam_impact_effect.c",
    "battle/initialize_battle_random_height_projectile_effect.c",
    "battle/update_battle_scanline_window_opening_effect.c",
    "battle/start_battle_scanline_window_opening.c",
    "battle/update_battle_smoke_trail_ring_impact_effect.c",
    "battle/update_battle_screen_width_smoke_trail_effect.c",
    "battle/update_battle_rising_purple_slash_white_flash_effect.c",
    "battle/update_battle_cyan_beam_sequence_white_flash_effect.c",
    "battle/update_battle_lightning_explosion_white_flash_effect.c",
    "battle/update_battle_red_sweeping_sector_window_effect.c",
    "battle/update_battle_smoke_trail_impact_return_effect.c",
    "battle/update_battle_smoke_trail_impact_debris_return_effect.c",
    "battle/update_battle_thin_beam_burst_impact_effect.c",
    "battle/initialize_battle_thin_beam_burst_impact_effect.c",
    "battle/update_battle_rotating_triangle_charge_thin_beam_effect.c",
    "battle/update_battle_rotating_triangle_charge_palette_cycling_beam_effect.c",
    "battle/spawn_battle_inward_charge_particle.c",
    "engine/transform_vector3s_fixed8.c",
    "battle/update_battle_rising_green_orb_trail_sprite.c",
    "battle/update_battle_targeted_falling_green_orb_trail_sprite.c",
    "battle/update_battle_yellow_orb_trail_sprite.c",
    "battle/update_battle_targeted_yellow_orb_trail_sprite.c",
    "battle/update_battle_rising_green_orb_smoke_effect.c",
    "battle/update_battle_yellow_orb_smoke_effect.c",
    "battle/update_battle_five_cloud_rising_green_orb_impact_effect.c",
    "battle/update_battle_ten_cloud_rising_green_orb_impact_effect.c",
    "battle/update_battle_five_cloud_falling_green_orb_impact_effect.c",
    "battle/update_battle_ten_cloud_falling_green_orb_impact_effect.c",
    "battle/update_battle_five_cloud_yellow_orb_impact_effect.c",
    "battle/update_battle_ten_cloud_yellow_orb_impact_effect.c",
    "battle/update_battle_random_offset_rising_green_orb_effect.c",
    "battle/update_battle_random_height_yellow_orb_effect.c",
    "battle/update_battle_random_offset_falling_green_orb_ground_impact_effect.c",
    "battle/update_battle_accelerating_missile_sprite.c",
    "battle/update_battle_accelerating_rising_missile_sprite.c",
    "battle/update_battle_targeted_missile_trail_sprite.c",
    "battle/update_battle_targeted_rising_missile_trail_sprite.c",
    "battle/update_battle_targeted_falling_missile_trail_sprite.c",
    "battle/update_battle_accelerating_missile_effect.c",
    "battle/update_battle_accelerating_rising_missile_effect.c",
    "battle/update_battle_missile_impact_effect.c",
    "battle/update_battle_missile_impact_spark_effect.c",
    "battle/update_battle_rising_missile_impact_effect.c",
    "battle/update_battle_rising_missile_impact_spark_effect.c",
    "battle/update_battle_falling_missile_impact_effect.c",
    "battle/update_battle_falling_missile_impact_spark_effect.c",
    "battle/update_battle_four_point_missile_impact_spark_effect.c",
    "battle/update_battle_four_point_rising_missile_impact_spark_effect.c",
    "battle/update_battle_four_point_falling_missile_impact_spark_effect.c",
    "battle/update_battle_random_height_missile_effect.c",
    "battle/update_battle_random_offset_rising_missile_effect.c",
    "battle/update_battle_random_offset_falling_missile_ground_impact_effect.c",
    "battle/update_battle_rising_missile_five_explosion_column_effect.c",
    "battle/update_battle_rising_missile_seven_explosion_column_effect.c",
    "battle/update_battle_rising_missile_eight_explosion_column_effect.c",
    "battle/update_battle_falling_missile_five_explosion_column_effect.c",
    "battle/update_battle_falling_missile_seven_explosion_column_effect.c",
    "battle/update_battle_falling_missile_eight_explosion_column_effect.c",
    "battle/is_battle_animation_sprite_at_facing_position.c",
    "battle/update_battle_offscreen_projectile_trail_sprite.c",
    "battle/update_battle_targeted_projectile_trail_sprite.c",
    "battle/initialize_battle_projectile_impact_effect.c",
    "battle/update_battle_projectile_impact_effect.c",
    "battle/update_battle_wide_projectile_impact_effect.c",
    "battle/update_battle_projectile_impact_debris_effect.c",
    "battle/initialize_battle_projectile_impact_trail_effect.c",
    "battle/update_battle_four_sprite_impact_trail_effect.c",
    "battle/update_battle_six_sprite_impact_trail_effect.c",
    "battle/update_battle_six_sprite_impact_trail_debris_effect.c",
    "battle/initialize_battle_smoke_trail_projectile_effect.c",
    "battle/update_battle_smoke_trail_projectile_effect.c",
    "battle/update_battle_smoke_trail_projectile_ring_effect.c",
    "battle/update_battle_unfocused_smoke_trail_projectile_effect.c",
    "battle/update_battle_unfocused_smoke_trail_projectile_ring_effect.c",
    "battle/update_battle_single_smoke_trail_impact_effect.c",
    "battle/update_battle_triple_smoke_trail_impact_effect.c",
    "battle/update_battle_five_point_smoke_trail_impact_effect.c",
    "battle/initialize_battle_random_height_smoke_trail_projectile_effect.c",
    "battle/update_battle_random_height_smoke_trail_projectile_effect.c",
    "battle/update_battle_flame_ring_sine_impact_burst_effect.c",
    "battle/initialize_battle_yellow_streak_sine_impact_burst_effect.c",
    "battle/update_battle_yellow_streak_sine_impact_burst_effect.c",
    "battle/initialize_battle_alternating_star_and_spark_effect.c",
    "battle/initialize_battle_random_impact_effect.c",
    "battle/update_battle_random_x_falling_streak_effect.c",
    "battle/update_battle_alternating_star_and_spark_effect.c",
    "battle/update_battle_dust_burst_and_rising_smoke_effect.c",
    "battle/update_battle_lightning_particle_effect.c",
    "battle/update_battle_projectile_impact_and_exit_effect.c",
    "battle/update_battle_slash_spark_effect.c",
    "battle/update_battle_segmented_smoke_trail_effect.c",
    "battle/update_battle_cyan_paired_slash_spark_effect.c",
    "battle/update_battle_facing_horizontal_slash_fragment_effect.c",
    "battle/update_battle_tilted_turquoise_ring_particle_effect.c",
    "battle/update_battle_angled_projectile_sprite.c",
    "battle/update_battle_horizontal_projectile_sprite.c",
    "battle/finish_battle_animation_with_sound_and_camera_scroll.c",
    "battle/initialize_battle_beam_strip_effect.c",
    "battle/initialize_battle_charged_beam_effect.c",
    "battle/initialize_battle_charged_cyan_orb_projectile_effect.c",
    "battle/initialize_battle_cyan_beam_scroll_effect.c",
    "battle/initialize_battle_cyan_beam_sequence_white_flash_effect.c",
    "battle/initialize_battle_cyan_column_white_fade_explosion_effect.c",
    "battle/initialize_battle_cyan_column_white_fade_explosion_with_initial_shake_effect.c",
    "battle/initialize_battle_cyan_paired_slash_effect.c",
    "battle/initialize_battle_diagonal_missile_impact_effect.c",
    "battle/initialize_battle_dust_burst_and_rising_smoke_effect.c",
    "battle/initialize_battle_facing_horizontal_slash_effect.c",
    "battle/initialize_battle_facing_strike_particle_and_fragment_effect.c",
    "battle/initialize_battle_fixed_x_cyan_beam_effect.c",
    "battle/initialize_battle_fixed_x_palette_cycling_beam_effect.c",
    "battle/initialize_battle_fixed_x_thin_cyan_beam_effect.c",
    "battle/initialize_battle_flame_arc_particle_and_ring_projectile_effect.c",
    "battle/initialize_battle_flame_ring_sine_impact_burst_effect.c",
    "battle/initialize_battle_green_orb_cloud_impact_effect.c",
    "battle/initialize_battle_held_frame_projectile_flash_effect.c",
    "battle/initialize_battle_lightning_explosion_white_flash_effect.c",
    "battle/initialize_battle_lightning_fade_effect.c",
    "battle/initialize_battle_lightning_fade_spark_and_particle_effect.c",
    "battle/initialize_battle_lightning_impact_effect.c",
    "battle/initialize_battle_lightning_particle_effect.c",
    "battle/initialize_battle_missile_explosion_column_effect.c",
    "battle/initialize_battle_missile_impact_effect.c",
    "battle/initialize_battle_offset_lightning_effect.c",
    "battle/initialize_battle_palette_cycling_beam_sine_impact_trail_effect.c",
    "battle/initialize_battle_projectile_flash_effect.c",
    "battle/initialize_battle_purple_paired_slash_effect.c",
    "battle/initialize_battle_purple_ring_impact_effect.c",
    "battle/initialize_battle_purple_ring_wave_effect.c",
    "battle/initialize_battle_random_height_held_frame_projectile_effect.c",
    "battle/initialize_battle_random_height_missile_effect.c",
    "battle/initialize_battle_random_height_yellow_orb_effect.c",
    "battle/initialize_battle_random_height_yellow_streak_projectile_effect.c",
    "battle/initialize_battle_random_offset_diagonal_green_orb_effect.c",
    "battle/initialize_battle_random_offset_diagonal_missile_effect.c",
    "battle/initialize_battle_random_x_falling_streak_effect.c",
    "battle/initialize_battle_red_sweeping_sector_window_effect.c",
    "battle/initialize_battle_rising_green_orb_smoke_effect.c",
    "battle/initialize_battle_rising_missile_impact_fragment_fan_effect.c",
    "battle/initialize_battle_rising_purple_slash_white_flash_effect.c",
    "battle/initialize_battle_rotating_triangle_charge_palette_cycling_beam_effect.c",
    "battle/initialize_battle_rotating_triangle_charge_thin_beam_effect.c",
    "battle/initialize_battle_scanline_window_opening_effect.c",
    "battle/initialize_battle_screen_width_beam_effect.c",
    "battle/initialize_battle_screen_width_purple_ring_effect.c",
    "battle/initialize_battle_screen_width_smoke_trail_effect.c",
    "battle/initialize_battle_segmented_beam_effect.c",
    "battle/initialize_battle_segmented_smoke_trail_effect.c",
    "battle/initialize_battle_selectable_missile_impact_effect.c",
    "battle/initialize_battle_selectable_missile_motion_effect.c",
    "battle/initialize_battle_single_sprite_effect.c",
    "battle/initialize_battle_single_sprite_sound_effect.c",
    "battle/initialize_battle_smoke_trail_impact_effect.c",
    "battle/initialize_battle_smoke_trail_impact_return_effect.c",
    "battle/initialize_battle_smoke_trail_ring_impact_effect.c",
    "battle/initialize_battle_thin_beam_ray_impact_effect.c",
    "battle/initialize_battle_tilted_turquoise_ring_particle_effect.c",
    "battle/initialize_battle_yellow_orb_cloud_impact_effect.c",
    "battle/initialize_battle_yellow_orb_smoke_effect.c",
    "battle/initialize_battle_yellow_particle_beam_charge_effect.c",
    "battle/spawn_battle_scrolling_loop_sprite_effect.c",
    "battle/spawn_battle_scrolling_loop_yellow_streak_effect.c",
    "battle/update_battle_alternate_projectile_flash_effect.c",
    "battle/update_battle_cyan_beam_scroll_effect.c",
    "battle/update_battle_delayed_projectile_effect.c",
    "battle/update_battle_extended_delayed_projectile_effect.c",
    "battle/update_battle_facing_strike_effect.c",
    "battle/update_battle_held_frame_projectile_flash_effect.c",
    "battle/update_battle_projectile_flash_effect.c",
    "battle/update_battle_random_height_held_frame_projectile_effect.c",
    "battle/update_battle_segmented_beam_effect.c",
    "battle/update_battle_semitransparent_single_sprite_sound_effect.c",
    "battle/update_battle_yellow_particle_beam_charge_effect.c",
    "battle/apply_battle_target_outcome.c",
    "battle/select_battle_target_choice.c",
    "battle/select_battle_equipment_slot.c",
    "graphics/load_scene_background_graphics.c",
    "graphics/create_mirrored_sprite_from_table.c",
    "graphics/load_zoid_body_graphics.c",
    "battle/load_battle_scene_zoid_graphics.c",
    "battle/show_battle_action_equipment_info.c",
    "battle/show_battle_pilot_action_quote.c",
    "battle/position_battle_target_area_cursors.c",
    "battle/update_battle_target_preview_number_sprites.c",
    "battle/emit_battle_phalanx_streak_particles.c",
    "battle/emit_battle_streak_particles_around_group.c",
    "battle/load_battle_streak_particle_graphics.c",
    "battle/update_battle_horizontal_streak_particle.c",
    "battle/update_battle_animation_camera.c",
    "battle/update_zoid_equipment_animation.c",
    "battle/play_battle_phalanx_volley_animation.c",
    "battle/update_battle_diagonal_cloud_sprite.c",
    "battle/run_battle_scene_skip_and_palette_task.c",
    "battle/run_battle_scene_animation_updates.c",
    "battle/build_battle_selected_target_list.c",
    "battle/remove_battle_action_effects.c",
    "battle/is_selected_battle_target_choice_valid.c",
    "battle/update_battle_background_shake.c",
    "battle/is_battle_background_slide_finished.c",
    "battle/update_battle_background_slide.c",
    "battle/is_battle_speed_line_background_ready.c",
    "battle/update_battle_speed_line_background.c",
    "battle/create_battle_animation_group.c",
    "battle/update_battle_animation_script.c",
    "battle/update_battle_animation.c",
    "battle/start_zoid_equipment_animation.c",
    "battle/update_battle_scanline_window.c",
    "battle/stop_battle_scanline_window.c",
    "battle/load_battle_animation_resources.c",
    "battle/create_battle_target_selection_icons.c",
    "battle/destroy_battle_selection_cursor_sprites.c",
    "battle/update_battle_selection_cursor_sprites.c",
    "battle/set_battle_selection_cursor_mode.c",
    "battle/create_battle_selection_cursor_sprites.c",
    "battle/show_battle_selection_cursor_sprites.c",
    "battle/hide_battle_selection_cursor_sprites.c",
    "battle/position_battle_equipment_selection_cursor.c",
    "battle/move_battle_selection_cursor_to.c",
    "battle/close_queued_battle_equipment_window.c",
    "battle/show_queued_battle_equipment_name.c",
    "battle/find_active_battle_auxiliary_pilot_effect_value.c",
    "game/modes/run_battle.c",
    "battle/deck_commands/show_deck_command_description.c",
    "battle/does_player_team_meet_battle_rule.c",
    "battle/draw_battle_gauge_fill.c",
    "battle/enable_battle_rule.c",
    "battle/find_battle_effect.c",
    "battle/get_battle_escape_chance.c",
    "battle/get_battle_scanline_window_phase.c",
    "battle/has_battle_action_candidates.c",
    "battle/initialize_enemy_battle_units_from_encounter.c",
    "battle/initialize_player_battle_units.c",
    "battle/is_battle_animation_camera_ready.c",
    "battle/is_battle_combined_attack_leader.c",
    "battle/is_battle_background_shake_finished.c",
    "battle/is_battle_camera_transition_complete.c",
    "battle/is_battle_unit_active.c",
    "battle/keep_battle_non_attack_candidates.c",
    "battle/popups/reset_battle_unit_popup_slots.c",
    "battle/popups/are_battle_unit_popups_finished.c",
    "battle/popups/create_battle_popup_text_sprites.c",
    "battle/popups/create_battle_unit_popup_effect_sprite.c",
    "battle/popups/destroy_battle_popup_when_sprites_finish.c",
    "battle/popups/initialize_battle_damage_popup.c",
    "battle/popups/initialize_battle_destroyed_unit_popup.c",
    "battle/popups/initialize_battle_ep_modifier_popup.c",
    "battle/popups/initialize_battle_freeze_popup.c",
    "battle/popups/initialize_battle_hit_rate_modifier_popup.c",
    "battle/popups/initialize_battle_hp_modifier_popup.c",
    "battle/popups/initialize_battle_max_ep_modifier_popup.c",
    "battle/popups/initialize_battle_max_hp_modifier_popup.c",
    "battle/popups/initialize_battle_miss_popup.c",
    "battle/popups/initialize_battle_organoid_popup.c",
    "battle/popups/initialize_battle_pilot_down_arrow_popup.c",
    "battle/popups/initialize_battle_pilot_up_arrow_popup.c",
    "battle/popups/initialize_battle_sensor_accuracy_modifier_popup.c",
    "battle/popups/initialize_battle_speed_modifier_popup.c",
    "battle/popups/initialize_battle_waiting_popup.c",
    "battle/popups/initialize_battle_wakeup_popup.c",
    "battle/popups/initialize_battle_zos_level_popup.c",
    "battle/popups/load_battle_popup_graphics.c",
    "battle/popups/show_battle_anti_air.c",
    "battle/popups/show_battle_modifier_labels.c",
    "battle/popups/start_battle_unit_popup.c",
    "battle/popups/update_battle_damage_popup.c",
    "battle/popups/update_battle_destroyed_unit_popup.c",
    "battle/popups/update_battle_gold_spark_modifier_popup.c",
    "battle/popups/update_battle_green_streak_modifier_popup.c",
    "battle/popups/update_battle_orange_streak_modifier_popup.c",
    "battle/popups/update_battle_popup_glyph.c",
    "battle/popups/update_battle_purple_ring_popup.c",
    "battle/popups/update_battle_purple_spark_modifier_popup.c",
    "battle/popups/update_battle_purple_streak_modifier_popup.c",
    "battle/popups/update_battle_turquoise_spark_modifier_popup.c",
    "battle/mark_battle_unit_destroyed.c",
    "battle/present_queued_battle_effect_results.c",
    "battle/start_battle_camera_transition_to_pose.c",
    "battle/promote_battle_rear_row.c",
    "battle/queue_battle_effect_display.c",
    "battle/recalculate_battle_unit_stats.c",
    "battle/remove_battle_action_candidate.c",
    "battle/remove_battle_attack_effects.c",
    "battle/remove_battle_effect.c",
    "battle/reset_all_battle_effects.c",
    "battle/reset_battle_action_selection.c",
    "battle/reset_battle_effect_display_queue.c",
    "battle/roll_battle_effect_removal_masks.c",
    "battle/roll_battle_status_resistance.c",
    "battle/select_active_battle_unit.c",
    "battle/select_battle_recovery_item.c",
    "battle/run_battle_camera_task.c",
    "battle/stop_battle_animation.c",
    "battle/stop_battle_background_shake.c",
    "battle/swap_battle_action_outcome_sides.c",
    "battle/swap_battle_effect_mask_sides.c",
    "battle/test_battle_rule_flag.c",
    "battle/turn_order/battle_turn_no_op.c",
    "battle/turn_order/build_battle_turn_order.c",
    "battle/turn_order/insert_battle_unit_turn_order_entries.c",
    "battle/turn_order/remove_battle_unit_from_turn_order.c",
    "battle/turn_order/set_battle_turn_order_entry.c",
    "battle/hide_battle_unit_sprites.c",
    "battle/initialize_battle_field_display.c",
    "battle/update_battle_camera_transition.c",
    "battle/update_battle_round_effects.c",
    "battle/update_battle_unit_gauge_graphics.c",
    "battle/update_battle_unit_turn_effects.c",
    "battle/update_left_battle_gauge_sprite.c",
    "battle/update_right_battle_gauge_sprite.c",
    "battle/use_battle_recovery_item.c",
    // Engine
    "engine/append_string.c",
    "engine/build_rotation_matrix_xyz.c",
    "engine/complete_vblank_update.c",
    "engine/consume_serial_link_packets.c",
    "engine/cos256.c",
    "engine/handle_vblank.c",
    "engine/initialize_engine.c",
    "engine/initialize_game.c",
    "engine/initialize_serial_link_driver.c",
    "engine/multiply_matrix3x3_fixed8.c",
    "engine/prepare_serial_link_packet.c",
    "engine/read_keys.c",
    "engine/request_serial_link_transfer.c",
    "engine/run_idle_task.c",
    "engine/run_main_loop.c",
    "engine/scale_by_percent.c",
    "engine/service_link_control_requests.c",
    "engine/sin256.c",
    "engine/start_serial_link_transfer.c",
    "engine/stop_serial_link_driver.c",
    "engine/transform_vector3_fixed8.c",
    "engine/update_key_repeat.c",
    "engine/update_link_driver_packets.c",
    "engine/update_serial_link_status.c",
    "engine/vblank_no_op.c",
    // Events
    "events/begin_event_sprite_movement.c",
    "events/clear_event_flag.c",
    "events/create_event_sprite.c",
    "events/destroy_event_sprite.c",
    "events/run_event_sprite_movement_task.c",
    "events/initialize_event_sprite_pool.c",
    "events/load_event_sprite_graphics.c",
    "events/move_event_camera.c",
    "events/reset_event_scripts.c",
    "events/run_event_scripts.c",
    "events/seek_event_command.c",
    "events/set_event_flag.c",
    "events/shake_event_camera.c",
    "events/show_event_choices.c",
    "events/start_map_event_script.c",
    "events/test_event_flag.c",
    // Event Commands (Overworld, Cutscenes, UI, Flags, Transitions)
    "events/commands/event_animate_world_map_structure.c",
    "events/commands/event_backup_player_and_field_state.c",
    "events/commands/event_center_battle_camera.c",
    "events/commands/event_change_bit_liger_zero_form.c",
    "events/commands/event_change_map.c",
    "events/commands/event_chevron_screen_transitions.c",
    "events/commands/event_choice.c",
    "events/commands/event_clear_additional_field_travel_restriction.c",
    "events/commands/event_clear_flag.c",
    "events/commands/event_close_portrait.c",
    "events/commands/event_conceal_field_with_checkerboard.c",
    "events/commands/event_conceal_field_with_dither.c",
    "events/commands/event_conceal_field_with_rotating_split.c",
    "events/commands/event_conceal_field_with_rotating_square.c",
    "events/commands/event_conceal_field_with_scaled_z.c",
    "events/commands/event_create_battle_unit_sprite_at_position.c",
    "events/commands/event_create_sprite.c",
    "events/commands/event_destroy_sprite.c",
    "events/commands/event_disable_world_map_decorations.c",
    "events/commands/event_enable_battle_rule.c",
    "events/commands/event_end.c",
    "events/commands/event_enter_battle.c",
    "events/commands/event_enter_field.c",
    "events/commands/event_enter_battle_scene.c",
    "events/commands/event_fade_screen_from_black.c",
    "events/commands/event_fade_screen_from_white.c",
    "events/commands/event_fade_screen_to_black.c",
    "events/commands/event_fade_screen_to_white.c",
    "events/commands/event_flash_screen_white.c",
    "events/commands/event_focus_battle_camera_on_unit.c",
    "events/commands/event_focus_field_camera_on_actor.c",
    "events/commands/event_if_flag_clear.c",
    "events/commands/event_if_flag_set.c",
    "events/commands/event_if_interacted_actor.c",
    "events/commands/event_if_party_restriction.c",
    "events/commands/event_if_player_deck_command_unlocked.c",
    "events/commands/event_if_player_in_rect.c",
    "events/commands/event_if_player_interaction.c",
    "events/commands/event_if_player_team_has_pilot.c",
    "events/commands/event_jump.c",
    "events/commands/event_load_field_map_at_position.c",
    "events/commands/event_load_sprite_graphics.c",
    "events/commands/event_move_field_camera_in_direction.c",
    "events/commands/event_move_sprite.c",
    "events/commands/event_open_equipment_shop.c",
    "events/commands/event_remove_battle_unit.c",
    "events/commands/event_set_battle_camera_side.c",
    "events/commands/event_set_battle_intro_camera.c",
    "events/commands/event_set_battle_scene_terrain.c",
    "events/commands/event_set_battle_side_models_from_encounter.c",
    "events/commands/event_set_battle_side_models_from_player_team.c",
    "events/commands/event_set_battle_unit_model.c",
    "events/commands/event_set_battle_unit_model_from_player_pilot.c",
    "events/commands/event_start_battle.c",
    "events/commands/event_open_item_shop.c",
    "events/commands/event_open_pause_menu.c",
    "events/commands/event_open_team_setup_if_empty.c",
    "events/commands/event_open_zoids_lab.c",
    "events/commands/event_play_field_music.c",
    "events/commands/event_play_map_music.c",
    "events/commands/event_play_song.c",
    "events/commands/event_queue_field_actor_command.c",
    "events/commands/event_remove_actor.c",
    "events/commands/event_remove_world_map_structure.c",
    "events/commands/event_reset_sprite_pool.c",
    "events/commands/event_reset_world_map_background_effects.c",
    "events/commands/event_restart.c",
    "events/commands/event_return_to_title.c",
    "events/commands/event_reveal_field_with_checkerboard.c",
    "events/commands/event_reveal_field_with_dither.c",
    "events/commands/event_reveal_field_with_leftward_chevron.c",
    "events/commands/event_reveal_field_with_rotating_split.c",
    "events/commands/event_reveal_field_with_rotating_square.c",
    "events/commands/event_reveal_field_with_scaled_z.c",
    "events/commands/event_save_clear_data.c",
    "events/commands/event_set_additional_field_travel_restriction.c",
    "events/commands/event_set_field_actor_behavior.c",
    "events/commands/event_set_field_travel_restriction.c",
    "events/commands/event_set_field_view_center_position.c",
    "events/commands/event_set_flag.c",
    "events/commands/event_set_transport_model.c",
    "events/commands/event_set_world_map_structure.c",
    "events/commands/event_shake_field_camera.c",
    "events/commands/event_show_credits.c",
    "events/commands/event_show_pilot_portrait.c",
    "events/commands/event_show_text.c",
    "events/commands/event_show_world_map_bg1_overlay.c",
    "events/commands/event_show_world_map_structure_appearance.c",
    "events/commands/event_skip_marker.c",
    "events/commands/event_spawn_actor.c",
    "events/commands/event_spawn_actor_relative.c",
    "events/commands/event_spawn_transport_actor.c",
    "events/commands/event_start_scripts.c",
    "events/commands/event_stop_camera_shake.c",
    "events/commands/event_stop_field_music.c",
    "events/commands/event_stop_song.c",
    "events/commands/event_unlock_bit_liger_zero_form.c",
    "events/commands/event_update_player_assets_and_roster.c",
    "events/commands/event_wait_frames.c",
    "events/commands/event_wait_for_scene_actions.c",
    "events/commands/event_yes_no.c",
    // Field
    "field/advance_field_actor_position.c",
    "field/blank_field_display_at_hblank.c",
    "field/create_active_field_actor_sprites.c",
    "field/create_field_actor.c",
    "field/create_world_map_structure_sprite.c",
    "field/find_field_actor_slot.c",
    "field/get_field_actor_animation_index.c",
    "field/get_field_background_tile.c",
    "field/get_field_map_cell_collision_mask.c",
    "field/get_packed_field_map_cell_collision.c",
    "field/hide_field_bg3_at_hblank.c",
    "field/initialize_field_actor_sprites.c",
    "field/initialize_field_bg3_scanline_event.c",
    "field/initialize_field_map_graphics.c",
    "field/initialize_field_scanline_events.c",
    "field/is_field_terrain_blocked_for_actor_model.c",
    "field/remove_field_actor.c",
    "field/select_field_random_encounter_table.c",
    "field/show_field_map_name.c",
    "field/stream_field_background_tilemaps.c",
    "field/try_select_field_random_encounter.c",
    "field/update_field_map_decoration_sprites.c",
    "field/pop_field_actor_command.c",
    "field/request_field_actor_position_swap.c",
    "field/request_field_map_change.c",
    "field/reset_field_actors.c",
    "field/reset_field_map_decoration_sprites.c",
    "field/resolve_field_actor_collisions.c",
    "field/resolve_field_map_collisions.c",
    "field/restore_field_display_at_hblank.c",
    "field/run_field_display_task.c",
    "field/start_field_actor_target_movement.c",
    "field/stop_field_bg3_scanline_event.c",
    "field/unlock_event_interaction_actors.c",
    "field/update_blinking_field_sprite.c",
    "field/update_field_actor_commands.c",
    "field/update_field_actor_facing_and_velocity.c",
    "field/update_field_actor_map_cell.c",
    "field/update_field_actor_sprite_positions.c",
    "field/update_field_actor_target_movement.c",
    "field/update_field_actor_wandering.c",
    "field/update_field_actors.c",
    "field/update_field_bg3_scanline_event.c",
    "field/update_field_camera_follow.c",
    "field/update_field_display.c",
    "field/update_field_follower_catch_up.c",
    "field/update_field_follower_position_history.c",
    "field/update_field_transport_boarding_and_landing.c",
    "field/update_player_field_actor_control.c",
    "field/uses_unshifted_field_actor_collision_origin.c",
    // Game
    "game/add_equipment_to_inventory.c",
    "game/add_player_money.c",
    "game/add_recovery_items_to_inventory.c",
    "game/add_zoid_cores_to_inventory.c",
    "game/clear_game_completion_flag.c",
    "game/clear_player_catalog_flags.c",
    "game/clear_player_item_inventory.c",
    "game/initialize_new_game_field_state.c",
    "game/initialize_new_game_player_state.c",
    "game/modes/run_field.c",
    "game/modes/run_intro.c",
    "game/modes/run_load_game.c",
    "game/modes/run_options_menu.c",
    "game/modes/run_town_map.c",
    "game/modes/run_zoids_lab.c",
    "game/reset_link_battle_results.c",
    "game/reset_player_name_and_battle_quote.c",
    "game/subtract_equipment_from_inventory.c",
    "game/subtract_player_money.c",
    "game/subtract_recovery_items_from_inventory.c",
    "game/unlock_deck_command.c",
    "game/unlock_zoid_data.c",
    // Graphics (pure-C subset; ASM/64-bit-pointer files are in native_overrides.c)
    "graphics/build_checkerboard_scanline_windows.c",
    "graphics/build_polygon_scanline_windows.c",
    "graphics/build_scanline_window_effects.c",
    "graphics/clear_sprite_pools.c",
    "graphics/clear_transfer_queue.c",
    "graphics/configure_checkerboard_scanline_windows.c",
    "graphics/configure_chevron_scanline_window.c",
    "graphics/configure_display_windows.c",
    "graphics/configure_polygon_scanline_windows.c",
    "graphics/configure_rotating_split_scanline_windows.c",
    "graphics/configure_scaled_scanline_windows.c",
    "graphics/copy_shadow_oam_to_hardware.c",
    "graphics/create_sprite.c",
    "graphics/create_sprite_from_table.c",
    "graphics/create_sprite_group.c",
    "graphics/destroy_sprite_group.c",
    "graphics/disable_display_windows.c",
    "graphics/init_scanline_events.c",
    "graphics/hblank_callbacks.c",
    "graphics/set_h_blank_callback.c",
    "graphics/clear_h_blank_callback.c",
    "graphics/insert_scanline_event.c",
    "graphics/arm_scanline_events.c",
    "engine/deferred_callbacks.c",
    "engine/run_deferred_callbacks.c",
    "graphics/process_transfer_queue.c",
    "graphics/sort_active_sprites.c",
    "graphics/initialize_perspective_scanline_buffers.c",
    "graphics/initialize_screen_transitions.c",
    "graphics/is_screen_transition_complete.c",
    "graphics/load_battle_terrain_and_sky_graphics.c",
    "graphics/load_compressed_palette.c",
    "graphics/load_mirrored_bg_tilemap.c",
    "graphics/load_menu_gradient_background.c",
    "graphics/load_pilot_portrait_graphics.c",
    "graphics/load_sprite_graphics_from_table.c",
    "graphics/load_zoid_icon_graphics.c",
    "graphics/project_camera_point.c",
    "graphics/queue_copy.c",
    "graphics/queue_pilot_portrait_graphics.c",
    "graphics/queue_tilemap_copy.c",
    "graphics/queue_zoid_icon_graphics.c",
    "graphics/reset_scanline_events.c",
    "graphics/reset_scanline_window_buffers.c",
    "graphics/set_display_window_bounds.c",
    "graphics/set_sprite_animation.c",
    "graphics/start_screen_transition.c",
    "graphics/stop_perspective_scanline_callback.c",
    "graphics/update_camera_rotation_matrix.c",
    "graphics/update_double_scale_projected_sprite.c",
    "graphics/update_perspective_scanline_buffers.c",
    "graphics/update_perspective_scanline_registers.c",
    "graphics/update_projected_sprite.c",
    "graphics/update_scene_bg0_scanline_scroll.c",
    "graphics/update_scene_bg1_scanline_scroll.c",
    "graphics/update_screen_transition_registers.c",
    "graphics/update_sprite_groups.c",
    // Runtime (pure-C string/byte helpers)
    "runtime/copy_bytes.c",
    "runtime/copy_string.c",
    // Save
    "save/init_sram_access.c",
    "save/invalidate_save_blocks.c",
    "save/transfer_save_block.c",
    "audio/m4a.c",
    "save/read_save_block_0.c",
    "save/read_save_block_1.c",
    "save/read_save_block_2.c",
    "save/read_save_block_3.c",
    "save/read_save_block_4.c",
    "save/read_save_block_5.c",
    "save/read_save_block_6_and_verify.c",
    "save/write_save_block_0.c",
    "save/write_save_block_1.c",
    "save/write_save_block_2.c",
    "save/write_save_block_3.c",
    "save/write_save_block_4.c",
    "save/write_save_blocks_5_6.c",
    "save/write_sram_with_retries.c",
    // UI
    "ui/allocate_window_shift_jis_glyph_tiles.c",
    "ui/allocate_window_single_byte_glyph_tile.c",
    "ui/append_extra_menu_rows.c",
    "ui/append_player_pilot_selection_rows.c",
    "ui/append_player_zoid_selection_rows.c",
    "ui/append_recovery_item_inventory_rows.c",
    "ui/append_zoid_core_inventory_rows.c",
    "ui/append_zoid_model_selection_rows.c",
    "ui/bring_window_to_front.c",
    "ui/build_filtered_player_zoid_selection.c",
    "ui/build_player_alternate_form_selection.c",
    "ui/build_player_auxiliary_effect_selection.c",
    "ui/build_player_equipment_selection.c",
    "ui/build_player_pilot_ability_selection.c",
    "ui/build_player_recovery_item_selection.c",
    "ui/build_player_zoid_core_selection.c",
    "ui/build_team_first_player_pilot_selection.c",
    "ui/build_unlocked_zoid_model_selection.c",
    "ui/clear_window.c",
    "ui/close_window.c",
    "ui/confirm_new_game_save_overwrite.c",
    "ui/count_encoded_text_glyphs.c",
    "ui/create_player_selection_status_sprites.c",
    "ui/initialize_window_graphics.c",
    "ui/refresh_window_tilemaps.c",
    "ui/find_free_window_tiles.c",
    "ui/expand_shift_jis_glyph_tiles.c",
    "ui/expand_single_byte_glyph_tile.c",
    "ui/print_window_text_at.c",
    "ui/clear_window_text_list.c",
    "ui/draw_appended_window_text_item.c",
    "ui/append_window_text_item.c",
    "ui/replace_window_text_item.c",
    "ui/run_menu_script.c",
    "game/subtract_zoid_cores_from_inventory.c",
    "zoids/get_player_zoid_sell_value.c",
    "zoids/change_zoid_model.c",
    "graphics/load_zoid_body_graphics_with_wram_staging.c",
    "ui/select_zoid_palette_variant.c",
    "ui/draw_zoid_optional_weapon_power.c",
    "ui/append_zoid_optional_equipment_rows.c",
    "ui/append_player_equipment_selection_rows.c",
    "ui/draw_equipment_stats.c",
    "ui/show_zoid_model_stats_and_equipment.c",
    "game/modes/run_item_shop.c",
    "ui/run_player_pilot_assignment_menu.c",
    "ui/run_player_team_formation_menu.c",
    "ui/run_player_equipment_menu.c",
    "game/modes/run_pause_menu.c",
    "ui/run_zoid_data_menu.c",
    "ui/run_recovery_item_menu.c",
    "zoids/detach_player_pilot_from_zoid.c",
    "ui/run_destroyed_zoid_repair_menu.c",
    "ui/run_zoid_development_menu.c",
    "ui/run_zoid_cau_development_menu.c",
    "ui/run_zoid_customization_menu.c",
    "ui/run_zoid_sale_menu.c",
    "game/modes/run_equipment_shop.c",
    "ui/create_title_menu_selection_sprites.c",
    "ui/destroy_player_selection_status_sprites.c",
    "ui/does_player_zoid_match_model_group.c",
    "ui/draw_party_hit_point_list.c",
    "ui/draw_player_team_zoid_names.c",
    "battle/revive_battle_unit.c",
    "battle/combinations/absorb_battle_combination_unit.c",
    "battle/combinations/set_battle_unit_combined_model.c",
    "battle/deck_commands/select_battle_deck_command_to_add.c",
    "battle/deck_commands/prepare_battle_deck_command_data.c",
    "battle/deck_commands/execute_battle_deck_command.c",
    "events/commands/event_open_armor_shop.c",
    "events/commands/event_offer_pulse_emotion_growth.c",
    "events/commands/event_level_up_pulse.c",
    "events/commands/event_grant_pulse_effect.c",
    "game/modes/run_zoid_form_change_scene.c",
    "game/modes/run_clear_data_save.c",
    "game/modes/run_credits.c",
    "game/modes/run_database.c",
    "game/modes/run_challenge_menu.c",
    "battle/initialize_challenge_battle_units.c",
    "ui/initialize_challenge_course_menu.c",
    "ui/build_challenge_round_selection_rows.c",
    "game/modes/run_title_menu.c",
    "game/run_start_button_scene_skip_task.c",
    "ui/run_title_menu_particle_emitter.c",
    "ui/initialize_database_menu.c",
    "ui/run_equipment_database_viewer.c",
    "ui/run_character_database_viewer.c",
    "ui/run_zoid_database_viewer.c",
    "ui/zoid_viewer_display_controls.c",
    "battle/update_battle_scanline_window_display.c",
    "ui/draw_battle_team_zoid_names.c",
    "ui/draw_battle_unit_team_details.c",
    "ui/append_battle_unit_selection_rows.c",
    "ui/update_battle_unit_selection_status_sprites.c",
    "ui/select_battle_replacement_player_zoid.c",
    "ui/run_battle_team_formation_menu.c",
    "ui/draw_player_zoid_team_details.c",
    "ui/draw_window_text.c",
    "ui/draw_zoid_development_requirements.c",
    "ui/format_number_text.c",
    "ui/get_window.c",
    "ui/hide_player_selection_status_sprites.c",
    "ui/initialize_extra_menu_ui.c",
    "ui/initialize_name_entry_ui.c",
    "ui/initialize_scrolling_text_window.c",
    "ui/initialize_title_menu_graphics.c",
    "ui/is_name_entry_subtype_grid_active.c",
    "ui/load_world_overview_map_graphics.c",
    "ui/open_window.c",
    "ui/populate_name_entry_character_grid.c",
    "ui/print_name_entry_text.c",
    "ui/print_window_text.c",
    "ui/print_window_number.c",
    "ui/print_window_number_at.c",
    "ui/refresh_scrolling_text_window.c",
    "ui/release_window_tile.c",
    "ui/request_window_refresh.c",
    "ui/reserve_window_tile.c",
    "ui/reset_menu_key_repeat.c",
    "ui/reset_window_text_lists.c",
    "ui/run_equipment_stat_help_menu.c",
    "ui/run_player_battle_quote_entry.c",
    "ui/run_player_name_entry.c",
    "ui/run_player_status_menu.c",
    "ui/run_title_menu_background_scroll.c",
    "ui/run_title_secret_code_monitor.c",
    "ui/send_window_to_back.c",
    "ui/update_pilot_selection_status_sprites.c",
    "ui/update_zoid_selection_status_sprites.c",
    "ui/set_name_entry_character_category.c",
    "ui/set_window_text_position.c",
    "ui/show_fuzor_dragon_component_help.c",
    "ui/update_menu_quantity_from_keys.c",
    "ui/update_name_entry_from_keys.c",
    "ui/update_scrolling_text_window_input.c",
    "ui/update_title_menu_particle.c",
    "ui/write_indefinite_article_for_item_name.c",
    // Zoids
    "zoids/acquire_equipment_stat_buffer.c",
    "zoids/add_or_reactivate_player_pilot.c",
    "zoids/add_player_zoid.c",
    "zoids/add_player_zoid_with_pilot.c",
    "zoids/add_temporary_player_zoid_with_pilot.c",
    "zoids/apply_equipment_stat_bonuses.c",
    "zoids/apply_equipment_weight_penalty.c",
    "zoids/apply_pilot_weapon_modifiers.c",
    "zoids/apply_pilot_zoid_stat_modifiers.c",
    "zoids/apply_recovery_item.c",
    "zoids/apply_weapon_weight_penalty.c",
    "zoids/apply_zoid_weapon_weight_penalty.c",
    "zoids/assign_player_pilot_to_zoid.c",
    "zoids/assign_zoid_to_player_team.c",
    "zoids/build_zoid_equipment_stats.c",
    "zoids/calculate_zoid_derived_stats.c",
    "zoids/clamp_zoid_stats.c",
    "zoids/equip_player_zoid.c",
    "zoids/find_ability_value.c",
    "zoids/format_pilot_ability_description_text.c",
    "zoids/format_pilot_ability_text.c",
    "zoids/get_pilot_display_name.c",
    "zoids/get_zoid_form_id.c",
    "zoids/get_zoid_form_index.c",
    "zoids/initialize_player_auxiliary_pilot.c",
    "zoids/load_auxiliary_pilot_effects.c",
    "zoids/load_zoid_base_stats.c",
    "zoids/load_zoid_equipment_stats.c",
    "zoids/recalculate_zoid_stats.c",
    "zoids/release_equipment_stat_buffer.c",
    "zoids/remove_player_pilot.c",
    "zoids/remove_player_pilot_and_temporary_zoid.c",
    "zoids/remove_player_zoid.c",
    "zoids/remove_zoid_from_player_team.c",
    "zoids/restore_bit_from_player_backup.c",
    "zoids/reset_equipment_stat_buffer_depth.c",
    "zoids/restore_all_undestroyed_player_zoid_hp.c",
    "zoids/restore_destroyed_zoid_hp.c",
];

fn copy_dir_headers(src: &Path, dst: &Path) {
    if !src.is_dir() {
        return;
    }
    fs::create_dir_all(dst).unwrap();
    for entry in fs::read_dir(src).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            copy_dir_headers(&path, &target);
        } else if path.extension().and_then(|e| e.to_str()) == Some("h") {
            let mut content = fs::read_to_string(&path).unwrap();
            let file_name = path.file_name().unwrap().to_string_lossy();
            if file_name == "screen_effects.h" {
                content = content
                    .replace(
                        "struct WindowHorizontalBounds *scaled_sources[2];",
                        "u32 scaled_sources[2];",
                    )
                    .replace("s16 *polygon_stream;", "u32 polygon_stream;");
            } else if file_name == "window.h" {
                content = content.replace("u8 *glyphs;", "u32 glyphs;");
            } else if file_name == "field_actor.h" {
                content = content
                    .replace("struct FieldActorSpriteOffsetView *sprite;", "u32 sprite;")
                    .replace(
                        "struct FieldActorSpriteOffsetView *secondary_sprite;",
                        "u32 secondary_sprite;",
                    )
                    .replace("void *frame_table;", "u32 frame_table;")
                    .replace("void *animation_table;", "u32 animation_table;")
                    .replace("void *graphics;", "u32 graphics;")
                    .replace("void *palette;", "u32 palette;")
                    .replace("void *update_callback;", "u32 update_callback;")
                    .replace("struct FieldTransportSpriteOffsetView *sprite;", "u32 sprite;");
            } else if file_name == "field_display.h" {
                content = content.replace("void *data;", "u32 data;");
            } else if file_name == "event_script.h" {
                content = content
                    .replace("const u8 *compressed_graphics;", "u32 compressed_graphics;")
                    .replace("struct WorldMapStructureSpriteOffsetView *structure;", "u32 structure;")
                    .replace("struct WorldMapStructureSpriteOffsetView *dust;", "u32 dust;");
            } else if file_name == "graphics_resources.h" {
                content = content
                    .replace("void *tiles;", "u32 tiles;")
                    .replace("void *palette;", "u32 palette;")
                    .replace("void *bg_tiles;", "u32 bg_tiles;")
                    .replace("void *bg_tilemap;", "u32 bg_tilemap;")
                    .replace("void *obj_tiles;", "u32 obj_tiles;")
                    .replace("void *terrain_tiles;", "u32 terrain_tiles;")
                    .replace("void *terrain_palette;", "u32 terrain_palette;")
                    .replace("void *sky_tiles;", "u32 sky_tiles;")
                    .replace("void *sky_palette;", "u32 sky_palette;");
            } else if file_name == "serial_link.h" {
                content = content
                    .replace(
                        "struct SerialLinkPacket *prepared_send_packet;",
                        "u32 prepared_send_packet;",
                    )
                    .replace(
                        "struct SerialLinkPacket *active_send_packet;",
                        "u32 active_send_packet;",
                    )
                    .replace(
                        "struct SerialLinkPacket *active_receive_packets;",
                        "u32 active_receive_packets;",
                    )
                    .replace(
                        "struct SerialLinkPacket *pending_receive_packets;",
                        "u32 pending_receive_packets;",
                    )
                    .replace(
                        "struct SerialLinkPacket *completed_receive_packets;",
                        "u32 completed_receive_packets;",
                    );
            } else if file_name == "zoid_body_sprites.h" {
                content = content.replace(
                    "struct BattleDisplaySprite *sprites[32];",
                    "u32 sprites[32];",
                );
            }
            fs::write(&target, content).unwrap();
        }
    }
}

/// Strip `register <type> <name> asm("rX")` anywhere in source while preserving `<type> <name>`.
fn strip_register_asm(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    for line in src.lines() {
        let mut cur = line.to_string();
        while let Some(reg_pos) = cur.find("register ") {
            // Ensure word boundary before "register"
            let prev_ok = reg_pos == 0
                || !(cur.as_bytes()[reg_pos - 1].is_ascii_alphanumeric()
                    || cur.as_bytes()[reg_pos - 1] == b'_');
            if !prev_ok {
                break;
            }
            if let Some(asm_rel) = cur[reg_pos..].find(" asm(\"") {
                let asm_pos = reg_pos + asm_rel;
                // Only strip if inside the same statement (no ';' between register and asm)
                if !cur[reg_pos..asm_pos].contains(';') {
                    if let Some(end_rel) = cur[asm_pos..].find(')') {
                        let end_pos = asm_pos + end_rel + 1;
                        let mut next = String::with_capacity(cur.len());
                        next.push_str(&cur[..reg_pos]);
                        next.push_str(&cur[reg_pos + 9..asm_pos]);
                        next.push_str(&cur[end_pos..]);
                        cur = next;
                        continue;
                    }
                }
            }
            break;
        }
        out.push_str(&cur);
        out.push('\n');
    }
    out
}

/// Extract top-level `asm(".set NAME, VALUE...");` blocks into `extra_syms`
/// and remove them from the C source so x86_64 GAS doesn't emit GOTPCREL errors.
fn extract_set_directives(src: &str, extra_syms: &mut BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(src.len());
    let mut chars = src.char_indices().peekable();
    while let Some((idx, _)) = chars.next() {
        let rest = &src[idx..];
        if (idx == 0 || src.as_bytes()[idx - 1] == b'\n')
            && rest.starts_with("asm(\".set ")
        {
            if let Some(semi) = rest.find(");") {
                let block = &rest[..semi + 2];
                for part in block.split("\\n") {
                    if let Some(set_idx) = part.find(".set ") {
                        let assign = part[set_idx + 5..]
                            .trim()
                            .trim_end_matches(|c| c == '"' || c == ')' || c == ';');
                        if let Some((sym, val)) = assign.split_once(',') {
                            extra_syms
                                .insert(sym.trim().to_string(), val.trim().to_string());
                        }
                    }
                }
                // Advance iterator past this asm(...); block
                let target_end = idx + semi + 2;
                while let Some(&(next_i, _)) = chars.peek() {
                    if next_i >= target_end {
                        break;
                    }
                    chars.next();
                }
                continue;
            }
        }
        out.push(src[idx..].chars().next().unwrap());
    }
    out
}

/// Rewrite synchronous/armed DMA0..3 control register writes so `native_dma_exec*` runs.
fn is_dma_reg_ident(ident: &str) -> bool {
    let lower = ident.to_ascii_lowercase();
    lower.contains("dma")
        || matches!(
            ident,
            "D_040000B0" | "D_040000BC" | "D_040000C8" | "D_040000D4"
        )
}

fn rewrite_dma_writes(src: &str) -> String {
    let mut out = String::with_capacity(src.len() + 256);
    for line in src.lines() {
        let trimmed = line.trim();
        let mut injected: Option<String> = None;

        if trimmed.ends_with(';') && !trimmed.starts_with("//") && !trimmed.starts_with('*') {
            // Pattern 1: `<ident>[2] = ...;` or `<ident>[5] = ...;` (or `&=`, `|=`)
            for idx_str in ["[2]", "[5]"] {
                if let Some(pos) = trimmed.find(idx_str) {
                    let ident = trimmed[..pos].trim();
                    let is_valid_ident = !ident.is_empty()
                        && ident
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'_');
                    if is_valid_ident && is_dma_reg_ident(ident) {
                        let after = trimmed[pos + idx_str.len()..].trim_start();
                        if after.starts_with('=')
                            || after.starts_with("&=")
                            || after.starts_with("|=")
                        {
                            injected = Some(format!(
                                " native_dma_exec_ptr((uintptr_t)({ident}));"
                            ));
                            break;
                        }
                    }
                }
            }

            // Pattern 2: direct `*(...)0x040000XX = ...;` to DMA0..3 CNT/CNT_H
            if injected.is_none() && trimmed.starts_with('*') && trimmed.contains('=') {
                let lhs = trimmed.split('=').next().unwrap_or("");
                let ch = if lhs.contains("0x040000B8") || lhs.contains("0x040000BA") {
                    Some(0)
                } else if lhs.contains("0x040000C4") || lhs.contains("0x040000C6") {
                    Some(1)
                } else if lhs.contains("0x040000D0") || lhs.contains("0x040000D2") {
                    Some(2)
                } else if lhs.contains("0x040000DC") || lhs.contains("0x040000DE") {
                    Some(3)
                } else {
                    None
                };
                if let Some(ch) = ch {
                    injected = Some(format!(" native_dma_exec({ch});"));
                }
            }
        }

        out.push_str(line);
        if let Some(call) = injected {
            out.push_str(&call);
        }
        out.push('\n');
    }
    out
}

fn preprocess_decomp_file(
    src_path: &Path,
    dst_path: &Path,
    extra_syms: &mut BTreeMap<String, String>,
) -> String {
    let raw = fs::read_to_string(src_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", src_path.display()));
    let s1 = strip_register_asm(&raw);
    let s2 = extract_set_directives(&s1, extra_syms);
    let mut s3 = rewrite_dma_writes(&s2);

    // Fix 64-bit pointer-in-32bit-EWRAM-slot hazards for Name Entry & Options
    if src_path.ends_with("run_player_name_entry.c")
        || src_path.ends_with("run_player_battle_quote_entry.c")
        || src_path.ends_with("initialize_name_entry_ui.c")
        || src_path.ends_with("update_name_entry_from_keys.c")
    {
        s3 = s3
            .replace("void *name;", "u32 name;")
            .replace("*(s32 **)NAME_ENTRY_CURSOR_RAM", "((s32 *)(uintptr_t)*(u32 *)NAME_ENTRY_CURSOR_RAM)")
            .replace("*(s32 **)NAME_ENTRY_UP_ARROW_RAM", "((s32 *)(uintptr_t)*(u32 *)NAME_ENTRY_UP_ARROW_RAM)")
            .replace("*(s32 **)NAME_ENTRY_DOWN_ARROW_RAM", "((s32 *)(uintptr_t)*(u32 *)NAME_ENTRY_DOWN_ARROW_RAM)")
            .replace("*(u16 **)NAME_ENTRY_TEXT_BUFFER_RAM", "((u16 *)(uintptr_t)*(u32 *)NAME_ENTRY_TEXT_BUFFER_RAM)")
            .replace("extern u16 *gNameEntryTextBuffer asm(\"D_0202170C\");", "extern u32 gNameEntryTextBuffer asm(\"D_0202170C\");")
            .replace("gNameEntryTextBuffer = text_buffer;", "gNameEntryTextBuffer = (u32)(uintptr_t)text_buffer;")
            .replace("gNameEntryTextBuffer + gNameEntryTextPosition", "((u16 *)(uintptr_t)gNameEntryTextBuffer) + gNameEntryTextPosition")
            .replace("write_buffer_base = gNameEntryTextBuffer;", "write_buffer_base = (u16 *)(uintptr_t)gNameEntryTextBuffer;")
            .replace("u16 **text_buffer_address;", "u32 *text_buffer_address;")
            .replace("erase_buffer_base = *text_buffer_address;", "erase_buffer_base = (u16 *)(uintptr_t)*text_buffer_address;")
            .replace("asm volatile(\"\" : \"=r\"(space_character_carrier));\n        fill_or_space_value = space_character_carrier;", "fill_or_space_value = NAME_ENTRY_SPACE_CHARACTER;")
            .replace("asm volatile(\"\" : \"=r\"(space_character_carrier));\n                        fill_or_space_value = space_character_carrier;", "fill_or_space_value = NAME_ENTRY_SPACE_CHARACTER;");
    }

    // Fix 64-bit pointer-in-32bit-EWRAM-slot hazards and ARM inline asm in Field/Events
    if src_path.ends_with("run_field.c") {
        s3 = s3
            .replace("extern struct Actor *D_02032990;", "extern u32 D_02032990;")
            .replace("extern struct Actor *D_02032994;", "extern u32 D_02032994;")
            .replace("spawn_slot = &D_02032994;", "*(u32 *)0x02032994 = (u32)(uintptr_t)spawned;")
            .replace("spawn_slot = &D_02032990;", "*(u32 *)0x02032990 = (u32)(uintptr_t)spawned;")
            .replace("*spawn_slot = spawned;", "")
            .replace(
                "register volatile u32 *outgoing ;\n",
                "",
            )
            .replace("volatile u32 *outgoing ;\n", "")
            .replace(
                "        outgoing[0] = object_r0;\n        object_r0 = zero;\n        outgoing[1] = object_r0;\n        object_r0 = 8;\n        outgoing[2] = object_r0;\n        object_r1 = zero;\n        outgoing[3] = object_r1;\n        object_r0 = 0x4B;\n        object_r1 = 0xD;\n        spawned = ((void *(*)())CreateFieldActor)(object_r0, object_r1,\n            object_r2, object_r3);",
                "        spawned = CreateFieldActor(0x4B, 0xD, object_r2, object_r3, *(u8 *)(entity_r6 + 0x1C), 0, 8, 0);",
            )
            .replace(
                "asm volatile(\"mov %1, #0\\n\\tldrsh %0, [%0, %1]\" : \"+r\"(work), \"=r\"(first_zero));",
                "work = (u32)(s32)*(s16 *)(uintptr_t)work; first_zero = 0;",
            )
            .replace(
                "asm volatile(\"mov %1, #0\\n\\tldrsh %0, [%0, %1]\" : \"+r\"(work), \"=r\"(second_zero));",
                "work = (u32)(s32)*(s16 *)(uintptr_t)work; second_zero = 0;",
            );
    } else if src_path.ends_with("run_destroyed_zoid_repair_menu.c") {
        s3 = s3
            .replace(
                "s32 CreateSprite(s32, s32, s32, s32) asm(\"func_08094484\");",
                "s32 CreateSprite(s32, s32, s32, s32, s32, s32, s32, s32, s32) asm(\"func_08094484\");",
            )
            .replace(
                "void ConfigureDisplayWindows(s32, s32, s32, s32) asm(\"func_0809538C\");",
                "void ConfigureDisplayWindows(s32, s32, s32, s32, s32, s32, s32, s32) asm(\"func_0809538C\");",
            )
            .replace(
                "        asm volatile(\n            \"mov r0, #72\\n\\t\"\n            \"str r0, [sp, #0]\\n\\t\"\n            \"str r5, [sp, #4]\\n\\t\"\n            \"str r5, [sp, #8]\\n\\t\"\n            \"mov r0, #8\\n\\t\"\n            \"str r0, [sp, #12]\\n\\t\"\n            \"str r5, [sp, #16]\"\n            : : : \"r0\", \"r1\", \"memory\");\n        frame[2] = CreateSprite(\n            ({ register s32 arg asm(\"r0\") = 0x0821024C;\n               asm volatile(\"\" : \"+r\"(arg)); arg; }),\n            ({ register s32 arg asm(\"r1\") = 0x08210258;\n               asm volatile(\"\" : \"+r\"(arg)); arg; }),\n            0, 0xB8);",
                "        frame[2] = CreateSprite(0x0821024C, 0x08210258, 0, 0xB8, 72, 0, 0, 8, 0);",
            )
            .replace(
                "        asm volatile(\n            \"mov r4, #0\\n\\t\"\n            \"str r4, [sp, #0]\\n\\t\"\n            \"str r4, [sp, #4]\\n\\t\"\n            \"mov r0, #47\\n\\t\"\n            \"str r0, [sp, #8]\\n\\t\"\n            \"mov r0, #63\\n\\t\"\n            \"str r0, [sp, #12]\"\n            : \"=r\"(zero_r4) : : \"r0\", \"r1\", \"r2\", \"memory\");\n        ConfigureDisplayWindows(\n            ({ register s32 one asm(\"r0\") = 1;\n               asm volatile(\"\" : \"+r\"(one)); one; }),\n            ({ register s32 arg asm(\"r1\") = 0x20D0;\n               asm volatile(\"\" : \"+r\"(arg)); arg; }),\n            ({ register s32 arg asm(\"r2\") = 0x2858;\n               asm volatile(\"\" : \"+r\"(arg)); arg; }),\n            0);",
                "        zero_r4 = 0;\n        ConfigureDisplayWindows(1, 0x20D0, 0x2858, 0, 0, 0, 47, 63);",
            )
            .replace("            asm volatile(\"\" : : : \"r0\");\n", "");
    } else if src_path.ends_with("build_battle_action_candidates.c") {
        s3 = s3
            .replace("asm volatile(\"\" : \"=r\"(reserve_r4), \"=r\"(reserve_r5) : : \"r7\");", "")
            .replace("asm volatile(\"\" : : : \"r9\", \"sl\");", "");
    } else if src_path.ends_with("append_deck_command_catalog_rows.c") {
        s3 = s3
            .replace(
                "*(u8 **)command_name_address",
                "(u8 *)(uintptr_t)(*(u32 *)(uintptr_t)command_name_address)",
            )
            .replace(
                "*(u8 **)unknown_name_table",
                "(u8 *)(uintptr_t)(*(u32 *)(uintptr_t)unknown_name_table)",
            );
    } else if src_path.ends_with("update_player_field_actor_control.c") {
        s3 = s3
            .replace(
                "void SetSpriteAnimation(s32) asm(\"func_08094564\");",
                "void SetSpriteAnimation(s32, s32) asm(\"func_08094564\");",
            )
            .replace(
                "SetSpriteAnimation(sprite_address);",
                "SetSpriteAnimation(sprite_address, 2);",
            )
            .replace(
                "void RequestFieldActorPositionSwap(struct FieldActor *) asm(\"func_080AAE60\");",
                "void RequestFieldActorPositionSwap(struct FieldActor *, struct FieldActor *) asm(\"func_080AAE60\");",
            )
            .replace(
                "RequestFieldActorPositionSwap(actor);",
                "RequestFieldActorPositionSwap(actor, button_other);",
            );
    } else if src_path.ends_with("get_packed_field_map_cell_collision.c") {
        s3 = s3
            .replace(
                "u16 IsFieldTerrainBlockedForActorModel(u8) asm(\"func_080AB18C\");",
                "u16 IsFieldTerrainBlockedForActorModel(u8, u16) asm(\"func_080AB18C\");",
            )
            .replace(
                "return IsFieldTerrainBlockedForActorModel(model_id);",
                "return IsFieldTerrainBlockedForActorModel(model_id, *(u8 *)(uintptr_t)(map_base + cell_index));",
            );
    } else if src_path.ends_with("get_field_map_cell_collision_mask.c")
        || src_path.ends_with("update_field_actor_map_cell.c")
    {
        s3 = s3
            .replace(
                "extern u8 *gFieldMapCells asm(\"D_02032E94\");",
                "extern u32 gGameMode_u32 asm(\"D_02021690\");\nextern u32 gFieldMapCells_u32 asm(\"D_02032E94\");\n#define gFieldMapCells ((u8 *)(uintptr_t)gFieldMapCells_u32)",
            )
            .replace(
                "    if (gCurrentMapId == FIELD_MAP_PACKED_CELLS) {",
                "    if (gGameMode_u32 != 3u || !((gFieldMapCells_u32 >= 0x02000000u && gFieldMapCells_u32 < 0x02040000u) || (gFieldMapCells_u32 >= 0x08000000u && gFieldMapCells_u32 < 0x08800000u))) { actor->map_cell_value = 0; return; }\n    if (gCurrentMapId == FIELD_MAP_PACKED_CELLS) {",
            )
            .replace(
                "    if (gCurrentMapId != FIELD_MAP_ACTOR_MODEL_TERRAIN) {",
                "    if (!((gFieldMapCells_u32 >= 0x02000000u && gFieldMapCells_u32 < 0x02040000u) || (gFieldMapCells_u32 >= 0x08000000u && gFieldMapCells_u32 < 0x08800000u))) return 0;\n    if (gCurrentMapId != FIELD_MAP_ACTOR_MODEL_TERRAIN) {",
            );
    } else if src_path.ends_with("update_field_actor_sprite_positions.c") {
        s3 = s3
            .replace(
                "actor->sprite->",
                "((struct FieldActorSpriteOffsetView *)(uintptr_t)actor->sprite)->",
            )
            .replace(
                "actor->secondary_sprite->",
                "((struct FieldActorSpriteOffsetView *)(uintptr_t)actor->secondary_sprite)->",
            );
    } else if src_path.ends_with("update_field_actor_target_movement.c") {
        s3 = s3.replace("FIELD_ACTOR_FIELD(actor, u8 **, ", "FIELD_ACTOR_FIELD(actor, u32 *, ");
    } else if src_path.ends_with("update_field_actor_commands.c") {
        s3 = s3
            .replace("FIELD_ACTOR_FIELD(actor, void **, ", "FIELD_ACTOR_FIELD(actor, u32 *, ")
            .replace("temp_r0_20 = CreateSpriteFromTable_4((M2C_UNK)descriptor_ip, sprite_resource_id,\n                                         animation_id, call_x);",
                     "temp_r0_20 = CreateSpriteFromTable((M2C_UNK)descriptor_ip, sprite_resource_id, animation_id, call_x, (s32)(var_r0_10 << 8) >> 0x10, FIELD_ACTOR_FIELD(actor, u8 *, actor_id) * 0x10, FIELD_ACTOR_FIELD(actor, u8 *, actor_id), 0x4410D0, command_base);")
            .replace("asm volatile(\"str %0, [sp, #0]\" : \"+r\"(stack_r0) : : \"memory\");\n", "")
            .replace("asm volatile(\"str %0, [sp, #4]\" : \"+r\"(stack_r0) : : \"memory\");\n", "")
            .replace("asm volatile(\"str %0, [sp, #8]\" : \"+r\"(stack_r0) : : \"memory\");\n", "")
            .replace("asm volatile(\"str %0, [sp, #12]\" : \"+r\"(stack_r0) : : \"memory\");\n", "")
            .replace("asm volatile(\"str %0, [sp, #16]\" : \"+r\"(stack_r0) : : \"memory\");\n", "");
    } else if src_path.ends_with("move_event_camera.c") {
        s3 = s3.replace(
            "asm volatile(\"ldrb %0, [%1]\"\n                   : \"=r\"(current_step)\n                   : \"r\"(current_step_ptr));",
            "current_step = *current_step_ptr;",
        );
    } else if src_path.ends_with("queue_pilot_portrait_graphics.c") {
        s3 = s3
            .replace("BiosLz77ToWram(*(void **)portrait_resource", "BiosLz77ToWram(*(u32 *)portrait_resource")
            .replace("BiosLz77ToWram(*(void **)(portrait_resource + 4)", "BiosLz77ToWram(*(u32 *)(portrait_resource + 4)")
            .replace("alt_value = *(void **)alt_offset;", "alt_value = (void *)(uintptr_t)*(u32 *)alt_offset;");
    } else if src_path.ends_with("draw_window_text.c") {
        s3 = s3.replace(
            "                                            asm volatile(\n                                                \".macro blt target\\n\\t\"\n                                                \".purgem blt\\n\\t\"\n                                                \".short 0xdbd3\\n\\t\"\n                                                \".endm\");\n",
            "",
        );
    } else if src_path.ends_with("set_sprite_animation.c") {
        s3 = s3.replace(
            "    s32 zero = 0;\n",
            "    if (!sprite) return;\n    s32 zero = 0;\n",
        );
    } else if src_path.ends_with("update_field_actor_sprite_positions.c") {
        s3 = s3.replace(
            "if ((actor->flags & FIELD_ACTOR_ACTIVE) != 0) {",
            "if ((actor->flags & FIELD_ACTOR_ACTIVE) != 0 && actor->sprite != 0) {",
        );
    } else if src_path.ends_with("append_player_pilot_selection_rows.c") {
        s3 = s3.replace(
            "asm volatile(\"add %0, %1, %0\"\n                         : \"+r\"(selection_slot_address)\n                         : \"r\"((u32)selection_index));",
            "selection_slot_address += (u32)selection_index;",
        );
    } else if src_path.ends_with("build_team_first_player_pilot_selection.c") {
        s3 = s3
            .replace(
                "asm volatile(\"ldrb %0, [%0]\" : \"+r\"(address));",
                "address = *(u8 *)address;",
            )
            .replace(
                "asm volatile(\"asr %0, %1, #16\"\n                                     : \"=r\"(prefix_limit)\n                                     : \"r\"(prefix_shift));",
                "prefix_limit = (s32)prefix_shift >> 16;",
            )
            .replace(
                "asm volatile(\"asr %0, %1, #16\"\n                                 : \"=r\"(final_prefix)\n                                 : \"r\"(prefix_shift));",
                "final_prefix = (s32)prefix_shift >> 16;",
            );
    } else if src_path.ends_with("run_player_status_menu.c") {
        s3 = s3.replace("static inline static ", "static inline ");
    } else if src_path.ends_with("update_left_battle_gauge_sprite.c") {
        s3 = s3
            .replace("struct BattleGaugeSpriteView *unit_sprite;", "u32 unit_sprite;")
            .replace(
                "struct BattleGaugeSpriteView *unit_sprite = gauge_sprite->unit_sprite;",
                "struct BattleGaugeSpriteView *unit_sprite = (struct BattleGaugeSpriteView *)(uintptr_t)gauge_sprite->unit_sprite;",
            );
    } else if src_path.ends_with("update_right_battle_gauge_sprite.c") {
        s3 = s3
            .replace(
                "u8 pad[0x20];\n    struct LinkedUnitSpriteView *unit_sprite;",
                "u8 pad[0x20];\n    u32 unit_sprite;",
            )
            .replace(
                "unit_sprite = gauge_sprite->unit_sprite;",
                "unit_sprite = (struct LinkedUnitSpriteView *)(uintptr_t)gauge_sprite->unit_sprite;",
            );
    } else if src_path.ends_with("initialize_field_bg3_scanline_event.c") {
        s3 = s3
            .replace(
                "extern void InsertScanlineEvent(void) asm(\"func_80925A4\");",
                "extern void InsertScanlineEvent(uintptr_t) asm(\"func_80925A4\");",
            )
            .replace(
                "InsertScanlineEvent();",
                "InsertScanlineEvent((uintptr_t)scanline_event);",
            );
    } else if src_path.ends_with("edit_player_deck_commands.c") {
        s3 = s3.replace(
            "asm volatile(\"add %0, %1, %0\"\n                         : \"+r\"(catalog_order) : \"r\"(catalog_index));",
            "catalog_order += catalog_index;",
        );
    } else if src_path.ends_with("event_show_world_map_structure_appearance.c") {
        s3 = s3
            .replace(
                "appearance_sprites_check->dust->flags",
                "((struct WorldMapStructureSpriteOffsetView *)(uintptr_t)appearance_sprites_check->dust)->flags",
            )
            .replace(
                "((struct WorldMapStructureAppearanceSprites *)0x02031940)->dust->flags",
                "((struct WorldMapStructureSpriteOffsetView *)(uintptr_t)((struct WorldMapStructureAppearanceSprites *)0x02031940)->dust)->flags",
            )
            .replace(
                "appearance_sprites_base->structure->flags",
                "((struct WorldMapStructureSpriteOffsetView *)(uintptr_t)appearance_sprites_base->structure)->flags",
            )
            .replace(
                "appearance_sprites_for_wait->structure->flags",
                "((struct WorldMapStructureSpriteOffsetView *)(uintptr_t)appearance_sprites_for_wait->structure)->flags",
            );
    } else if src_path.ends_with("append_string.c") {
        s3 = s3
            .replace(
                "M2C_UNK CopyString(u8 *) asm(\"func_80ED128\");",
                "M2C_UNK CopyString(u8 *, u8 *) asm(\"func_80ED128\");",
            )
            .replace(
                "u8 *AppendString(u8 *destination) asm(\"func_08099F5C\");",
                "u8 *AppendString(u8 *destination, u8 *source) asm(\"func_08099F5C\");",
            )
            .replace(
                "u8 *AppendString(u8 *destination) {",
                "u8 *AppendString(u8 *destination, u8 *source) {",
            )
            .replace(
                "CopyString(terminator);",
                "CopyString(terminator, source);",
            );
    } else if src_path.ends_with("event_remove_world_map_structure.c") {
        s3 = s3
            .replace(
                "extern void *gWorldMapStructureSprite asm(\"D_020314A0\");",
                "extern u32 gWorldMapStructureSprite_u32 asm(\"D_020314A0\");",
            )
            .replace(
                "if (gWorldMapStructureSprite != 0) {\n        DestroySprite(gWorldMapStructureSprite);\n        gWorldMapStructureSprite = 0;",
                "if (gWorldMapStructureSprite_u32 != 0) {\n        DestroySprite((void *)(uintptr_t)gWorldMapStructureSprite_u32);\n        gWorldMapStructureSprite_u32 = 0;",
            );
    } else if src_path.ends_with("draw_player_zoid_team_details.c") {
        s3 = s3
            .replace(
                "void DestroySprite(void) asm(\"func_08094554\");",
                "void DestroySprite(void *) asm(\"func_08094554\");",
            )
            .replace(
                "DestroySprite();",
                "DestroySprite((void *)(uintptr_t)*(u32 *)gTeamDetailSizeSprite);",
            )
            .replace(
                "*(void **)gTeamDetailSizeSprite =",
                "*(u32 *)gTeamDetailSizeSprite = (u32)(uintptr_t)",
            )
            .replace(
                "*(void **)gTeamDetailSizeSprite",
                "((void *)(uintptr_t)*(u32 *)gTeamDetailSizeSprite)",
            );
    } else if src_path.ends_with("remove_player_zoid.c") {
        s3 = s3
            .replace(
                "void DetachPlayerPilotFromZoid(void) asm(\"func_080E700C\");",
                "void DetachPlayerPilotFromZoid(s32) asm(\"func_080E700C\");",
            )
            .replace(
                "DetachPlayerPilotFromZoid();",
                "DetachPlayerPilotFromZoid(M2C_FIELD(zoid_record, u8 *, PLAYER_ZOID_OFFSET(pilot_slot)));",
            );
    } else if src_path.ends_with("invalidate_save_blocks.c") {
        s3 = s3
            .replace(
                "void WriteSramWithRetries(s32, s32, s32) asm(\"func_080ECCE4\");",
                "void WriteSramWithRetries(s32, s32, s32, s32) asm(\"func_080ECCE4\");",
            )
            .replace(
                "WriteSramWithRetries(0, block_address, 1);",
                "WriteSramWithRetries(0, block_address, 1, 0);",
            );
    } else if src_path.ends_with("apply_battle_passive_equipment_effects.c") {
        s3 = s3
            .replace(
                "s32 ApplyBattleEquipmentEffects(void *, s32, s32, s32) asm(\"func_080BEE04\");",
                "s32 ApplyBattleEquipmentEffects(void *, s32, s32, s32, s32) asm(\"func_080BEE04\");",
            )
            .replace(
                "ApplyBattleEquipmentEffects(call_item, call_side, call_unit, call_equipment_slot);",
                "ApplyBattleEquipmentEffects(call_item, call_side, call_unit, call_equipment_slot, 0);",
            );
    } else if src_path.ends_with("initialize_serial_link_driver.c") {
        s3 = s3.replace(
            "(struct SerialLinkPacket *)buffer_cursor",
            "(u32)(uintptr_t)buffer_cursor",
        );
    } else if src_path.ends_with("recalculate_battle_unit_stats.c") {
        s3 = s3
            .replace(
                "CalculateZoidDerivedStats(void *, void *, s32)",
                "CalculateZoidDerivedStats(void *, void *)",
            )
            .replace(
                "CalculateZoidDerivedStats(unit, pilot, auxiliary_pilot);",
                "CalculateZoidDerivedStats(unit, pilot);",
            );
    } else if src_path.ends_with("recalculate_zoid_stats.c") {
        s3 = s3
            .replace(
                "M2C_UNK LoadZoidBaseStats() asm(\"func_80E5538\");",
                "M2C_UNK LoadZoidBaseStats(void *) asm(\"func_80E5538\");",
            )
            .replace("LoadZoidBaseStats();", "LoadZoidBaseStats(zoid);")
            .replace(
                "CalculateZoidDerivedStats(void *, s32, s32)",
                "CalculateZoidDerivedStats(void *, s32)",
            )
            .replace(
                "CalculateZoidDerivedStats(zoid, pilot, 0);",
                "CalculateZoidDerivedStats(zoid, pilot);",
            );
    } else if src_path.ends_with("service_link_control_requests.c") {
        s3 = s3
            .replace(
                "extern void InitializeSerialLinkDriver(s32) asm(\"func_08093008\");",
                "extern void InitializeSerialLinkDriver(void) asm(\"func_08093008\");",
            )
            .replace(
                "InitializeSerialLinkDriver(gDma3Registers[2]);",
                "InitializeSerialLinkDriver();",
            );
    } else if src_path.ends_with("load_world_overview_map_graphics.c") {
        s3 = s3
            .replace(
                "            asm volatile(\"add %0, %1, %2\"\n                         : \"=r\"(dma_destination)\n                         : \"r\"(character_block_offset), \"r\"(vram_base));",
                "            dma_destination = character_block_offset + vram_base;",
            )
            .replace(
                "        asm volatile(\"add %0, %1, %0\"\n                     : \"+r\"(vram_base)\n                     : \"r\"(screen_block_offset));",
                "        vram_base += screen_block_offset;",
            )
            .replace(
                "                    asm volatile(\"add %0, %1, %0\"\n                                 : \"+r\"(address)\n                                 : \"r\"(row_chunk));",
                "                    address += row_chunk;",
            )
            .replace(
                "                    asm volatile(\"add %0, %1, %0\"\n                                 : \"+r\"(address)\n                                 : \"r\"(row_word));",
                "                    address += row_word;",
            )
            .replace(
                "                    asm volatile(\"add %0, %1, %0\"\n                                 : \"+r\"(address)\n                                 : \"r\"(tilemap_screen_block_offset));",
                "                    address += tilemap_screen_block_offset;",
            )
            .replace(
                "                    asm volatile(\"add %0, %1, %2\"\n                                 : \"=r\"(value)\n                                 : \"r\"(column), \"r\"(row16));",
                "                    value = column + row16;",
            );
    } else if src_path.ends_with("refresh_scrolling_text_window.c") {
        s3 = s3.replace(
            "text_cursor = *(u8 **)gScrollingTextSource;",
            "text_cursor = (u8 *)(uintptr_t)*(u32 *)gScrollingTextSource;",
        );
    }

    if src_path.to_string_lossy().contains("/events/commands/") {
        s3 = s3
            .replace("extern void *gEventScriptStarts[];", "extern u32 gEventScriptStarts[];")
            .replace("*(s32 **)0x020314A0 =", "*(u32 *)0x020314A0 = (u32)(uintptr_t)")
            .replace("*(struct FieldActor **)0x02032990 =", "*(u32 *)0x02032990 = (u32)(uintptr_t)")
            .replace("*(void **)0x02032990 =", "*(u32 *)0x02032990 = (u32)(uintptr_t)")
            .replace("*(void **)0x02032994 =", "*(u32 *)0x02032994 = (u32)(uintptr_t)")
            .replace("*(u8 **)0x02032990", "((u8 *)(uintptr_t)*(u32 *)0x02032990)")
            .replace("void **portrait_sprite_address = (void **)0x02031744;", "u32 *portrait_sprite_address = (u32 *)0x02031744;")
            .replace("DestroySprite(*portrait_sprite_address);", "DestroySprite((void *)(uintptr_t)*portrait_sprite_address);")
            .replace("*(s32 **)0x020314A0", "((s32 *)(uintptr_t)*(u32 *)0x020314A0)")
            .replace("*(struct FieldActor **)FIELD_CONTROLLED_ACTOR_POINTER_RAM", "((struct FieldActor *)(uintptr_t)*(u32 *)FIELD_CONTROLLED_ACTOR_POINTER_RAM)")
            .replace("*(struct FieldActor **)0x02032990", "((struct FieldActor *)(uintptr_t)*(u32 *)0x02032990)")
            .replace("*(struct S **)0x02032990", "((struct S *)(uintptr_t)*(u32 *)0x02032990)")
            .replace("*(s32 **)offset", "((s32 *)(uintptr_t)*(u32 *)offset)")
            .replace("*(struct EventActorConditionCommand **)offset", "((struct EventActorConditionCommand *)(uintptr_t)*(u32 *)offset)")
            .replace("*(struct EventPlayerRectCommand **)offset", "((struct EventPlayerRectCommand *)(uintptr_t)*(u32 *)offset)")
            .replace("*(struct EventFieldActorBehaviorCommand **)offset", "((struct EventFieldActorBehaviorCommand *)(uintptr_t)*(u32 *)offset)")
            .replace("*(u8 **)offset", "((u8 *)(uintptr_t)*(u32 *)offset)")
            .replace("*(u8 *)((s32)*cursor + 1)", "*((u8 *)*cursor + 1)");
    }

    let mut final_src = String::with_capacity(s3.len() + 64);
    final_src.push_str("#include <stdint.h>\nvoid native_dma_exec(int channel);\nvoid native_dma_exec_ptr(uintptr_t reg_base);\n");
    final_src.push_str(&s3);

    fs::create_dir_all(dst_path.parent().unwrap()).unwrap();
    fs::write(dst_path, &final_src).unwrap();
    final_src
}

fn parse_symbols_ld(path: &Path) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let txt = fs::read_to_string(path).unwrap();
    for line in txt.lines() {
        let no_comment = line.split("/*").next().unwrap().trim();
        if no_comment.is_empty() || !no_comment.contains('=') {
            continue;
        }
        let no_semi = no_comment.trim_end_matches(';').trim();
        if let Some((k, v)) = no_semi.split_once('=') {
            map.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    map
}

fn collect_hex_data_symbols(src: &str, out: &mut BTreeMap<String, String>) {
    let bytes = src.as_bytes();
    let mut i = 0;
    while i + 10 <= bytes.len() {
        if bytes[i] == b'D' && bytes[i + 1] == b'_' {
            // Check D_0[0-9A-Fa-f]{7}
            let tail = &bytes[i + 2..i + 10];
            if tail.iter().all(|b| b.is_ascii_hexdigit()) {
                let prev_ok = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
                let next_ok = i + 10 == bytes.len()
                    || !(bytes[i + 10].is_ascii_alphanumeric() || bytes[i + 10] == b'_');
                if prev_ok && next_ok {
                    let sym = std::str::from_utf8(&bytes[i..i + 10]).unwrap();
                    let val = format!("0x{}", &sym[2..]);
                    out.entry(sym.to_string()).or_insert(val);
                    i += 10;
                    continue;
                }
            }
        }
        i += 1;
    }
}

/// Strip C `/* ... */` and `// ...` comments for reliable declaration scanning.
fn strip_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let b = src.as_bytes();
    let mut i = 0;
    let mut in_str = false;
    while i < b.len() {
        if in_str {
            out.push(b[i] as char);
            if b[i] == b'\\' && i + 1 < b.len() {
                i += 1;
                out.push(b[i] as char);
            } else if b[i] == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if b[i] == b'"' {
            in_str = true;
            out.push('"');
            i += 1;
        } else if i + 1 < b.len() && b[i] == b'/' && b[i + 1] == b'*' {
            i += 2;
            while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(b.len());
            out.push(' ');
        } else if i + 1 < b.len() && b[i] == b'/' && b[i + 1] == b'/' {
            i += 2;
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else {
            out.push(b[i] as char);
            i += 1;
        }
    }
    out
}

/// Detect the actual ELF symbol emitted by a `.c` file for a given function name.
fn detect_defined_symbol(src: &str, func_name: &str) -> Option<String> {
    let cleaned = strip_comments(src);
    // Drop preprocessor directives, including backslash-continued macro bodies,
    // so a trailing `} while (0)` from a macro is not mistaken for a prefix.
    let mut kept: Vec<&str> = Vec::new();
    let mut in_directive = false;
    for l in cleaned.lines() {
        if in_directive || l.trim_start().starts_with('#') {
            in_directive = l.trim_end().ends_with('\\');
            continue;
        }
        kept.push(l);
    }
    let collapsed = kept.join("\n").replace('\n', " ");
    let pattern = format!("{func_name}(");
    let mut search_from = 0;
    let mut has_plain_def = false;
    while let Some(rel_idx) = collapsed[search_from..].find(&pattern) {
        let idx = search_from + rel_idx;
        let prev_ok = idx == 0
            || !(collapsed.as_bytes()[idx - 1].is_ascii_alphanumeric()
                || collapsed.as_bytes()[idx - 1] == b'_');
        if prev_ok {
            // Check backwards to start of statement (`;` or `{` or `}`)
            let stmt_start = collapsed[..idx]
                .rfind(|c| c == ';' || c == '{' || c == '}')
                .map(|p| p + 1)
                .unwrap_or(0);
            let prefix = collapsed[stmt_start..idx].trim();
            let first_tok = prefix.split_whitespace().next().unwrap_or("");
            if !prefix.starts_with("extern ")
                && !prefix.contains('=')
                && !prefix.contains('(')
                && !prefix.is_empty()
                && !matches!(first_tok, "if" | "else" | "while" | "for" | "switch" | "return" | "case")
            {
                // Find end of this declaration/signature (`;` or `{`)
                if let Some(rel_end) = collapsed[idx..].find(|c| c == ';' || c == '{') {
                    let sig = &collapsed[idx..idx + rel_end];
                    let delim = collapsed.as_bytes()[idx + rel_end];
                    if let Some(asm_pos) = sig.find("asm(\"") {
                        if let Some(end_q) = sig[asm_pos + 5..].find('"') {
                            return Some(sig[asm_pos + 5..asm_pos + 5 + end_q].to_string());
                        }
                    }
                    if delim == b'{' {
                        has_plain_def = true;
                    }
                }
            }
        }
        search_from = idx + pattern.len();
    }
    if has_plain_def {
        Some(func_name.to_string())
    } else {
        None
    }
}

/// Tests optimise the Rust (mostly for the ROM interpreter), but the game's C stays
/// unoptimised in debug builds so that it behaves as it always has.
fn new_c_build() -> cc::Build {
    let mut build = cc::Build::new();
    if env::var("PROFILE").as_deref() == Ok("debug") {
        build.opt_level(0);
    }
    build
}

fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let decomp_dir = manifest_dir.join("vendor/ZoidsLegacyDecomp");
    let shims_dir = manifest_dir.join("native_shims");

    println!("cargo:rerun-if-changed=native_shims");
    println!("cargo:rerun-if-changed=build.rs");
    // Directories are watched recursively, so this also catches header-only edits.
    println!("cargo:rerun-if-changed={}", decomp_dir.join("src").display());

    // 1. Copy and patch headers into OUT_DIR/decomp_tools and OUT_DIR/decomp_src
    let tools_out = out_dir.join("decomp_tools");
    let src_out = out_dir.join("decomp_src");
    copy_dir_headers(&decomp_dir.join("tools"), &tools_out);
    copy_dir_headers(&decomp_dir.join("src"), &src_out);

    let mut symbols = parse_symbols_ld(&decomp_dir.join("symbols.ld"));

    // 2. Preprocess selected Milestone 1 decomp .c files
    let mut preprocessed_c_files = Vec::new();
    let mut compiled_sources_text: Vec<(String, String)> = Vec::new();

    for rel in DECOMP_M1_SOURCES {
        let src_path = decomp_dir.join("src").join(rel);
        let dst_path = src_out.join(rel);
        println!("cargo:rerun-if-changed={}", src_path.display());
        let txt = preprocess_decomp_file(&src_path, &dst_path, &mut symbols);
        collect_hex_data_symbols(&txt, &mut symbols);
        compiled_sources_text.push((format!("src/{rel}"), txt));
        preprocessed_c_files.push(dst_path);
    }

    // Also scan native_shims/*.c for defined symbols & D_0xxxxxxx references
    let shim_files = [
        "gba_hardware.h",
        "native_bridge.c",
        "bios_shims.c",
        "task_scheduler.c",
        "native_overrides.c",
        "sram_and_menus.c",
    ];
    let mut shim_texts = Vec::new();
    for f in &shim_files {
        let p = shims_dir.join(f);
        println!("cargo:rerun-if-changed={}", p.display());
        if f.ends_with(".c") {
            let txt = fs::read_to_string(&p).unwrap();
            collect_hex_data_symbols(&txt, &mut symbols);
            shim_texts.push(txt);
        }
    }

    // 3. Parse source-map.csv to build function aliases (func_08X <-> func_8X <-> FuncName)
    //    and native_lookup_rom_func(u32) dispatch table.
    let source_map_txt = fs::read_to_string(decomp_dir.join("source-map.csv")).unwrap();
    let mut compiled_file_map: BTreeMap<String, String> = BTreeMap::new();
    for (rel, txt) in &compiled_sources_text {
        compiled_file_map.insert(rel.clone(), txt.clone());
    }
    let all_shims_joined = shim_texts.join("\n");

    let mut func_aliases: BTreeMap<String, String> = BTreeMap::new();
    let mut rom_table_entries: BTreeMap<u32, String> = BTreeMap::new();

    for line in source_map_txt.lines().skip(1) {
        let cols: Vec<&str> = line.split(',').collect();
        if cols.len() < 6 {
            continue;
        }
        let cur_path = cols[1].trim();
        let rom_start_str = cols[3].trim();
        let funcs_str = cols[5].trim();
        let rom_addr = u32::from_str_radix(rom_start_str.trim_start_matches("0x"), 16).ok();

        let source_txt_opt = compiled_file_map.get(cur_path).map(|s| s.as_str());
        for (idx, fn_name) in funcs_str
            .split(';')
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.starts_with("inline_fn"))
            .enumerate()
        {
            // Check if defined in native_shims or in compiled decomp file
            let defined_in_shim = detect_defined_symbol(&all_shims_joined, fn_name);
            let defined_in_decomp = source_txt_opt.and_then(|t| detect_defined_symbol(t, fn_name));
            let defined_sym = defined_in_shim.or(defined_in_decomp);

            if let Some(target_sym) = defined_sym {
                if target_sym != fn_name {
                    func_aliases.insert(fn_name.to_string(), target_sym.clone());
                }
                if idx == 0 {
                    if let Some(addr) = rom_addr {
                        let f8 = format!("func_{addr:08X}");
                        let f7 = format!("func_{addr:X}");
                        if target_sym != f8 {
                            func_aliases.insert(f8, target_sym.clone());
                        }
                        if target_sym != f7 {
                            func_aliases.insert(f7, target_sym.clone());
                        }
                        rom_table_entries.insert(addr, target_sym.clone());
                    }
                }
            }
        }
    }

    // Add well-known multi-function entry points from shims & decomp into rom_table_entries
    // and ensure 7-digit/8-digit func_ aliases exist for any defined func_08xxxxxx in shims/decomp.
    let mut all_defined_func08 = BTreeSet::new();
    for (_, txt) in &compiled_sources_text {
        collect_func08_defs(txt, &mut all_defined_func08);
        collect_labelled_func08_defs(txt, &mut all_defined_func08);
    }
    collect_func08_defs(&all_shims_joined, &mut all_defined_func08);

    for f8 in &all_defined_func08 {
        if let Ok(addr) = u32::from_str_radix(f8.trim_start_matches("func_"), 16) {
            let f7 = format!("func_{addr:X}");
            if f7 != *f8 {
                func_aliases.entry(f7).or_insert_with(|| f8.clone());
            }
            rom_table_entries.entry(addr).or_insert_with(|| f8.clone());
        }
    }

    // Also add 8-digit alias for any 7-digit func_8xxxxxx defined in shims/decomp
    // (handled above since all shims & decomp use 8-digit func_08xxxxxx on definitions).
    // Check explicit multi-entry addresses used by CallFunctionR* or StartTask:
    let explicit_entries: &[(u32, &str)] = &[
        (0x08092554, "func_08092554"), // NoOp
        (0x08092558, "func_08092558"), // InitHBlankCallbacks
        (0x08092C9C, "func_08092C9C"), // RunTaskSlot1
        (0x08092CA8, "func_08092CA8"), // RunTaskSlot2
        (0x08092CB4, "func_08092CB4"), // RunTaskSlot3
        (0x08092CC0, "func_08092CC0"), // RunTaskSlot4
        (0x08092CCC, "func_08092CCC"), // RunTaskSlot5
        (0x08092CD8, "func_08092CD8"), // RunTaskSlot6
        (0x08092CE4, "func_08092CE4"), // RunTaskSlot7
        (0x08092CF0, "func_08092CF0"), // RunTaskSlot8
        (0x08092CFC, "func_08092CFC"), // RunTaskSlot9
        (0x08092D08, "func_08092D08"), // RunTaskSlot10
        (0x08092D14, "func_08092D14"), // RunTaskSlot11
        (0x08092D80, "func_08092D80"), // RunIdleTask
        (0x08092E94, "func_08092E94"), // StartMusicPlayerPlayback
        (0x08092FD0, "func_08092FD0"), // RequestAudioVSyncState
        (0x08094110, "WriteSaveBlock6"),
        (0x0809A0B0, "func_0809A0B0"), // RunGameStateMachine
        (0x080ECBBC, "func_080ECBBC"), // WriteSram
    ];
    for (addr, sym) in explicit_entries {
        rom_table_entries.insert(*addr, (*sym).to_string());
        let f8 = format!("func_{addr:08X}");
        let f7 = format!("func_{addr:X}");
        if f8 != *sym {
            func_aliases.entry(f8).or_insert_with(|| (*sym).to_string());
        }
        if f7 != *sym {
            func_aliases.entry(f7).or_insert_with(|| (*sym).to_string());
        }
    }

    // 4. Write implicit linker script OUT_DIR/gba_symbols.ld
    let ld_path = out_dir.join("gba_symbols.ld");
    let mut ld_content = String::new();
    ld_content.push_str("/* Auto-generated GBA absolute memory symbols & function aliases */\n");
    for (sym, val) in &symbols {
        ld_content.push_str(&format!("{sym} = {val};\n"));
    }
    for (alias, target) in &func_aliases {
        if !symbols.contains_key(alias) {
            ld_content.push_str(&format!("{alias} = {target};\n"));
        }
    }
    fs::write(&ld_path, ld_content).unwrap();

    // 4b. Static safety checks on preprocessed decomp sources & shims
    run_static_porting_checks(&compiled_sources_text, &shim_texts, &src_out, &func_aliases);

    // 5. Write OUT_DIR/rom_func_table.c
    let rom_table_path = out_dir.join("rom_func_table.c");
    let mut table_src = String::new();
    table_src.push_str("#include <stdint.h>\n#include <stddef.h>\n\n");
    let mut declared = BTreeSet::new();
    for sym in rom_table_entries.values() {
        if declared.insert(sym.clone()) {
            table_src.push_str(&format!("extern void {sym}(void);\n"));
        }
    }
    table_src.push_str("\nvoid *native_lookup_rom_func(uint32_t rom_addr) {\n");
    table_src.push_str("    uint32_t addr = rom_addr & ~1u;\n");
    table_src.push_str("    switch (addr) {\n");
    for (addr, sym) in &rom_table_entries {
        table_src.push_str(&format!("    case 0x{addr:08X}u: return (void *){sym};\n"));
    }
    table_src.push_str("    default: return NULL;\n");
    table_src.push_str("    }\n}\n");
    fs::write(&rom_table_path, table_src).unwrap();

    // 6. Compile native shims + preprocessed decomp C files into a single archive
    //    so all mutual references resolve cleanly in one static library.
    let mut shims_build = new_c_build();
    shims_build
        .include(&shims_dir)
        .file(shims_dir.join("native_bridge.c"))
        .file(shims_dir.join("bios_shims.c"))
        .file(shims_dir.join("task_scheduler.c"))
        .file(shims_dir.join("native_overrides.c"))
        .file(shims_dir.join("sram_and_menus.c"))
        .file(&rom_table_path)
        .flag("-std=gnu11")
        .flag("-O2")
        .flag("-fPIC")
        .flag("-Wall")
        .flag("-Wextra");
    let shim_objs = shims_build.compile_intermediates();

    let mut decomp_build = new_c_build();
    decomp_build
        .include(&tools_out)
        .include(&src_out)
        .flag("-std=gnu89")
        .flag("-fpermissive")
        .flag("-Wno-int-conversion")
        .flag("-O2")
        .flag("-fPIC")
        .flag("-w");
    for file in &preprocessed_c_files {
        decomp_build.file(file);
    }
    let decomp_objs = decomp_build.compile_intermediates();

    let mut combined = new_c_build();
    for obj in shim_objs.iter().chain(decomp_objs.iter()) {
        combined.object(obj);
    }
    combined.compile("zoids_native");

    println!("cargo:rustc-link-lib=m");
    println!("cargo:rustc-link-arg=-Wl,{}", ld_path.display());
}

/// Functions labelled by a prototype (`void F(void) asm("func_08...");`) and
/// defined later in the same file, which the source map only lists by address
/// when they are first in their file.
fn collect_labelled_func08_defs(src: &str, out: &mut BTreeSet<String>) {
    let cleaned = strip_comments(src);
    for statement in cleaned.split(';') {
        let Some(label) = statement.find("asm(\"func_08") else { continue };
        let head = &statement[..label];
        let Some(open) = head.find('(') else { continue };
        let name = head[..open]
            .trim_end()
            .rsplit(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .next()
            .unwrap_or("");
        if name.is_empty() || detect_defined_symbol(src, name).is_none() {
            continue;
        }
        if let Some(end) = statement[label + 5..].find('"') {
            out.insert(statement[label + 5..label + 5 + end].to_string());
        }
    }
}

fn collect_func08_defs(src: &str, out: &mut BTreeSet<String>) {
    for line in src.lines() {
        let t = line.trim();
        if t.starts_with("extern ") || t.ends_with(';') {
            continue;
        }
        if let Some(pos) = t.find("asm(\"func_08") {
            if let Some(end) = t[pos + 5..].find('"') {
                out.insert(t[pos + 5..pos + 5 + end].to_string());
            }
        }
    }
}

fn canonicalize_func_sym(sym: &str, func_aliases: &BTreeMap<String, String>) -> String {
    let mut s = sym.to_string();
    if let Some(hex) = s.strip_prefix("func_8") {
        if hex.len() == 7 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            s = format!("func_08{hex}");
        }
    }
    if let Some(mapped) = func_aliases.get(&s) {
        return mapped.clone();
    }
    s
}

fn count_c_params(param_str: &str) -> Option<usize> {
    let trimmed = param_str.trim();
    if trimmed.is_empty() || trimmed == "void" {
        return Some(0);
    }
    let mut count = 1usize;
    let mut depth = 0i32;
    for ch in trimmed.chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => count += 1,
            _ => {}
        }
    }
    if depth != 0 {
        None
    } else {
        Some(count)
    }
}

fn find_matching_paren(bytes: &[u8], open_idx: usize) -> Option<usize> {
    let mut depth = 0i32;
    for i in open_idx..bytes.len() {
        match bytes[i] {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

fn scan_func_sigs(
    src: &str,
    func_aliases: &BTreeMap<String, String>,
    defs: &mut BTreeMap<String, (usize, String)>,
    decls: &mut Vec<(String, String, String, usize, bool)>,
    file_label: &str,
) {
    let cleaned = strip_comments(src);
    let no_pp: String = cleaned
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    let collapsed = no_pp.replace('\n', " ");
    let bytes = collapsed.as_bytes();

    // Scan top-level statements separated by `;` or `{` or `}`
    let mut i = 0usize;
    let mut brace_depth = 0i32;
    let mut stmt_start = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'{' => {
                if brace_depth == 0 {
                    let hdr = collapsed[stmt_start..i].trim();
                    if let Some((sym, argc)) = parse_func_header(hdr, func_aliases) {
                        defs.entry(sym).or_insert((argc, file_label.to_string()));
                    }
                }
                brace_depth += 1;
                i += 1;
                stmt_start = i;
            }
            b'}' => {
                brace_depth -= 1;
                i += 1;
                stmt_start = i;
            }
            b';' => {
                if brace_depth == 0 {
                    let hdr = collapsed[stmt_start..i].trim();
                    if let Some((fn_name, sym, argc, is_empty_parens)) = parse_func_decl(hdr, func_aliases) {
                        decls.push((file_label.to_string(), fn_name, sym, argc, is_empty_parens));
                    }
                }
                i += 1;
                stmt_start = i;
            }
            _ => i += 1,
        }
    }
}

fn extract_func_name_and_params(hdr: &str) -> Option<(&str, &str)> {
    let open = hdr.find('(')?;
    // Skip function pointer typedefs / declarations like `typedef ... (*foo)(...)`
    let before = hdr[..open].trim();
    if before.starts_with("typedef ") || before.contains('=') || before.contains('*') && before.ends_with('(') {
        return None;
    }
    let close = find_matching_paren(hdr.as_bytes(), open)?;
    let name_part = before
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .rfind(|s| !s.is_empty())?;
    if matches!(name_part, "if" | "else" | "while" | "for" | "switch" | "return" | "sizeof") {
        return None;
    }
    Some((name_part, &hdr[open + 1..close]))
}

fn parse_func_header(hdr: &str, func_aliases: &BTreeMap<String, String>) -> Option<(String, usize)> {
    if hdr.starts_with("extern ") || hdr.starts_with("typedef ") || hdr.contains('=') {
        return None;
    }
    let (name, params) = extract_func_name_and_params(hdr)?;
    let argc = count_c_params(params)?;
    let raw_sym = if let Some(p) = hdr.find("asm(\"") {
        let rest = &hdr[p + 5..];
        let q = rest.find('"')?;
        rest[..q].to_string()
    } else {
        name.to_string()
    };
    Some((canonicalize_func_sym(&raw_sym, func_aliases), argc))
}

fn parse_func_decl(hdr: &str, func_aliases: &BTreeMap<String, String>) -> Option<(String, String, usize, bool)> {
    if hdr.starts_with("typedef ") || hdr.contains('=') {
        return None;
    }
    // Only check declarations that have an asm("func_...") or extern declaration
    let has_func_asm = hdr.contains("asm(\"func_");
    if !hdr.starts_with("extern ") && !has_func_asm {
        return None;
    }
    let (name, params) = extract_func_name_and_params(hdr)?;
    let is_empty_parens = params.trim().is_empty();
    let argc = count_c_params(params)?;
    let raw_sym = if let Some(p) = hdr.find("asm(\"") {
        let rest = &hdr[p + 5..];
        let q = rest.find('"')?;
        rest[..q].to_string()
    } else {
        name.to_string()
    };
    Some((name.to_string(), canonicalize_func_sym(&raw_sym, func_aliases), argc, is_empty_parens))
}

fn check_unhandled_inline_asm(file_label: &str, src: &str, errors: &mut Vec<String>) {
    let cleaned = strip_comments(src);
    for (idx, line) in cleaned.lines().enumerate() {
        let t = line.trim();
        if t.starts_with('#') {
            continue;
        }
        for kw in ["asm volatile", "__asm__ volatile", "__asm__", "asm("] {
            if let Some(pos) = t.find(kw) {
                let after = &t[pos..];
                // Allow GCC symbol aliases: `asm("...")` without `:` (e.g. `func_...`, `D_...`, `sub_...`)
                if after.starts_with("asm(\"") && !after.contains(':') {
                    continue;
                }
                // Allow empty compiler barriers: `asm("" ...)` / `asm volatile("" ...)` / `__asm__ volatile ("" ...)`
                if let Some(q) = after.find('(') {
                    let inside = after[q + 1..].trim_start();
                    if inside.starts_with("\"\"") {
                        continue;
                    }
                }
                errors.push(format!(
                    "[inline-asm] {file_label}:{}: unhandled inline assembly: {t}",
                    idx + 1
                ));
                break;
            }
        }
    }
}

fn check_struct_pointers(
    file_label: &str,
    src: &str,
    referenced_structs: Option<&BTreeSet<String>>,
    errors: &mut Vec<String>,
) {
    let cleaned = strip_comments(src);
    let mut file_brace_depth = 0i32;
    let mut in_struct = false;
    let mut struct_start_depth = 0i32;
    let mut struct_name = String::new();

    for (idx, line) in cleaned.lines().enumerate() {
        let t = line.trim();
        if t.starts_with('#') {
            continue;
        }
        if !in_struct
            && file_brace_depth == 0
            && t.starts_with("struct ")
            && t.contains('{')
            && !t.contains(';')
            && !t.contains('(')
        {
            in_struct = true;
            struct_start_depth = file_brace_depth;
            struct_name = t
                .trim_start_matches("struct ")
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .next()
                .unwrap_or("?")
                .to_string();
        }
        let open_cnt = t.bytes().filter(|&b| b == b'{').count() as i32;
        let close_cnt = t.bytes().filter(|&b| b == b'}').count() as i32;

        if in_struct
            && file_brace_depth > struct_start_depth
            && t.contains('*')
            && t.ends_with(';')
            && !t.contains('{')
        {
            let should_report = match referenced_structs {
                Some(refs) => {
                    !struct_name.is_empty()
                        && refs.contains(&struct_name)
                        && struct_name != "EventWorldMapStructureCursor"
                }
                None => true,
            };
            if should_report {
                errors.push(format!(
                    "[64bit-struct-ptr] {file_label}:{}: pointer field in `struct {struct_name}`: {t}",
                    idx + 1
                ));
            }
        }

        file_brace_depth += open_cnt - close_cnt;
        if in_struct && file_brace_depth <= struct_start_depth && t.contains('}') {
            in_struct = false;
        }
    }
}

fn has_zero_arg_call_in_body(src: &str, fn_name: &str) -> bool {
    let cleaned = strip_comments(src);
    let pattern = format!("{fn_name}()");
    let mut brace_depth = 0i32;
    for line in cleaned.lines() {
        let t = line.trim();
        if brace_depth > 0 && t.contains(&pattern) {
            return true;
        }
        brace_depth += t.bytes().filter(|&b| b == b'{').count() as i32;
        brace_depth -= t.bytes().filter(|&b| b == b'}').count() as i32;
    }
    false
}

fn collect_header_paths(dir: &Path, out: &mut Vec<PathBuf>) {
    if !dir.is_dir() {
        return;
    }
    for entry in fs::read_dir(dir).unwrap() {
        let p = entry.unwrap().path();
        if p.is_dir() {
            collect_header_paths(&p, out);
        } else if p.extension().and_then(|e| e.to_str()) == Some("h") {
            out.push(p);
        }
    }
}

/// GBA records store 4-byte pointers, so reading one through a host pointer
/// type touches 8 bytes and runs into the next field.
fn check_pointer_sized_fields(rel: &str, txt: &str, errors: &mut Vec<String>) {
    for (number, line) in strip_comments(txt).lines().enumerate() {
        if line.trim_start().starts_with('#') {
            continue;
        }
        for macro_name in ["BATTLE_ANIMATION_FIELD(", "BATTLE_SPRITE_FIELD("] {
            for (start, _) in line.match_indices(macro_name) {
                // the type is the second argument; skip a nested first argument
                let mut depth = 0i32;
                let mut argument = 0;
                let mut field_type = String::new();
                for ch in line[start + macro_name.len()..].chars() {
                    match ch {
                        '(' => depth += 1,
                        ')' => depth -= 1,
                        ',' if depth == 0 => {
                            argument += 1;
                            if argument == 2 {
                                break;
                            }
                            continue;
                        }
                        _ => {}
                    }
                    if argument == 1 {
                        field_type.push(ch);
                    }
                }
                if field_type.contains('*') {
                    errors.push(format!("{rel}:{}: pointer-typed GBA field access ({macro_name}..{field_type}..)", number + 1));
                }
            }
        }
    }
}

fn run_static_porting_checks(
    compiled_sources_text: &[(String, String)],
    shim_texts: &[String],
    src_out: &Path,
    func_aliases: &BTreeMap<String, String>,
) {
    let mut errors = Vec::new();
    let mut defs: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let mut decls: Vec<(String, String, String, usize, bool)> = Vec::new();
    let mut file_text_map: BTreeMap<String, &str> = BTreeMap::new();

    for (i, txt) in shim_texts.iter().enumerate() {
        let label = format!("native_shims[{i}]");
        file_text_map.insert(label.clone(), txt.as_str());
        scan_func_sigs(txt, func_aliases, &mut defs, &mut decls, &label);
    }

    let mut referenced_structs = BTreeSet::new();
    for (rel, txt) in compiled_sources_text {
        file_text_map.insert(rel.clone(), txt.as_str());
        check_unhandled_inline_asm(rel, txt, &mut errors);
        check_pointer_sized_fields(rel, txt, &mut errors);
        check_struct_pointers(rel, txt, None, &mut errors);
        scan_func_sigs(txt, func_aliases, &mut defs, &mut decls, rel);
        let mut search = 0usize;
        while let Some(pos) = txt[search..].find("struct ") {
            let rest = &txt[search + pos + 7..];
            if let Some(name) = rest
                .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .next()
                .filter(|s| !s.is_empty())
            {
                referenced_structs.insert(name.to_string());
            }
            search += pos + 7;
        }
    }

    // Check pointer fields in headers for structs referenced by DECOMP_M1_SOURCES
    let mut header_paths = Vec::new();
    collect_header_paths(src_out, &mut header_paths);
    for hp in header_paths {
        let label = hp.strip_prefix(src_out).unwrap_or(&hp).display().to_string();
        if label.starts_with("audio/") {
            continue;
        }
        if let Ok(txt) = fs::read_to_string(&hp) {
            check_struct_pointers(&label, &txt, Some(&referenced_structs), &mut errors);
        }
    }

    for (file_label, fn_name, sym, decl_argc, is_empty_parens) in decls {
        if let Some((def_argc, def_file)) = defs.get(&sym) {
            if is_empty_parens && *def_argc > 0 {
                if let Some(src) = file_text_map.get(&file_label) {
                    if has_zero_arg_call_in_body(src, &fn_name) {
                        errors.push(format!(
                            "[arity-mismatch] {file_label}: `{fn_name}()` (`{sym}`) called with 0 args but defined with {def_argc} params in {def_file}"
                        ));
                    }
                }
            } else if decl_argc != *def_argc {
                errors.push(format!(
                    "[arity-mismatch] {file_label}: `{sym}` declared with {decl_argc} params but defined with {def_argc} params in {def_file}"
                ));
            }
        }
    }

    if !errors.is_empty() {
        for e in &errors {
            println!("cargo:warning={e}");
        }
        panic!(
            "Static porting checks failed with {} issue(s) (see cargo:warning lines above).",
            errors.len()
        );
    }
}
