<template>
  <!-- A direct link (/start/<code>, also the QR code) is for the audience: only the join card, with the code filled in. -->
  <section v-if="id" id="join" class="session-page">
    <div class="container">
      <div class="join-panel glass">
        <h1>Join the session</h1>
        <SessionConnect :id="id" />
      </div>
    </div>
  </section>

  <div v-else>
    <section id="home" class="hero">
      <div class="container hero-grid">
        <div class="hero-copy">
          <span class="eyebrow">Live audience feedback for talks</span>
          <h1>Your audience reacts <span class="gradient-text">right on your slides</span></h1>
          <p class="hero-lede">
            People tap an emoji on their phones. It floats across your presentation while you are still talking, and the whole room sees it.
          </p>
          <div class="hero-actions">
            <download-buttons />
          </div>
          <p class="fine-print">Free and <a href="https://github.com/plodo-io/plodo">open source</a>. Your audience joins in the browser, without an app or an account.</p>
        </div>
        <div class="stage">
          <div class="screen glass">
            <img src="../assets/presentation.jpg" alt="A presentation slide with hearts, party poppers, claps and thumbs-up floating over it, sent by the audience" width="1600" height="1000" />
          </div>
          <div class="device glass is-phone" aria-hidden="true">
            <div class="phone-mock">
              <p class="phone-title gradient-text">Send a reaction</p>
              <div class="vote-grid mini">
                <span class="vote-button"><Emoji emoji="👍" size="1em" /></span>
                <span class="vote-button"><Emoji emoji="❤️" size="1em" /></span>
                <span class="vote-button"><Emoji emoji="🎉" size="1em" /></span>
              </div>
            </div>
          </div>
        </div>
      </div>
    </section>

    <section id="how" class="section">
      <div class="container">
        <h2 class="section-title">How it works</h2>
        <div class="grid is-3">
          <div class="card glass">
            <span class="step-number">1</span>
            <h3>Start a session</h3>
            <p>Open the presenter app, choose up to three emoji and press start. It gives you a short code.</p>
          </div>
          <div class="card glass">
            <span class="step-number">2</span>
            <h3>Share the code</h3>
            <p>Show it on a slide. People open plodo.io on their phones and type it in.</p>
          </div>
          <div class="card glass">
            <span class="step-number">3</span>
            <h3>Keep talking</h3>
            <p>Each tap floats across your screen as an emoji, and the counts update as you go.</p>
          </div>
        </div>
      </div>
    </section>

    <section id="features" class="section">
      <div class="container">
        <h2 class="section-title">What it does</h2>
        <div class="grid is-4">
          <feature-tile title="Immediate" bodyText="Taps appear on your screen almost at once, so a reaction lands while the moment is still happening." icon="⚡" />
          <feature-tile title="Over your slides" bodyText="The emoji float above Keynote or PowerPoint. Your slides keep the focus and the clicks." icon="✨" />
          <feature-tile title="Light on your computer" bodyText="It does nothing while idle. When many taps arrive at once it shows fewer emoji instead of slowing your slideshow." icon="🍃" />
          <feature-tile title="Free and open source" bodyText="There are no accounts and no tracking. The code is on GitHub." icon="❤️" />
        </div>
      </div>
    </section>

    <section class="section">
      <div class="container">
        <div class="showcase is-reverse">
          <div class="app-pair">
            <div class="appwin">
              <div class="appbar"><i></i><i></i><i></i><span>plodo</span></div>
              <img src="../assets/app-setup.png" alt="The plodo presenter app: choose up to three emoji and start a session" width="382" height="540" />
            </div>
            <div class="appwin">
              <div class="appbar"><i></i><i></i><i></i><span>plodo</span></div>
              <img src="../assets/app-session.png" alt="The plodo presenter app during a session, with live counts for three emoji" width="382" height="620" />
            </div>
          </div>
          <div>
            <span class="eyebrow">For the presenter</span>
            <h3>A small app that stays out of the way</h3>
            <p>Pick up to three emoji, press start, and put the code on a slide. The app sits in your menu bar or tray, counts the reactions, and draws them over Keynote or PowerPoint without taking focus or clicks.</p>
            <ul class="checks">
              <li>macOS and Windows</li>
              <li>Updates itself</li>
            </ul>
          </div>
        </div>
      </div>
    </section>

    <section class="section">
      <div class="container">
        <div class="showcase">
          <div>
            <span class="eyebrow">For your audience</span>
            <h3>Everyone joins from their phone</h3>
            <p>People type your code on plodo.io and get big emoji buttons. A tap goes straight to the presenter's screen, and the audience sees it there too.</p>
            <ul class="checks">
              <li>Works in any modern browser</li>
              <li>No account or sign-up</li>
            </ul>
          </div>
          <div class="audience-demo">
            <div class="device glass">
              <div class="phone-mock" aria-hidden="true">
                <p class="phone-title gradient-text">Send a reaction</p>
                <div class="vote-grid mini">
                  <span class="vote-button"><Emoji emoji="👍" size="1em" /></span>
                  <span class="vote-button"><Emoji emoji="❤️" size="1em" /></span>
                  <span class="vote-button"><Emoji emoji="🎉" size="1em" /></span>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
    </section>

    <section id="join" class="section">
      <div class="container">
        <div class="join-panel glass">
          <h2>Have a code?</h2>
          <p>Type it to join the session.</p>
          <SessionConnect />
        </div>
      </div>
    </section>

    <section id="faq" class="section">
      <div class="container">
        <h2 class="section-title">Frequently asked questions</h2>
        <faq />
      </div>
    </section>
  </div>
</template>

<script setup lang="ts">
import SessionConnect from "../components/SessionConnect.vue";
import FeatureTile from "../components/FeatureTile.vue";
import Faq from "../components/Faq.vue";
import Emoji from "../components/Emoji.vue";
import DownloadButtons from "../components/DownloadButtons.vue";

defineProps<{ id?: string }>();
</script>

<style scoped>
.phone-title {
  font: 700 1.4rem var(--font-display);
  text-align: center;
  margin: 0.75rem 0 1rem;
}
.phone-mock {
  padding: 0.5rem 0.5rem 1rem;
}
.app-pair {
  display: flex;
  gap: 1.25rem;
  justify-content: center;
  align-items: flex-start;
}
.appwin {
  width: min(47%, 260px);
  border-radius: 12px;
  overflow: hidden;
  background: #fafafa;
  box-shadow: 0 18px 50px -14px rgba(20, 20, 90, 0.4), 0 0 0 1px rgba(20, 20, 90, 0.14);
}
.appwin:last-child {
  margin-top: 2.5rem;
}
.appwin img {
  display: block;
  width: 100%;
  height: auto;
}
.appbar {
  height: 24px;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 0 10px;
  background: #ececef;
  border-bottom: 1px solid #d6d6db;
  font-size: 11px;
  color: #555;
}
.appbar i {
  width: 9px;
  height: 9px;
  border-radius: 50%;
  background: #ff5f57;
}
.appbar i:nth-child(2) {
  background: #febc2e;
}
.appbar i:nth-child(3) {
  background: #28c840;
}
.appbar span {
  margin: 0 auto;
  padding-right: 42px;
  font-weight: 600;
}
.vote-grid.mini {
  grid-template-columns: repeat(3, 1fr);
  gap: 0.6rem;
}
.vote-grid.mini .vote-button {
  min-height: 0;
  font-size: 2rem;
  cursor: default;
}
.vote-grid.mini .vote-button:hover {
  transform: none;
}
</style>
