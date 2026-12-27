# Store screenshots

`mac/` is for the Mac App Store (2880x1800), `windows/` for the Microsoft Store (1920x1080, provisional: see
`docs/presenter/STATUS.md`). PNG without alpha, about 3 MB together.

    python3 presenter/packaging/store-screenshots/render.py

Needs macOS, cargo, Google Chrome and Pillow. The app's window and overlay come from the scenes in
`crates/plodo-app/src/scenes.rs`; the headlines, slides and desktop are in `stage.html`.
