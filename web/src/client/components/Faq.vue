<template>
  <div class="faq glass">
    <FaqItem
      v-for="(item, index) of items"
      :key="item.title"
      :title="item.title"
      :text="item.text"
      :open="openIndex === index"
      @toggle="openIndex = openIndex === index ? -1 : index"
    />
  </div>
</template>

<script setup lang="ts">
import { ref } from "vue";
import FaqItem from "./FaqItem.vue";

const openIndex = ref(0);
const items = [
  {
    title: "Does it work in Teams, Zoom and other online meetings?",
    text: "Yes, if you share your entire screen. The emoji are drawn on your screen on top of the slides, so they are part of what you share. If you share a single window, people on the call won't see them. plodo doesn't plug into the meeting app. It runs on your computer, and your audience uses a browser.",
  },
  {
    title: "What does my audience need?",
    text: "A phone, tablet or laptop with a browser. They scan the QR code, or open plodo.io and type the code into the <a href='/start' data-scroll='join'>join box</a>.",
  },
  {
    title: "Does it work with Keynote and PowerPoint?",
    text: "Yes. We have tested it with Keynote and PowerPoint on macOS.",
  },
  {
    title: "Will it slow down my slideshow?",
    text: "It does nothing while idle. When many taps arrive at once it shows fewer emoji instead of slowing your slides.",
  },
  {
    title: "Windows warns me about the app. What do I do?",
    text: "The installer is signed by thinkability ApS. While the app is new, SmartScreen may still show &ldquo;Windows protected your PC&rdquo;: click More info, check the publisher, then Run anyway. Later updates are fetched by the app itself.",
  },
  {
    title: "What happens to the data?",
    text: "There are no accounts. The service passes each reaction on to the presenter's app and records how plodo is used, without names. Presenters can choose to share usage data from the app as well. The <a href='/privacy'>privacy policy</a> has the details.",
  },
  {
    title: "What does it cost?",
    text: "Nothing. plodo is <a href='https://github.com/plodo-io/plodo'>open source</a>, and you can report bugs or ask for features on <a href='https://github.com/plodo-io/plodo/issues'>GitHub</a>.",
  },
];
</script>
