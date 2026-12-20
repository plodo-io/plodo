# Manual test matrix (release gate, plan §10.4)

Run by a tester by hand before each release, on every machine in the columns. Each cell gets **pass**, **fail** or **n/a**; a fail or n/a gets a note in the notes section at the end of the group.
Checks for one platform only (Narrator, VoiceOver) and checks that do not apply to a machine are n/a in the other cells.
Machines: Win 11 100 % / Win 11 150 % / Win 11 2 monitors / Win 10 / mac AS built-in (Apple Silicon, built-in display) / mac AS external (Apple Silicon, external display) / mac Intel.

## Tray and window

- **M-01 Tray icon and menu:** the tray icon shows and its menu opens with every item. Pass: icon visible, menu opens with all items.
- **M-02 Tray click:** click the tray icon, then click it again. Pass: the window opens and closes on each click, placed at the tray.
- **M-03 Hide on close:** close the window with its close button. Pass: the window hides and the app keeps running in the tray.
- **M-04 Quit:** choose Quit from the tray menu. Pass: the app exits and no process remains.
- **M-05 Second launch:** start the app a second time. Pass: the running window is focused and no second instance starts.

| ID | Check | Win 11 100 % | Win 11 150 % | Win 11 2 monitors | Win 10 | mac AS built-in | mac AS external | mac Intel |
|---|---|---|---|---|---|---|---|---|
| M-01 | Tray icon and menu | | | | | | | |
| M-02 | Tray click toggles and positions window | | | | | | | |
| M-03 | Hide on close | | | | | | | |
| M-04 | Quit | | | | | | | |
| M-05 | Second launch focuses the first | | | | | | | |

## Session

- **M-06 Create session:** create a session against QA. Pass: the session is created.
- **M-07 End session:** end the session against QA. Pass: the session ends.
- **M-08 Votes:** send 50 votes from two phones. Pass: all 50 votes are counted.

| ID | Check | Win 11 100 % | Win 11 150 % | Win 11 2 monitors | Win 10 | mac AS built-in | mac AS external | mac Intel |
|---|---|---|---|---|---|---|---|---|
| M-06 | Create session against QA | | | | | | | |
| M-07 | End session against QA | | | | | | | |
| M-08 | 50 votes from two phones | | | | | | | |

## Overlay

- **M-09 Transparent:** show the overlay. Pass: the desktop is visible through the overlay.
- **M-10 Click-through:** click a button under the overlay. Pass: the button receives the click.
- **M-11 Above PowerPoint:** run a PowerPoint slideshow and show the overlay. Pass: the overlay stays above the slides (S1 criteria).
- **M-12 Above Keynote:** run a Keynote slideshow and show the overlay. Pass: the overlay stays above the slides (S1 criteria).
- **M-13 Above browser full-screen:** put a browser in full-screen and show the overlay. Pass: the overlay stays above the page (S1 criteria).
- **M-14 After click:** advance the slides by mouse click. Pass: the overlay stays above the slides.
- **M-15 After key:** advance the slides by keyboard. Pass: the overlay stays above the slides.
- **M-16 After clicker:** advance the slides with a presentation clicker. Pass: the overlay stays above the slides.
- **M-17 After alt-tab:** alt-tab away from the slideshow and back. Pass: the overlay is above the slideshow again.
- **M-18 Teams share:** share the screen in Teams. Pass: the overlay is visible to viewers.
- **M-19 Zoom share:** share the screen in Zoom. Pass: the overlay is visible to viewers.

| ID | Check | Win 11 100 % | Win 11 150 % | Win 11 2 monitors | Win 10 | mac AS built-in | mac AS external | mac Intel |
|---|---|---|---|---|---|---|---|---|
| M-09 | Overlay transparent | | | | | | | |
| M-10 | Click-through | | | | | | | |
| M-11 | Above PowerPoint slideshow | | | | | | | |
| M-12 | Above Keynote | | | | | | | |
| M-13 | Above browser full-screen | | | | | | | |
| M-14 | After advancing by click | | | | | | | |
| M-15 | After advancing by key | | | | | | | |
| M-16 | After advancing by clicker | | | | | | | |
| M-17 | After alt-tab | | | | | | | |
| M-18 | Visible in Teams share | | | | | | | |
| M-19 | Visible in Zoom share | | | | | | | |

