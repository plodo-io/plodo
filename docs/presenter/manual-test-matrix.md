# Manual test matrix

Run by a tester by hand before each release, on every machine in the columns. Each cell gets **pass**, **fail** or **n/a**; a fail or n/a gets a note in the notes section at the end of the group.
Checks for one platform only (Narrator, VoiceOver) and checks that do not apply to a machine are n/a in the other cells.
Machines: Win 11 100 % / Win 11 150 % / Win 11 2 monitors / Win 10 / mac AS built-in (Apple Silicon, built-in display) / mac AS external (Apple Silicon, external display). The GitHub download has no Intel Mac build; the Mac App Store build does (try it through TestFlight when an Intel Mac is at hand).

## Tray and window

- **M-01 Tray icon and menu:** the tray icon shows and its menu opens with every item. Pass: icon visible, menu opens with all items.
- **M-02 Tray click:** click the tray icon, then click it again; then cover the window with another app and click once. Pass: the window opens at the tray and hides on the second click; on macOS a covered window comes forward instead of hiding.
- **M-03 Hide on close:** close the window with its close button. Pass: the window hides and the app keeps running in the tray.
- **M-04 Quit:** choose Quit from the tray menu. Pass: the app exits and no process remains.
- **M-05 Second launch:** start the app a second time. Pass: the running window is focused and no second instance starts.

| ID | Check | Win 11 100 % | Win 11 150 % | Win 11 2 monitors | Win 10 | mac AS built-in | mac AS external |
|---|---|---|---|---|---|---|---|
| M-01 | Tray icon and menu | | | | | | |
| M-02 | Tray click opens, hides, brings forward | | | | | | |
| M-03 | Hide on close | | | | | | |
| M-04 | Quit | | | | | | |
| M-05 | Second launch focuses the first | | | | | | |

## Session

- **M-06 Create session:** pick up to three of the eight reactions and press *Start session* (debug builds use QA, release builds production). Pass: a fourth cannot be picked, the numbers show the order, and the invitation with code and QR appears.
- **M-07 End session:** end a session with reactions, and one without. Pass: the first shows the recap, the second the start screen, at once, also with the network off; a new session can be started straight away.
- **M-08 Votes:** join from two phones (one by scanning the QR code) and send 50 votes. Pass: the invitation gives way to the live view at the first one, and all 50 are counted.

| ID | Check | Win 11 100 % | Win 11 150 % | Win 11 2 monitors | Win 10 | mac AS built-in | mac AS external |
|---|---|---|---|---|---|---|---|
| M-06 | Create session | | | | | | |
| M-07 | End session, with and without a recap | | | | | | |
| M-08 | 50 votes from two phones | | | | | | |

## Overlay

- **M-09 Transparent:** show the overlay. Pass: the desktop is visible through the overlay.
- **M-10 Click-through:** click a button under the overlay. Pass: the button receives the click.
- **M-11 Above PowerPoint:** run a PowerPoint slideshow and show the overlay. Pass: the overlay stays above the slides.
- **M-12 Above Keynote:** run a Keynote slideshow and show the overlay. Pass: the overlay stays above the slides.
- **M-13 Above browser full-screen:** put a browser in full-screen and show the overlay. Pass: the overlay stays above the page.
- **M-14 After click:** advance the slides by mouse click. Pass: the overlay stays above the slides.
- **M-15 After key:** advance the slides by keyboard. Pass: the overlay stays above the slides.
- **M-16 After clicker:** advance the slides with a presentation clicker. Pass: the overlay stays above the slides.
- **M-17 After alt-tab:** alt-tab away from the slideshow and back. Pass: the overlay is above the slideshow again.
- **M-18 Teams share:** share the screen in Teams. Pass: the overlay is visible to viewers.
- **M-19 Zoom share:** share the screen in Zoom. Pass: the overlay is visible to viewers.

| ID | Check | Win 11 100 % | Win 11 150 % | Win 11 2 monitors | Win 10 | mac AS built-in | mac AS external |
|---|---|---|---|---|---|---|---|
| M-09 | Overlay transparent | | | | | | |
| M-10 | Click-through | | | | | | |
| M-11 | Above PowerPoint slideshow | | | | | | |
| M-12 | Above Keynote | | | | | | |
| M-13 | Above browser full-screen | | | | | | |
| M-14 | After advancing by click | | | | | | |
| M-15 | After advancing by key | | | | | | |
| M-16 | After advancing by clicker | | | | | | |
| M-17 | After alt-tab | | | | | | |
| M-18 | Visible in Teams share | | | | | | |
| M-19 | Visible in Zoom share | | | | | | |

## Displays

- **M-20 Presenter view:** show presenter view on display 1 with the slides, and the overlay on display 2. Pass: presenter view is on display 1 and the overlay is on display 2.
- **M-21 Display picker:** choose the other display in the picker. Pass: the overlay moves to that display.
- **M-22 Unplug display:** unplug the chosen display during a session. Pass: the app keeps running and the overlay does not stay on the missing display.

| ID | Check | Win 11 100 % | Win 11 150 % | Win 11 2 monitors | Win 10 | mac AS built-in | mac AS external |
|---|---|---|---|---|---|---|---|
| M-20 | Presenter view on display 1, overlay on display 2 | | | | | | |
| M-21 | Display picker moves overlay | | | | | | |
| M-22 | Unplug chosen display mid-session | | | | | | |

## Network and restart

