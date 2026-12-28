# Store listing text (draft)

For the store submissions (`RELEASING.md`). English only. Check it against the app before you submit: the overlay has
not been tried on a real Windows machine yet (issue #121).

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

plodo now asks whether you want to share usage data to help improve it. It sends none unless you say yes, and you can switch it off in Settings.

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
- **Promotional text:** A talk comes alive when the audience joins in. They tap an emoji on their phone, it floats across your slides, and you can feel how it is going while you speak.
- **Keywords** (100 at most, no third-party product names): audience,emoji,feedback,presentation,slides,live,reaction,talk,speaker,meeting,event,overlay,qr
- **Support and marketing URL:** https://www.plodo.io · **Privacy policy:** https://www.plodo.io/privacy

**Description** (the owner's approved text, 2026-12-27: why plodo exists, connection with the audience; keep that angle).
**Owner enters before release:** `reactions are not stored` is now `reactions are recorded without names`. The sentence after it, on how long
session codes, request logs and usage statistics are kept, is new too. App Store Connect still has the old wording.

```text
A good talk is something you and your audience share. plodo helps you create that connection.

Your audience taps an emoji on their phone, and it floats across your slides for the room to see. Someone sends a heart, others join in, and the energy picks up. Even the quiet ones get to take part.

As the presenter, you get an answer while you are still talking. You see when a story lands and when the room lights up. When you finish, a recap shows how the session went: which reactions you got, how many, and when the biggest moments were.

It works with a room full of people, with an audience on a call, and with both at once.

HOW IT WORKS
1. Open plodo from the menu bar, pick up to three reactions and start a session.
2. Show the QR code or the short code to your audience.
3. They open plodo.io in a browser and start reacting. There is nothing to install and no account to create.
4. Give your talk. The reactions float over your slides, and your clicks still go to the presentation.

PRESENTING ONLINE
Share your entire screen, so the people on the call see the reactions too. They are left out if you share a single window.

MAKE IT FIT YOUR SLIDES
Let the reactions rise from the bottom right, the bottom left, the full width or all sides, on the screen you choose.

WHERE IT CAME FROM
plodo was first built in 2019. When talks moved online, it became hard to feel any connection with the people on the other end. plodo was made to bring some of it back, and today it is just as much at home in the room.

plodo is free and open source. It has no accounts and no ads, and reactions are recorded without names. Session codes and request logs are kept for about a month, and usage statistics without names for a year.

Contact: hello@thinkability.dk
```

Screenshots: the five in `../../presenter/packaging/store-screenshots/mac/`, in their numbered order. 
**App Privacy, as the owner published it (2026-12-27).** Four data types, each *linked to the user's identity* and used for *App
Functionality* and *Analytics*: Product Interaction, Other Usage Data, Performance Data, Other Diagnostic Data.
**Owner enters before release:** add **Coarse Location** (the country, used for *Analytics*): the server records usage, with the
country, as the privacy policy says (`../web/ANALYTICS.md`). Whether Coarse Location is "linked to the user's identity" is
the owner's decision. Without a yes the records have no account or lasting identifier, so "not linked" looks defensible. With a yes
("Share usage data") a random installation ID that lasts until it is switched off goes with the app's events, the country among
them, and with the sessions started. That argument does not hold for these.

### Notes for App Review

plodo is a presentation tool. It has an icon in the menu bar. Its window opens when it starts; if you close it, click the
menu bar icon to open it again. It quits from the icon's menu (right-click). It draws a transparent,
click-through window above other apps to show the reactions, which needs no permission. It talks to https://api.plodo.io and
downloads no code. No account, login or payment is needed.

To test, on the Mac alone:

1. Start plodo. Its window opens with a short tour; click Next through it, or choose Skip.
   Then it asks "Help make plodo better?"; either answer lets you continue.
2. Pick up to three reactions and choose Start session.
3. Choose Open page. The audience page for your session opens in the browser.
4. Tap an emoji there. It floats across the screen and is counted in the plodo window.
5. End session shows the recap.

A phone works too: scan the QR code in the window.
