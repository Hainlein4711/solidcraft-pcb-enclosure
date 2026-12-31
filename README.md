# PCB Enclosure Wizard for SolidCraft

![PCB Enclosure Wizard overview](images/workshop-card.png)

Select any PCB body in SolidCraft (for example, a board imported via **[KiCad PCB Importer](https://workshop.solidcraft.io/plugin/hainlein/kicad-import)** or modelled directly) and generate a matching 3D-printable enclosure or open carrier tray in one click. **PCB Enclosure Wizard** automatically reads the board dimensions and detects vertical cylindrical mounting holes to place standoffs at the exact coordinates — falling back to four corner standoffs on boards without holes.

**Requires SolidCraft 0.70.0 or newer.**

## Install

1. **SolidCraft Workshop:** Open PCB Enclosure Wizard on [SolidCraft Workshop](https://workshop.solidcraft.io) and click **Open in SolidCraft**.
2. **Or Install from URL:** In SolidCraft choose **Preferences › Plugins › Install from URL…** and enter:
   ```text
   Hainlein4711/solidcraft-pcb-enclosure
   ```

The plugin requests no folder access, no command groups, and no network permissions.

## Tools

| Tool | In the PCB Enclosure drop-down | Description |
|---|---|---|
| `pcb-enclosure.build-enclosure` | **PCB Enclosure from Board** | Generates a custom 2-piece enclosure (base + snap or screw lid) sized to the selected PCB (or auto-detects `"PCB"` from KiCad PCB Importer), with auto-detected mounting standoffs, component keep-out headroom & edge connector cutouts, optional vent slots, and optional mounting flanges. |
| `pcb-enclosure.pcb-tray` | **PCB Carrier Tray** | Generates an open test-bench / mounting carrier tray with matching standoffs and weight-saving center cutout. |
| `pcb-enclosure.edit-last` | **Edit Last Part** | Reopens the last enclosure or tray dialog in the current design pre-filled with its previous values. |

## Previews

| Enclosure from 4-hole PCB | Flanged enclosure with screw lid | Open PCB carrier tray |
|---|---|---|
| ![Enclosure from 4-hole PCB](images/enclosure-4hole.png) | ![Flanged enclosure](images/enclosure-flanges.png) | ![Open PCB carrier tray](images/pcb-tray.png) |

## Works well with

- **[KiCad PCB Importer](https://workshop.solidcraft.io/plugin/hainlein/kicad-import)** — Import `.kicad_pcb` outlines and drill holes, then wrap the board with PCB Enclosure Wizard in one click.
- **[Reference Parts](https://workshop.solidcraft.io/plugin/hainlein/reference-parts)** — Generate Pi, Arduino, or ESP32 board placeholders and build matching housings around them.
- **[FDM Toolkit](https://workshop.solidcraft.io/plugin/hainlein/fdm-toolkit)** — Add heat-set inserts, tolerance tests, and run printability preflight checks.

## More plugins by hainlein

All free and open source:

- **Electronics:** [Enclosures](https://workshop.solidcraft.io/plugin/hainlein/enclosures), [Reference Parts](https://workshop.solidcraft.io/plugin/hainlein/reference-parts), [Battery Holders](https://workshop.solidcraft.io/plugin/hainlein/battery-holders), [KiCad PCB Importer](https://workshop.solidcraft.io/plugin/hainlein/kicad-import), [OLED Mockup](https://workshop.solidcraft.io/plugin/hainlein/oled-mockup), [Rack Maker](https://workshop.solidcraft.io/plugin/hainlein/rack-maker), [Smart Home Mounts](https://workshop.solidcraft.io/plugin/hainlein/smarthome-mounts), [Fan & Airflow](https://workshop.solidcraft.io/plugin/hainlein/fan-airflow)
- **Workshop:** [Brackets](https://workshop.solidcraft.io/plugin/hainlein/brackets), [Wall Mounts](https://workshop.solidcraft.io/plugin/hainlein/wall-mounts), [Tool Inserts](https://workshop.solidcraft.io/plugin/hainlein/tool-inserts), [Workshop Jigs](https://workshop.solidcraft.io/plugin/hainlein/workshop-jigs), [Extrusion Kit](https://workshop.solidcraft.io/plugin/hainlein/extrusion-kit), [Joinery](https://workshop.solidcraft.io/plugin/hainlein/joinery), [Latches & Joints](https://workshop.solidcraft.io/plugin/hainlein/latches-joints), [Vac Adapter](https://workshop.solidcraft.io/plugin/hainlein/vac-adapter), [Cable Chain](https://workshop.solidcraft.io/plugin/hainlein/cable-chain)
- **3D printing:** [FDM Toolkit](https://workshop.solidcraft.io/plugin/hainlein/fdm-toolkit), [FDM Mounts & Hardware](https://workshop.solidcraft.io/plugin/hainlein/fdm-mounts), [Project Bundle Exporter](https://workshop.solidcraft.io/plugin/hainlein/project-bundle-export), [OpenSCAD Subset Importer](https://workshop.solidcraft.io/plugin/hainlein/openscad-import), [ArcWeave](https://workshop.solidcraft.io/plugin/hainlein/arcweave), [ArcWeave Exporter](https://workshop.solidcraft.io/plugin/hainlein/arcweave-export)
- **Hobby:** [Board Game Inserts](https://workshop.solidcraft.io/plugin/hainlein/boardgame-inserts), [Keyboard Plates](https://workshop.solidcraft.io/plugin/hainlein/keyboard-plates), [KLE Keyboard Plate Importer](https://workshop.solidcraft.io/plugin/hainlein/kle-import), [Camera Rig](https://workshop.solidcraft.io/plugin/hainlein/camera-rig), [Astro Mounts](https://workshop.solidcraft.io/plugin/hainlein/astro-mounts), [FPV Parts](https://workshop.solidcraft.io/plugin/hainlein/fpv-parts), [Model Rocketry](https://workshop.solidcraft.io/plugin/hainlein/rocketry), [Propellers & Impellers](https://workshop.solidcraft.io/plugin/hainlein/propellers), [Sim Rig](https://workshop.solidcraft.io/plugin/hainlein/sim-rig), [Bike & Vanlife](https://workshop.solidcraft.io/plugin/hainlein/bike-vanlife), [Hydro & Aqua](https://workshop.solidcraft.io/plugin/hainlein/hydro-aqua)

## Build & Test

```bash
./build.sh
```

## Feedback

Found a bug or have a feature request? Leave a comment on the [SolidCraft Workshop page](https://workshop.solidcraft.io/plugin/hainlein/pcb-enclosure) or [open an issue](https://github.com/Hainlein4711/solidcraft-pcb-enclosure/issues). Every comment is read and answered.

## Support

[![Ko-fi](https://img.shields.io/badge/Ko--fi-support-FF5E5B.svg?logo=ko-fi&logoColor=white)](https://ko-fi.com/hainlein) [![Buy Me a Coffee](https://img.shields.io/badge/Buy%20Me%20a%20Coffee-support-FFDD00.svg?logo=buy-me-a-coffee&logoColor=black)](https://www.buymeacoffee.com/spookyger0)

PCB Enclosure Wizard is free and open-source (`MIT OR Apache-2.0`). If it saves you time or helps with your projects, you can optionally support its development on [Ko-fi](https://ko-fi.com/hainlein) or [Buy Me a Coffee](https://www.buymeacoffee.com/spookyger0).

## License

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).
