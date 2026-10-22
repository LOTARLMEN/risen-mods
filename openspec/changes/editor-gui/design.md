# Design

## Context

Placeholder until the change starts. Decisions to make with the user:

- UI toolkit and renderer (e.g. egui + wgpu vs. others) for a Windows-first editor.
- Texture/material decoding scope for the first viewer (Baltram's rmtools has format code to compare against native).
- Whether the GUI talks to the live bridge in the first version.

## Decisions

- The GUI SHALL call only `risen-formats` operations; no format logic in the GUI crate.
