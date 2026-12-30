<p align="center">
  <img src="docs/images/title.png" alt="Create: Big Cannons for Horizon" width="580">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Horizon-26.4.1-blue?style=for-the-badge" alt="Horizon 26.4.1">
  <img src="https://img.shields.io/badge/Requires-Physblock%20(Create)-orange?style=for-the-badge" alt="Requires Physblock">
  <img src="https://img.shields.io/badge/License-MIT-green?style=for-the-badge" alt="MIT License">
</p>

<p align="center">
  <b>Build, cast, bore, mount, aim, load, and fire kinetic multiblock artillery &amp; autocannons natively in Horizon.</b>
</p>

---

## Showcase

<p align="center">
  <img src="docs/images/cannon_bastion.png" alt="Assembled Big Cannon and Bronze Autocannon on Stone Bastion" width="88%">
  <br>
  <em>A 6-block cast-iron Big Cannon on a motorized Cannon Mount &amp; Yaw Controller beside a Bronze Autocannon turret and munitions rack.</em>
</p>

<p align="center">
  <img src="docs/images/cannon_impact.png" alt="HE Shell Impact Crater on Brick Fortress" width="88%">
  <br>
  <em>High-Explosive (HE) shell impact carving a smoking breach straight through a brick fortress wall.</em>
</p>

---

## Features

| Category | Included Content |
| :--- | :--- |
| **Blocks &amp; Parts** | **135** blocks — Cast Iron, Bronze, Steel, and Nethersteel barrels, chambers, sliding/screw breeches, autocannon barrels &amp; recoil springs, mounts, yaw controllers, loaders, drills, builders, and casting moulds |
| **Munitions &amp; Tools** | **79** items — HE Shell, AP Shell, Shrapnel Shell, Fluid Shell, Smoke Shell, Solid Shot, AP Shot, Mortar Stone, Bag of Grapeshot, AP &amp; Flak Autocannon Rounds, Powder Charges, Big Cartridges, Ram Rod, Worm, Cannon Crafting Wand, and Molten Metal Buckets |
| **Recipes** | **125** recipes — casting, melting, mechanical crafting for artillery shells, and munition assembly |
| **3D Rotating Physics** | Assembled cannons convert into live rotating 3D physics bodies moored to the Cannon Mount via the **Physblock API**, pitching and yawing smoothly with Create kinetics or a Wrench |
| **Ballistics &amp; Destruction** | Gravity, air drag, armor-piercing penetration, HE fiery craters, smoke clouds, fluid splashes, grapeshot spread, and custom 3D glowing tracer projectiles |

---

## How to Build &amp; Fire a Cannon

1. **Place the Mount:** Place a **Yaw Controller** (optional, for 360° yaw) with a **Cannon Mount** directly on top.
2. **Assemble the Barrel:** Directly above the Cannon Mount, place a breech (e.g. `Cast Iron Sliding Breech`), chambers, and barrels facing the same direction.
3. **Assemble into 3D:** Right-click the **Cannon Mount** with an empty hand (or power its back face with redstone). The multiblock assembles into a live rotating 3D body.
4. **Aim:** Drive the **Cannon Mount** (pitch) and **Yaw Controller** (yaw) with Create shafts/cogwheels, or right-click them with a **Create Wrench** (`Shift` reverses direction).
5. **Load &amp; Fire:** Right-click the breech or assembled mount with a shell (e.g. `HE Shell`) and 1–8 `Powder Charges` (or `Big Cartridges`), then fire with an empty hand, Flint &amp; Steel, or redstone on the mount's front face.
6. **Casting &amp; Boring:** Pour molten metal buckets into casting moulds to form unbored parts, then bore them using a `Cannon Drill` or `Cannon Crafting Wand`.

---

## Installation

1. Install **Physblock** (`physblock`) in your Horizon `26.4.1` instance.
2. Download the latest `createbigcannons-*.hmod` from [Releases](../../releases) and drop it into your instance's `horizon-native-mods/` folder.
3. Build/launch through Horizon Launcher — assets are automatically fetched from the upstream jar declared in `horizon-mod.toml`.

---

## Credits &amp; License

- Original Minecraft mod: **Create Big Cannons** by **rbasamoyai** (MIT License).
- Native Horizon port connecting to `physblock::api`. Licensed under **MIT**.
