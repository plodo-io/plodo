<template>
  <!--
    The one-minute explainer (source and how to render it: web/design/explainer). It has a narrator and music. Without sound it
    still tells its story: the picture carries short captions, and the narrator's words are a captions track (not on by default:
    the picture has text already). Nothing is fetched before someone presses play (preload="none"): the page shows only the poster.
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
        aria-label="How plodo works: a one-minute video with narration and captions"
      >
        <source :src="video" type="video/mp4" />
        <track kind="captions" srclang="en" label="English" :src="captions" />
        <a :href="video">Download the video (MP4)</a>
      </video>
    </div>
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
  background: #f4f8ff;
}
</style>
