# egui spike (2026-11-20)

**Question:** can egui be added to `pixbots_app` without disturbing the pinned stack (winit 0.30.13, glutin 0.32.3, glutin-winit 0.5.0, glow 0.17.0)?

**Result: yes at the dependency level.** In a scratch crate (outside the repo) with exactly those pins plus `egui = "0.37"`, `egui_glow = { version = "0.37", default-features = false, features = ["winit"] }` and `egui-winit = { version = "0.37", default-features = false }`, cargo resolved and compiled every dependency, and `cargo tree` shows a single `glow v0.17.0` and a single `winit v0.30.13` (no duplicates). The only compile errors were in my throwaway test code (the 0.37 API wants a real display handle for `egui_winit::State::new`, and `Context::run` has become `run_ui`), not in dependency resolution.

**Not done:** actually opening a window with egui panels in the real app. That is the first step of the garage editor and depends on your choice between egui and the existing stroke-font widgets (`WISHLIST.md`, section I, question 1).

**If you pick egui:** add the three crates to `pixbots_app/Cargo.toml` with the same features, create `egui_winit::State` from the winit window in `create_gl`, run egui after the scene and before the HUD batches, and keep the stroke font for in-world labels (inspector, banners, cutscenes).
