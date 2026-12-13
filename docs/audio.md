# Audio

Part of the [game design](game_design.md).

Keep effects short and readable in a dense fight: a low electrical thump for player plasma, a dry mechanical crack for enemy guns, metal on cover, and a heavier warning when the player is hit. Player and enemy gunfire each pick at random from three tonal variants. There is no constant loud soundtrack. A low machinery-and-wind bed sits under the fight and leaves room to hear shot timing.

Sounds are authored in the `entropy-synth` crate in this repo. A definition is Rust layers: oscillators, noise, envelopes, and sweeps. `cargo run -p entropy-synth -- play player_shot` renders that sound and plays it without writing a file, so it can be edited and heard again until it sits right. `cargo run -p entropy-synth -- play example` plays the longer plasma shot the builder was shaped around. The exported player shots are that shape pressed shorter, because the Gunslinger begins at a 200 ms firing interval and upgrades toward 125 ms.

`cargo run -p entropy-synth -- export` writes WAVs into `assets/audio/` and updates `assets/audio/sounds.ron`. The ledger stores each file, its length, and a hash of the synthesized definition. A WAV is rendered again only when that hash differs, the file is missing, or export is run with `--force`. An entry with `origin: recorded` is left alone, so a recorded WAV can be dropped in later and named in the ledger without the tool replacing it.

The game loads those WAV paths. Bevy's `file_watcher` feature reloads a file when export replaces it. The next time that cue plays, it is the new sound. Restart after a code change. A change to a WAV alone does not need one.

A zap-bot's charge is one rising whine, `zap_charge.wav`, about a second and a half long. It plays when a player enters the jolt's reach. The pitch climbs a fifth across that clip, and the game plays it at normal speed. The zap itself is a short crack, `zap.wav`, played when the jolt leaves the prongs.

A grenade volley leaves the launcher with a short cough, `grenade_lob.wav`. Each landing is a low pop, `grenade_blast.wav`. Destroying a robot uses the heavier layered `enemy_blast.wav` rather than relying on the visual burst alone.

A hit fully stopped by armor is a short, clean plate ring, `armor_hit.wav`. A hit that punches through armor uses the lower cracked impact `armor_penetrate.wav`, followed by the body-hit sound. A hit on a live energy shield is a thin rising glass tone, `shield_hit.wav`; the hit that empties it instead uses the stronger `shield_break.wav`. A collapsed shield is silent and the body hit plays on its own.

The revolvers use `empty_click.wav` once per empty trigger press, not once per held frame. Each restored charge level plays the short mechanical-electric `chamber_charge.wav`; `cylinder_full.wav` still marks the moment both drums return to blue. Charging does not rotate the displayed drums. A pulsing outline moves counterclockwise through the chamber sequence to show where the next level will go, while firing remains the only action that visibly rotates a drum.

The Gunslinger's plasma thump is the player weapon in the build. The Mage's cast and the Steamist's charge and burst need their own short cues when those weapons exist: a fuel ignition for the patch, a rising pressure tick while the Steamist holds, and a steam crack when the canister lands. Those cues are not recorded yet. They should stay as short as the plasma thump so a dense fight can still be read.
