# Create Big Cannons for Horizon

Native Rust Horizon port of [Create Big Cannons](https://github.com/Cannoneers-of-Create/CreateBigCannons) connecting to `physblock::api`.

## License
- Rust code, Horizon data definitions, MIT localization files, recipes, loot tables, and tags: **MIT License** (original Copyright Cannoneers of Create).
- Handmade textures, models, and blockstates are **CC BY-NC-SA 4.0** and are **not** stored in this repository; Horizon downloads them directly from the official Modrinth release (`createbigcannons-5.11.7+mc.1.21.1.jar`) via `[[jar]]` in `horizon-mod.toml`.

## Features
- All 135 cannon blocks (cast iron, bronze, steel, nethersteel, wrought iron, and log barrels/chambers/breeches, autocannons, cannon mounts, yaw controller, loader, drill, builder, moulds, shells, powder charges, traffic cone) and 83 items.
- Kinetic integration via `physblock::api::kinetics` for mounts, yaw controller, loader, drill, and builder.
- Working big cannon & autocannon loading, ramming (`ram_rod`), unloading (`worm`), and ballistic firing (`he_shell`, `ap_shell`, `ap_shot`, `solid_shot`, `shrapnel_shell`, `smoke_shell`, `fluid_shell`, `mortar_stone`, `bag_of_grapeshot`, `ap_autocannon_round`, `flak_autocannon_round`).
