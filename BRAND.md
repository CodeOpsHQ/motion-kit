# CodeOps HQ — Visual Style

## Colors

| Role | Hex | Use |
|---|---|---|
| Background (center) | `#13213F` | radial gradient center |
| Background (mid) | `#0B1428` | gradient mid / card text on light |
| Background (edge) | `#060A14` | gradient edge, code boxes |
| **Green (primary accent)** | `#3DDC84` | "good" / Podman / success / highlights |
| **Orange (warning accent)** | `#FF8A3D` | "bad" / root / warnings / errors |
| Blue (neutral accent) | `#5AA9FF` | neutral nodes |
| Text | `#F4F7FB` | headlines and body |
| Muted text | `#8A97B2` | subtitles, labels |
| Lines / borders | `#2A3A5E` | card borders, dividers |
| Code windows | Tokyo Night (`tokyonight-night`) | every `code` element, like the terminal recordings |

**Rule:** green = what we recommend, orange = what to avoid, blue = neutral. Don't use YouTube red.

## Fonts

- **Inter** (600–900): headlines 76–124 px, body 40–58 px (at 1920×1080).
- **JetBrains Mono** (700–800): anything a viewer could type: commands, paths, flags, code.
- Minimum on-screen text: ~26 px at 1080p, so it stays readable on phones.

## Background

Radial navy gradient, a 60 px green grid at 6% opacity (masked toward the edges), and a soft green glow at top right. It drifts slowly (7.5 px/s) and loops every 16 s.

## Motion

- Elements appear **on the word that names them** (`in:` time = the narration timestamp).
- Ease-out ~0.6 s; "pop" for badges and icons; arrows draw themselves.
- Each clip finishes animating early and then holds, so it can be trimmed to fit.
- Chapter cards: 3.5 s. Top-left label on every content scene, e.g. `03 · FIXING THE FRICTION`.

## Screen recordings

- Record at 4K (or 1080p with large fonts), dark theme.
- Present them in the rounded frame (`motion frame`).
- Shortcuts that are pressed: the `keys` element at the bottom (y 818).
- Blur anything private before publishing: tokens, repo URLs with IDs, emails, IPs.