## Displays

- **M-20 Presenter view:** show presenter view on display 1 with the slides, and the overlay on display 2. Pass: presenter view is on display 1 and the overlay is on display 2.
- **M-21 Display picker:** choose the other display in the picker. Pass: the overlay moves to that display.
- **M-22 Unplug display:** unplug the chosen display during a session. Pass: the app keeps running and the overlay does not stay on the missing display.

| ID | Check | Win 11 100 % | Win 11 150 % | Win 11 2 monitors | Win 10 | mac AS built-in | mac AS external | mac Intel |
|---|---|---|---|---|---|---|---|---|
| M-20 | Presenter view on display 1, overlay on display 2 | | | | | | | |
| M-21 | Display picker moves overlay | | | | | | | |
| M-22 | Unplug chosen display mid-session | | | | | | | |

## Network and restart

- **M-23 Sleep and wake:** put the machine to sleep during a session and wake it. Pass: the app reconnects to the session.
- **M-24 Network drop:** drop the network for 30 s, then restore it. Pass: the app backs off, then recovers.
- **M-25 Restart:** quit and restart the app during an active session. Pass: the session resumes.
- **M-26 Silent period:** stay silent for 10 minutes mid-session, then send a vote. Pass: the vote arrives.

| ID | Check | Win 11 100 % | Win 11 150 % | Win 11 2 monitors | Win 10 | mac AS built-in | mac AS external | mac Intel |
|---|---|---|---|---|---|---|---|---|
| M-23 | Sleep and wake reconnect | | | | | | | |
| M-24 | Network drop 30 s, backoff, recovery | | | | | | | |
| M-25 | Restart with active session resumes | | | | | | | |
| M-26 | 10 silent minutes, then a vote arrives | | | | | | | |

## Install and update

- **M-27 Update:** update from version N−1 to version N. Pass: version N runs after the update.
- **M-28 Uninstall:** uninstall the app. Pass: no tray icon remains.

| ID | Check | Win 11 100 % | Win 11 150 % | Win 11 2 monitors | Win 10 | mac AS built-in | mac AS external | mac Intel |
|---|---|---|---|---|---|---|---|---|
| M-27 | Update from N−1 to N | | | | | | | |
| M-28 | Uninstall leaves no tray ghost | | | | | | | |

## Accessibility and special machines

- **M-29 Narrator:** complete the main flow with Narrator on. Pass: every step can be done with Narrator. Windows machines only.
- **M-30 VoiceOver:** complete the main flow with VoiceOver on. Pass: every step can be done with VoiceOver. macOS machines only.
- **M-31 Reduce motion:** turn on the OS reduce-motion setting and send a vote. Pass: no particles move; the vote shows a static emoji that fades in and out.
- **M-32 VM without GPU:** run the app in a VM without graphics acceleration. Pass: the app runs, and the celebration overlay is either shown or switched off with a notice.

| ID | Check | Win 11 100 % | Win 11 150 % | Win 11 2 monitors | Win 10 | mac AS built-in | mac AS external | mac Intel |
|---|---|---|---|---|---|---|---|---|
| M-29 | Narrator pass | | | | | n/a | n/a | n/a |
| M-30 | VoiceOver pass | n/a | n/a | n/a | n/a | | | |
| M-31 | OS reduce-motion on | | | | | | | |
| M-32 | VM without GPU acceleration | | | | | n/a | n/a | n/a |

Notes for any fail or n/a cell: write the check ID, the machine and the reason here.

## Linux (informational, added in milestone M9)

Linux is best effort. Run these sessions with the same checks where they apply; record the result per session. A failing Linux row becomes a documented limit and never blocks a release.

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
