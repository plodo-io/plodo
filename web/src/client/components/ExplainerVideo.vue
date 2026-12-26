<template>
  <!--
    The one-minute explainer (source and how to render it: web/design/explainer). It has a narrator and music. Without sound it
    still tells its story: the picture carries short captions. The narrator's words are a captions track (not on by default: the
    picture has text already) and are written out under the video (the same lines as design/explainer/narration.json; a test
    holds them together). Nothing is fetched before someone presses play (preload="none"): the page shows only the poster.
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
        aria-label="How plodo works: a one-minute video with a narrator and music. The text under it says what it shows and says."
      >
        <source :src="video" type="video/mp4" />
        <track kind="captions" srclang="en" label="English" :src="captions" />
        <a :href="video">Download the video (MP4)</a>
      </video>
    </div>
    <figcaption>
      <p class="explainer-note">How plodo works, in one minute. It has sound, and it works without.</p>
      <details class="explainer-text">
        <summary>Read what the video shows and says</summary>
        <ol>
          <li>You are giving a talk, and you cannot tell what the room thinks.</li>
          <li><strong>Start a session.</strong> Open the presenter app, choose up to three emoji and press start. The app shows a short code and a QR code.</li>
          <li><strong>Share the code.</strong> Show it on a slide. People open plodo.io on their phones and type it in. They need no app and no account.</li>
          <li><strong>Keep talking.</strong> Each tap floats across your screen as an emoji, above Keynote or PowerPoint. Your slides keep the focus and the clicks.</li>
          <li>The app counts the reactions as you go, and after the talk it shows the totals and the biggest moments.</li>
          <li>plodo is free and open source, for macOS and Windows.</li>
        </ol>
        <p class="explainer-said">What the narrator says:</p>
        <blockquote>
          <p>Giving a talk? It's hard to know how it's landing. plodo lets your audience show you, live, right on your slides.</p>
          <p>
            Start a session in the presenter app. Pick up to three emoji, and press start. You get a short code. Put it on a slide.
            Your audience opens plodo.io on their phones and types it in. No app, no account. Then they just tap.
          </p>
          <p>
            Every tap floats up over your slides as an emoji, while you keep talking. It floats above Keynote or PowerPoint, and
            your slides keep the focus. The app keeps count, so you can see which moments landed. And afterwards, you get a recap
            of the whole talk.
          </p>
          <p>plodo is free and open source, for Mac and Windows. Try it at plodo.io.</p>
        </blockquote>
      </details>
    </figcaption>
  </figure>
</template>

<script setup lang="ts">
// Not a hashed asset: /media is the one place where the Worker answers byte ranges, which Safari needs to play a video.
const video = "/media/explainer.mp4";
const captions = "/media/explainer.en.vtt";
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
.explainer-said {
  max-width: 40rem;
  margin: 1rem auto 0;
  text-align: left;
  font-weight: 600;
  color: var(--ink);
}
.explainer-text blockquote {
  max-width: 40rem;
  margin: 0.4rem auto 0;
  padding-left: 1rem;
  border-left: 2px solid var(--hairline);
  text-align: left;
  color: var(--ink-soft);
  line-height: 1.55;
}
.explainer-text blockquote p {
  margin: 0;
}
.explainer-text blockquote p + p {
  margin-top: 0.45rem;
}
.explainer-text li + li {
  margin-top: 0.45rem;
}
.explainer-text strong {
  color: var(--ink);
}
</style>
