# zellij-navigator

Headless Zellij plugin to move between sessions in creation order (as `zellij list-sessions`)
and between tabs. It does nothing on its own: actions are triggered by `MessagePlugin`
keybindings.

Messages: `{first,previous,next,last}-{session,tab}`.
Configuration:
- `wrap "true"` to cycle past the ends (default clamps).
- `sync_tabs "true"` to land on the same tab index when switching session (clamped to the
  target tab count), instead of the target session current tab.

## Build

Zellij rejects `wasm32-wasip1-threads` (the only wasm target on conda-forge), so the
`wasm32-wasip1` std must come from rustup.

```sh
rustup target add wasm32-wasip1
cargo build --release
```

Native tests need a C toolchain, as `zellij-tile` pulls C dependencies outside of wasm:

```sh
cargo test --target "$(rustc -vV | sed -n 's/host: //p')"
```

## Usage

```kdl
plugins {
    navigator location="file:/path/to/zellij-navigator.wasm" {
        wrap "false"
        sync_tabs "false"
    }
}

load_plugins {
    navigator
}

keybinds {
    shared_except "locked" {
        bind "Ctrl Alt Up" { MessagePlugin "navigator" { name "previous-session"; }; }
        bind "Ctrl Alt Down" { MessagePlugin "navigator" { name "next-session"; }; }
        bind "Ctrl Alt Shift Up" { MessagePlugin "navigator" { name "first-session"; }; }
        bind "Ctrl Alt Shift Down" { MessagePlugin "navigator" { name "last-session"; }; }
        bind "Ctrl Alt Left" { MessagePlugin "navigator" { name "previous-tab"; }; }
        bind "Ctrl Alt Right" { MessagePlugin "navigator" { name "next-tab"; }; }
    }
}
```

Permissions (read/change application state) are prompted on first load. A background plugin
may not show the prompt; grant it once with
`zellij action launch-or-focus-plugin --floating navigator`, the choice is then cached.
