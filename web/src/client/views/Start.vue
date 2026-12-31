<template>
  <!-- A direct link (/start/<code>, also the QR code) is for the audience: it joins by itself. -->
  <JoinLink v-if="id" :id="id" />

  <div v-else>
    <section id="home" class="hero">
      <div class="container hero-grid">
        <div class="hero-copy">
          <span class="eyebrow">For talks in the room and online</span>
          <h1>Feel the room react, <span class="gradient-text">right on your slides</span></h1>
          <p class="hero-lede">
            You know the emoji reactions in Teams and Zoom. plodo puts them on your slides. People tap an emoji on their phone and it
            floats over your presentation, on the big screen in the room and on the call too if you share your entire screen.
          </p>
          <div class="hero-actions">
            <download-buttons />
          </div>
          <p class="fine-print">Free and <a href="https://github.com/plodo-io/plodo">open source</a>, for macOS and Windows. Your audience only needs a browser.</p>
        </div>
        <div class="stage">
          <div class="screen glass">
            <img src="../assets/presentation.jpg" alt="A presentation slide with hearts, party poppers, claps and thumbs-up floating over it, sent by the audience" width="1600" height="1000" />
          </div>
          <!-- The audience's page as it is (views/Session.vue), small: the title, one wide button for each emoji, the code. -->
          <div class="device is-phone" aria-hidden="true">
            <div class="phone-mock">
              <p class="phone-title">Tap to react</p>
              <span class="phone-button"><Emoji emoji="❤️" size="1em" /></span>
              <span class="phone-button"><Emoji emoji="😂" size="1em" /></span>
              <span class="phone-button"><Emoji emoji="👏" size="1em" /></span>
              <p class="phone-foot">Session <span>ZIT-JH7</span></p>
            </div>
          </div>
        </div>
      </div>
    </section>

    <section id="reactions" class="section">
      <div class="container">
        <h2 class="section-title">A heart from the third row</h2>
        <p class="section-lede">
          When someone taps a heart, it pops up at the edge of your slide and drifts upward like a bubble, and the edge of the screen
          glows in its colour for a moment. After a good line you get a whole cluster of them. They keep to the edge so they don't
          cover what's on the slide. Try it with the buttons below.
        </p>
        <ReactionDemo />
      </div>
    </section>

    <section id="where" class="section">
      <div class="container">
        <h2 class="section-title">It began online and now works in the room too</h2>
        <div class="grid is-3">
          <feature-tile
            title="In the room"
            bodyText="The emoji show on the projector or the big screen along with your slides, so the whole room sees them."
            icon="🎤"
          />
          <feature-tile
            title="On a call"
            bodyText="In Teams, Zoom or another meeting app, share your entire screen and the emoji go out with your slides. If you share only a window, they are left out."
            icon="💻"
          />
          <feature-tile
            title="Both at once"
            bodyText="People in the seats and people on the call join with the same code, and their reactions land on the same slides."
            icon="🤝"
          />
        </div>
      </div>
    </section>

    <section id="how" class="section">
      <div class="container">
        <h2 class="section-title">It starts with a code on your slide</h2>
        <ExplainerVideo />
        <div class="grid is-3">
          <div class="card glass">
            <span class="step-number">1</span>
            <h3>Start a session</h3>
            <p>Choose up to three emoji in the presenter app and press start. You get a short code and a QR code.</p>
          </div>
          <div class="card glass">
            <span class="step-number">2</span>
            <h3>Share the code</h3>
            <p>Put it on a slide. People scan it, or type it in at plodo.io. They don't install anything or sign up.</p>
          </div>
          <div class="card glass">
            <span class="step-number">3</span>
            <h3>Keep talking</h3>
            <p>Carry on with your talk. The reactions appear on your slides as they come in.</p>
          </div>
        </div>
      </div>
    </section>

    <section class="section">
      <div class="container">
        <div class="showcase is-reverse">
          <div class="app-pair">
            <div class="appwin">
              <div class="appbar"><i></i><i></i><i></i><span>plodo</span></div>
              <img src="../assets/app-session.png" alt="The plodo presenter app during a talk: a count and a timeline for each reaction" width="382" height="620" />
            </div>
            <div class="appwin">
              <div class="appbar"><i></i><i></i><i></i><span>plodo</span></div>
              <img src="../assets/app-recap.png" alt="The plodo presenter app after a talk: a card with the total, the timeline and the loudest moment" width="382" height="620" />
            </div>
          </div>
          <div>
            <span class="eyebrow">The presenter app</span>
            <h3>It leaves your slideshow alone</h3>
            <p>
              plodo sits in the macOS menu bar or the Windows system tray. The emoji float above Keynote or PowerPoint, and every click and
              key press still goes to your slides.
            </p>
            <p>While you talk, the app counts the reactions. Afterwards it shows the totals and the moments that drew the most.</p>
          </div>
        </div>
      </div>
    </section>

    <section id="join" class="section">
      <div class="container">
        <div class="join-panel glass">
          <h2>Have a code?</h2>
          <SessionConnect />
        </div>
      </div>
    </section>

    <section id="faq" class="section">
      <div class="container">
        <h2 class="section-title">Before you try it on a real audience</h2>
        <faq />
      </div>
    </section>

    <section id="background" class="section">
      <div class="container background">
        <h2 class="section-title">First written by hand, in 2019</h2>
        <p>
          Lars Baunwall started plodo in 2019 and wrote the first version by hand (pre-AI!). Through the COVID-19 years, when talks moved
          online, it was a new way for a speaker and an audience to connect, before Teams, Zoom and the others all had reactions. Today's
          app is a rewrite, done with help from AI.
        </p>
      </div>
    </section>
  </div>
</template>

<script setup lang="ts">
import SessionConnect from "../components/SessionConnect.vue";
import JoinLink from "../components/JoinLink.vue";
import FeatureTile from "../components/FeatureTile.vue";
import Faq from "../components/Faq.vue";
import Emoji from "../components/Emoji.vue";
import DownloadButtons from "../components/DownloadButtons.vue";
import ExplainerVideo from "../components/ExplainerVideo.vue";
import ReactionDemo from "../components/ReactionDemo.vue";

defineProps<{ id?: string }>();
</script>

<style scoped>
.phone-mock {
  display: grid;
  gap: 0.45rem;
  padding: 1.1rem 0.7rem 0.8rem;
}
.phone-title {
  margin: 0 0 0.25rem;
  font: 700 1.05rem var(--font-display);
  text-align: center;
  color: var(--accent);
}
.phone-button {
  display: grid;
  place-items: center;
  height: 3rem;
  border: 1px solid var(--hairline);
  border-radius: 12px;
  background: var(--field);
  font-size: 1.75rem;
}
.phone-foot {
  margin: 0.3rem 0 0;
  font-size: 0.62rem;
  text-align: center;
  color: var(--ink-faint);
}
.phone-foot span {
  font-family: var(--font-mono);
  font-weight: 700;
  letter-spacing: 0.06em;
  color: var(--ink);
}
.background p {
  max-width: 40rem;
  margin: 1rem auto 0;
  text-align: center;
  color: var(--ink-soft);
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
  box-shadow: 0 18px 50px -14px rgba(0, 0, 80, 0.35), 0 0 0 1px rgba(0, 0, 80, 0.12);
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
</style>
