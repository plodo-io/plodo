# Store listing text (draft)

For the store submissions (`RELEASING.md`). English only. Check it against the app before you submit: the overlay has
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

This is what is on the App Store Connect record (entered 2026-12-27). Name `plodo`, category Productivity, then Business.

- **Subtitle** (30 characters at most): Emoji reactions on your slides
- **Promotional text:** Your audience taps an emoji on their phone and it floats across your slides. No accounts, and nothing for them to install.
- **Keywords** (100 at most, no third-party product names): audience,emoji,feedback,presentation,slides,live,reaction,talk,speaker,meeting,event,overlay,qr
- **Support and marketing URL:** https://www.plodo.io · **Privacy policy:** https://www.plodo.io/#/privacy

**Description:** the one above with these differences: a bullet list of the features, "plodo sits in the menu bar and draws on top
of your slides. Clicks go through to whatever is underneath.", and "plodo is free and open source."

Screenshots: the five in `../../presenter/packaging/store-screenshots/mac/`, in their numbered order. The *App Privacy* questions
are answered from the privacy policy, by the owner.

### Notes for App Review

plodo is a presentation tool. It has an icon in the menu bar. Its window opens when it starts; if you close it, click the
menu bar icon to open it again. It quits from the icon's menu (right-click). It draws a transparent,
click-through window above other apps to show the reactions, which needs no permission. It talks to https://api.plodo.io and
downloads no code. No account, login or payment is needed.

To test, on the Mac alone:

1. Start plodo. Its window opens.
2. Pick up to three reactions and choose Start session.
3. Choose Open page. The audience page for your session opens in the browser.
4. Tap an emoji there. It floats across the screen and is counted in the plodo window.
5. End session shows the recap.

A phone works too: scan the QR code in the window.
