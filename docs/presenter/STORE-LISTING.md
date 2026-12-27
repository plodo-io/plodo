# Store listing text (draft)

For the Microsoft Store submission (`RELEASING.md`). English only. Check it against the app before you submit: the overlay has
not been tried on a real Windows machine yet (`STATUS.md`).

## Short description

Your audience taps an emoji on their phone and it floats across your slides.

## Description

See how your talk is going over while you give it.

Pick up to three reactions and start a session. Your audience opens plodo.io on their phones, types the code or scans the QR
code, and taps. The emoji float over your slides, and a small window keeps count. When you finish, you see the totals and the
moments that got the most reactions.

Nobody signs in, and your audience installs nothing.

plodo sits in the system tray and draws over PowerPoint or whatever else is on screen. Clicks go through to your slides. People
watching remotely see the reactions when you share your entire screen. They don't when you share a single window.

## What's new

plodo has been rebuilt, with a new look. Your audience still joins from their phone with a code.

## Product features

- Emoji reactions over your slides
- Join with a code or a QR code
- No accounts, and nothing to install for the audience
- A live count of each reaction
- A recap when you finish

## Notes for certification

plodo is a desktop (Win32) app packaged as MSIX. It needs `runFullTrust` to run as a desktop program: it has a tray icon and
draws a transparent, click-through window above other apps, including full-screen slideshows. It talks to https://api.plodo.io.
It downloads no code and does not update itself.

To test, no account is needed:

1. Start plodo and click its icon in the system tray.
2. Pick up to three reactions and choose Start session.
3. On a phone, open https://www.plodo.io, enter the code shown in the app, and tap an emoji.
4. The emoji floats across the computer's screen.

## Mac App Store

The same texts, with these differences. Name `plodo`, category Productivity. Subtitle (30 characters at most): "Emoji reactions
over your slides". "plodo sits in the system tray and draws over PowerPoint" reads "plodo sits in the menu bar and draws over
Keynote, PowerPoint". Privacy policy URL `https://www.plodo.io/#/privacy`; support URL `https://www.plodo.io`. Screenshots: 1280x800,
1440x900, 2560x1600 or 2880x1800: the five in `../../presenter/packaging/store-screenshots/mac/`. The *App Privacy* questions are answered from the privacy policy, by the owner.

### Notes for App Review

plodo is a menu bar app. When it starts it shows only its icon in the menu bar, and no window or Dock icon: click the icon to
open it. It quits from the icon's menu (right-click). It draws a transparent, click-through window over other apps for the
celebration, which needs no permission. It talks to https://api.plodo.io and downloads no code.

To test, no account is needed:

1. Start plodo and click its icon in the menu bar.
2. Pick up to three reactions and choose Start session.
3. On a phone, open https://www.plodo.io, enter the code shown in the app, and tap an emoji.
4. The emoji floats across the screen (*Show celebration* is on from the start).