- **M-23 Sleep and wake:** put the machine to sleep during a session and wake it. Pass: within a few seconds of waking the app reconnects to the session.
- **M-24 Network drop:** drop the network for 30 s, then restore it. Pass: nothing changes for about ten seconds, then the dot says reconnecting and the "Connection lost" alert comes, then it recovers with "Connected again"; "votes may be missing" is shown. A drop of a few seconds raises no alert and no "votes may be missing".
- **M-25 Restart:** quit and restart the app during an active session. Pass: the session resumes with its counts and timeline. Then end it, quit and start again: the recap is still there until *Done*.
- **M-26 Silent period:** stay silent for 10 minutes mid-session, then send a vote. Pass: the vote arrives.

| ID | Check | Win 11 100 % | Win 11 150 % | Win 11 2 monitors | Win 10 | mac AS built-in | mac AS external |
|---|---|---|---|---|---|---|---|
| M-23 | Sleep and wake reconnect | | | | | | |
| M-24 | Network drop 30 s, backoff, recovery | | | | | | |
| M-25 | Restart with active session resumes | | | | | | |
| M-26 | 10 silent minutes, then a vote arrives | | | | | | |

## Install and update

- **M-27 Update:** update from version N−1 to N with *Update* in the window's update line; try once during a session. Pass: the percentage rises, one copy of the app runs afterwards and it is version N; during a session no line shows.
- **M-28 Uninstall:** uninstall the app. Pass: no tray icon remains.

| ID | Check | Win 11 100 % | Win 11 150 % | Win 11 2 monitors | Win 10 | mac AS built-in | mac AS external |
|---|---|---|---|---|---|---|---|
| M-27 | Update from N−1 to N | | | | | | |
| M-28 | Uninstall leaves no tray ghost | | | | | | |

## Accessibility and special machines

- **M-29 Narrator:** complete the main flow with Narrator on. Pass: every step can be done with Narrator. Windows machines only.
- **M-30 VoiceOver:** complete the main flow with VoiceOver on. Pass: every step can be done with VoiceOver. macOS machines only.
- **M-31 Reduce motion:** turn on the OS reduce-motion setting and send a vote. Pass: nothing moves and there is no glow; the vote shows a static emoji that fades in and out.
- **M-32 VM without GPU:** run the app in a VM without graphics acceleration. Pass: the app runs, and the celebration overlay is either shown or switched off with a notice.

| ID | Check | Win 11 100 % | Win 11 150 % | Win 11 2 monitors | Win 10 | mac AS built-in | mac AS external |
|---|---|---|---|---|---|---|---|
| M-29 | Narrator pass | | | | | n/a | n/a |
| M-30 | VoiceOver pass | n/a | n/a | n/a | n/a | | |
| M-31 | OS reduce-motion on | | | | | | |
| M-32 | VM without GPU acceleration | | | | | n/a | n/a |

Notes for any fail or n/a cell: write the check ID, the machine and the reason here.

## Sharing, layout and window

- **M-33 Copy:** use *Copy link*, *Copy QR* and a press on the session code; paste into a slide and a chat. Pass: the link, a readable QR picture and the code are pasted.
- **M-34 Recap:** after a talk, move the pointer over the card, press its copy button and paste into a slide and an image editor. Pass: a flat 1080 × 1350 picture with transparent rounded corners, matching the card; *Picture copied* is shown.
- **M-35 Layouts:** in Settings try each reaction layout, with *Edge glow* off and on. Pass: reactions stay in the chosen band and leave the slide readable; the choice survives a restart.
- **M-36 Screen names:** with an external display, open the screen list. Pass: each screen has its name, the primary first.
- **M-37 Stay on top (macOS only):** pin the window over a full-screen slideshow, then unpin. Pass: the window stays visible under the overlay; unpinned it behaves as before.
- **M-38 Dock icon (macOS only):** open the window, close it, start and end a session. Pass: the Dock icon shows while the window is open (not pinned) or a session runs, and not otherwise.
- **M-39 Reactions on screen:** with a flood (the stub at 50 a second), choose each of *Calm*, *Lively* and *Full* on the session screen, by mouse and by arrow keys. Pass: fewer emoji at *Calm*, everything as before at *Full*, the slides do not stutter, and the choice survives a restart.
- **M-40 Code on screen:** start a slideshow full screen, press *Show on screen*; drag, resize, close and open the card again, and scan it from across the room with a phone, during a reflection too. Pass: it stays above the slides, opens again where it was, never takes the focus from the slideshow, and scans.

| ID | Check | Win 11 100 % | Win 11 150 % | Win 11 2 monitors | Win 10 | mac AS built-in | mac AS external |
|---|---|---|---|---|---|---|---|
| M-33 | Copy link, QR and code | | | | | | |
| M-34 | Recap and its picture | | | | | | |
| M-35 | Layouts and edge glow | | | | | | |
| M-36 | Screen names | | | | | | |
| M-37 | Stay on top | n/a | n/a | n/a | n/a | | |
| M-38 | Dock icon | n/a | n/a | n/a | n/a | | |
| M-39 | Reactions on screen | | | | | | |
| M-40 | Code on screen | | | | | | |

## Linux (informational)

Linux is best effort and has no release build: build from `presenter/`. Run these sessions with the same checks where they apply; record the result per session. A failing Linux row becomes a documented limit and never blocks a release.

| Session | Result | Notes |
|---|---|---|
| Ubuntu 24.04 GNOME Wayland, with AppIndicator extension | | |
| Ubuntu 24.04 GNOME Wayland, without AppIndicator extension | | |
| Fedora KDE Wayland | | |
| X11 session with compositor | | |

## Sign-off

- Tester:
- Date:
- Build version:
- Result: [ ] release may proceed  [ ] blocked (notes above)
