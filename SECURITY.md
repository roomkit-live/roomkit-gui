# Security policy

## Supported versions

Security fixes are maintained on `main`. Applications consume RoomKit GUI
through a pinned Git revision. Include that revision in your report so the
maintainers can identify the affected code.

## Reporting a vulnerability

Send security reports to the maintainers through
[GitHub private vulnerability reporting](https://github.com/roomkit-live/roomkit-gui/security/advisories/new).
Use this private channel for credentials or conversation content exposed by
the interface, a permission answer applied to the wrong request, or an action
applied to the wrong conversation.

Include the affected revision, operating system, host application and observed
impact. Use fictional data when describing the interaction. The GUI presents
host state and collects input. The application is responsible for enforcing
access, settling permission requests and deleting persistent data.

## Dependency advisories

The pinned Rune stack uses `ttf-parser` for Wayland title rendering. The
same `ab_glyph` dependency pulls in the yanked `owned_ttf_parser` 0.25.1.
RoomKit TUI uses `syntect`, which depends on the unmaintained
[`bincode` 1.3.3](https://rustsec.org/advisories/RUSTSEC-2025-0141.html). Native
D-Bus and accessibility integrations use `zbus_names`, `zvariant` and
`zvariant_derive` from the zbus 5 stack. These versions carry RustSec
maintenance advisories. Revisit them when updating Rune.
[ttf-parser](https://rustsec.org/advisories/RUSTSEC-2026-0192.html) ·
[zbus_names](https://rustsec.org/advisories/RUSTSEC-2026-0371.html) ·
[zvariant](https://rustsec.org/advisories/RUSTSEC-2026-0370.html) ·
[zvariant_derive](https://rustsec.org/advisories/RUSTSEC-2026-0372.html)
