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
            The emoji reactions you know from Teams and Zoom, for any talk. Your audience taps on their phones and the emoji float over
            your presentation: on the big screen in the room, and on the call when you share your entire screen.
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
          <div class="device glass is-phone" aria-hidden="true">
            <div class="phone-mock">
              <p class="phone-title gradient-text">Tap to react</p>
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

    <section id="reactions" class="section">
      <div class="container">
        <h2 class="section-title">A heart from the third row</h2>
        <p class="section-lede">
          Someone taps a heart. It pops up at the edge of your slide, sways upward like a bubble and fades. A good line sends up a
          swarm. They stay at the edge, clear of your content. Switch on edge glow and the edge lights up in each emoji's colour. Go
          on, send one.
        </p>
        <ReactionDemo />
      </div>
    </section>

    <section id="where" class="section">
      <div class="container">
        <h2 class="section-title">Made for the call. Now for the room, too.</h2>
        <div class="grid is-3">
          <feature-tile
            title="In the room"
            bodyText="The emoji float over your slides on the projector or the big screen, so everyone sees the room react, not only you."
            icon="🎤"
          />
          <feature-tile
            title="On a call"
            bodyText="Presenting in Teams, Zoom or another meeting app? Share your entire screen and the emoji go out with your slides. If you share only a window, they are left out."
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
        <h2 class="section-title">A code on a slide is all it takes</h2>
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
            <p>Put it on a slide. People scan it, or type it in at plodo.io. There is nothing to install and no account.</p>
          </div>
          <div class="card glass">
            <span class="step-number">3</span>
            <h3>Keep talking</h3>
            <p>Each tap floats over your slides as an emoji. The app keeps count, and afterwards it shows you a recap.</p>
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
              <img src="../assets/app-recap.png" alt="The plodo presenter app after a talk: the totals and the biggest bursts" width="382" height="620" />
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
          online, it was a new way for a speaker and an audience to connect, before Teams, Zoom and the others all had reactions. The app
          you download today is a rewrite, this time with AI help.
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
.phone-title {
  font: 700 1.4rem var(--font-display);
  text-align: center;
  margin: 0.75rem 0 1rem;
}
.phone-mock {
  padding: 0.5rem 0.5rem 1rem;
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
  box-shadow: 0 18px 50px -14px rgba(15, 42, 110, 0.4), 0 0 0 1px rgba(15, 42, 110, 0.14);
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
