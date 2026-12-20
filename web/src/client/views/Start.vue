<template>
  <div>
    <section id="home" class="hero">
      <div class="container hero-grid">
        <div>
          <span class="eyebrow">For talks, lectures and meetups</span>
          <h1>See your audience <span class="gradient-text">react as you speak</span></h1>
          <p class="hero-lede">
            People tap an emoji on their phones. It appears on your slides while you are still talking, and everyone in the room sees it.
          </p>
          <div class="hero-actions">
            <download-buttons />
          </div>
          <p class="fine-print">Free and <a href="https://www.github.com/larsbaunwall/plodo">open source</a>. Your audience joins in the browser, without an app or an account.</p>
        </div>
        <div class="stage" aria-hidden="false">
          <div class="device glass is-back"><img src="../assets/app-setup.png" alt="" width="354" height="634" /></div>
          <div class="device glass">
            <img src="../assets/app-session.png" alt="The plodo presenter app showing live reaction counts for three emoji" width="354" height="634" />
          </div>
          <ReactionsDemo />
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
          <SessionConnect :id="id" />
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
import ReactionsDemo from "../components/ReactionsDemo.vue";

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
