<template>
  <div>
    <section class="prose-page">
      <div class="container">
        <div class="prose glass">
          <div>
            <div>
              <h1>Privacy policy</h1>
              <p>Version of December 2026. This covers www.plodo.io, the service at api.plodo.io and the plodo presenter app. The data controller is thinkability ApS, Denmark.</p>

              <h2>In short</h2>
              <p>There are no accounts and no advertising. We record how plodo is used, without names. Nothing in those records follows you beyond one session or one day. We do not sell data.</p>

              <h2>What the service handles</h2>
              <ul>
                <li><strong>Sessions.</strong> We store the session code, the chosen reactions, the times it was created, started and expires, and random numbers used to run it and for the usage statistics below. This is deleted when the presenter ends the session, after 15 minutes if it is never opened, and at the latest after 30 days. The usage statistics are kept longer, as described below.</li>
                <li><strong>Reactions.</strong> They are passed on to the presenter's screen. We also record that a reaction was sent, which one and when, with a random number that tells participants apart within that session only. See "Usage statistics" below.</li>
                <li><strong>IP addresses and request logs.</strong> Your IP address is used to limit abuse. Our hosting provider, Cloudflare, processes requests for us. It keeps detailed request logs for up to 7 days, and records of requests, often only a sample, for its traffic and security statistics for about a month. Both can include your IP address, the address you requested (which can contain a session code) and technical details your browser or app sends.</li>
              </ul>

              <h2>Usage statistics</h2>
              <p>To see whether plodo is useful and how to improve it, our server records events: a session created, started, disconnected, reconnected and ended; a join, or an attempt with a code that does not exist; a session our server refused to create; a reaction, and how many were refused for coming too fast or left out because the session had very many; a page load and which kind of page it was (the front page, a join link, a session, the privacy policy or the terms); a click on a download button and for which system; a play of the video; and a request for the latest version, and whether it came from the site, the app or elsewhere. Depending on the event we record the time, the country, the kind of device, operating system and browser, the language, the site you came from, campaign tags in the link, the app's version, which reactions a presenter offered and how many, how long after it was created a session started, how long it lasted and how it ended. A reaction that is not one of our eight standard emoji is recorded only as "other".</p>
              <p>A random number links the events of one session, and another tells its participants apart. These records do not contain your IP address, your browser's full description, session codes or anything you type. A join link from an older version of the app opens the front page first and is counted as a visit to it.</p>
              <p>To count visitors to the front, privacy and terms pages, their download clicks and video plays, our server also passes your IP address and browser description to PostHog. PostHog turns them, with a key that changes every day, into a number that does not show who you are, and does not keep them. The number cannot follow you to another day. We set no cookie and store nothing in your browser for this. The page loads are recorded by our server as it answers them, and a download button goes through our server on its way to the file, which comes from GitHub; GitHub then sees your IP address. We also read download figures from GitHub and daily request and error counts from Cloudflare.</p>
              <p>The records are processed for us by PostHog and stored in the EU (Germany). They are kept for one year and then deleted, which can take a little longer in backups. Our legal basis is our legitimate interest in knowing whether and how the service is used and in improving it (GDPR article 6(1)(f)). <strong>You may object</strong> by writing to us. The records contain nothing that directly identifies you, so we normally cannot tell which are yours. If you tell us something that helps us find them, such as when a session took place, we will look.</p>

              <h2>In your browser</h2>
              <p>We set no cookies. The site may keep a marker in your browser's session storage so that it reloads only once after an update. The site loads a font from Google Fonts, so your browser sends your IP address to Google when it fetches it.</p>

              <h2>In the presenter app</h2>
              <p>Settings are saved on your computer, and the key to your running session in your system's keychain or credential store. The app itself records no usage statistics. It sends its version number with its requests to our server, which records it as described above. To look for and download updates, the app downloaded from plodo.io or GitHub contacts GitHub, which then sees your IP address. If that check is not possible on your installation, the app asks our server for the latest version instead. Versions installed from an app store are updated by the store and do not.</p>

              <h2>Why, and your rights</h2>
              <p>We process sessions, reactions, IP addresses and request logs to provide the service you ask for and to keep it secure (GDPR article 6(1)(b) and (f)). The purpose and legal basis of the usage statistics are described above. Cloudflare, Google, GitHub and PostHog may process data outside the EU under their own safeguards. For PostHog these are the EU-US Data Privacy Framework and the EU's standard contractual clauses. Write to us if you want to know more about them. You may ask for access, correction, deletion or restriction, you may object to processing based on our legitimate interest, and you may complain to the Danish Data Protection Agency (Datatilsynet).</p>

              <h2>Contact</h2>
              <p>Email <a href="mailto:hello@thinkability.dk">hello@thinkability.dk</a>. Bugs and ideas are also welcome as <a href="https://github.com/plodo-io/plodo/issues">issues on GitHub</a>, which are public.</p>

              <p><a href="/third-party-licenses.txt" target="_blank">Third-party licences</a></p>
            </div>
          </div>
        </div>
      </div>
    </section>
  </div>
</template>
