<template>
  <!--
    The one-minute explainer (source and how to render it: web/design/explainer). It has no sound and carries its own captions.
    Nothing of the file is fetched before someone presses play (preload="none"): the page shows only the poster.
  -->
  <figure class="explainer">
    <div class="explainer-frame glass">
      <video
        controls
        playsinline
        preload="none"
        :poster="poster"
        width="1920"
        height="1080"
        aria-label="How plodo works: a one-minute video without sound. The text under it says what it shows."
      >
        <source :src="video" type="video/mp4" />
        <a :href="video">Download the video (MP4)</a>
      </video>
    </div>
    <figcaption>
      <p class="explainer-note">How plodo works, in one minute. The video has no sound.</p>
      <details class="explainer-text">
        <summary>Read what the video shows</summary>
        <ol>
          <li>You are giving a talk, and you cannot tell what the room thinks.</li>
          <li><strong>Start a session.</strong> Open the presenter app, choose up to three emoji and press start. The app shows a short code and a QR code.</li>
          <li><strong>Share the code.</strong> Show it on a slide. People open plodo.io on their phones and type it in. They need no app and no account.</li>
          <li><strong>Keep talking.</strong> Each tap floats across your screen as an emoji, above Keynote or PowerPoint. Your slides keep the focus and the clicks.</li>
          <li>The app counts the reactions as you go, and after the talk it shows the totals and the biggest moments.</li>
          <li>plodo is free and open source, for macOS and Windows.</li>
        </ol>
      </details>
    </figcaption>
  </figure>
</template>

<script setup lang="ts">
// Not a hashed asset: /media is the one place where the Worker answers byte ranges, which Safari needs to play a video.
const video = "/media/explainer.mp4";
import poster from "../assets/explainer-poster.jpg";
</script>

<style scoped>
.explainer {
  max-width: 54rem;
  margin: 0 auto calc(var(--gap) * 1.5);
}
.explainer-frame {
  padding: 0.4rem;
  border-radius: var(--radius-md);
}
.explainer video {
  display: block;
  width: 100%;
  height: auto;
  aspect-ratio: 16 / 9;
  border-radius: calc(var(--radius-md) - 0.4rem);
  /* the page colour of the film, so that nothing flashes before the poster is there */
  background: #f5f7ff;
}
.explainer figcaption {
  margin-top: 0.8rem;
  text-align: center;
  font-size: 0.95rem;
  color: var(--ink-faint);
}
.explainer-note {
  margin: 0;
}
.explainer-text summary {
  display: inline-block;
  padding: 0.5rem 0.75rem;
  border-radius: var(--radius-sm);
  color: var(--accent);
  font-weight: 600;
  cursor: pointer;
}
.explainer-text ol {
  max-width: 40rem;
  margin: 0.5rem auto 0;
  padding-left: 1.4rem;
  text-align: left;
  color: var(--ink-soft);
  line-height: 1.55;
}
.explainer-text li + li {
  margin-top: 0.45rem;
}
.explainer-text strong {
  color: var(--ink);
}
</style>
