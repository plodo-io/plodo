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
    text: "Yes, when you share your entire screen. The emoji are drawn on your screen, on top of your slides, so they are part of what you share. If you share only a window, the people on the call do not see them. plodo is not an add-in for the meeting app: it runs on your computer, and your audience reacts in the browser.",
  },
  {
    title: "What does my audience need?",
    text: "A phone, tablet or laptop with a browser. They scan the QR code, or open plodo.io and type the code into the <a href='#/start' data-scroll='join'>join box</a>. There is nothing to install and no account.",
  },
  {
    title: "Does it work with Keynote and PowerPoint?",
    text: "The emoji float above your slideshow and leave focus and clicks alone. We have tested it with Keynote and PowerPoint on macOS.",
  },
  {
    title: "Will it slow down my slideshow?",
    text: "It does nothing while idle. When many taps arrive at once it shows fewer emoji instead of slowing your slides.",
  },
  {
    title: "macOS will not open the app. What do I do?",
    text: "plodo is not signed with an Apple Developer ID yet, so macOS asks you to confirm the first start. Drag plodo to Applications and open it; when macOS says it cannot verify it, click Done. Then open System Settings, Privacy &amp; Security, scroll down to &ldquo;plodo was blocked&rdquo; and click Open Anyway. You do this once: later updates are fetched by the app itself. On Windows, SmartScreen may show &ldquo;Windows protected your PC&rdquo;: click More info, then Run anyway.",
  },
  {
    title: "What happens to the data?",
    text: "There are no accounts and no tracking. The service passes each reaction on to the presenter's app and does not store it, or who is in the audience. The <a href='#/privacy'>privacy policy</a> has the details.",
  },
  {
    title: "What does it cost?",
    text: "Nothing. plodo is <a href='https://github.com/plodo-io/plodo'>open source</a>. Bug reports, feature requests and pull requests are welcome on <a href='https://github.com/plodo-io/plodo/issues'>GitHub</a>.",
  },
];
</script>
