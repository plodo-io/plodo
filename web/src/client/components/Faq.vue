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
    title: "How do I start?",
    text: "Download the <a href='https://github.com/larsbaunwall/plodo/releases/latest'>presenter app</a> for macOS or Windows and start a session. It shows a short code to put on your slide.",
  },
  {
    title: "How does my audience join?",
    text: "They open this page on a phone, tablet or laptop and type the code into the <a href='#/start' data-scroll='join'>join box</a>. They do not need an account or an app.",
  },
  {
    title: "Does it work with Keynote and PowerPoint?",
    text: "The emoji float above your slideshow and leave focus and clicks alone. We have tested it with Keynote and PowerPoint on macOS.",
  },
  {
    title: "Is it free?",
    text: "Yes. plodo is <a href='https://github.com/larsbaunwall/plodo'>open source</a>, and contributions are welcome.",
  },
  {
    title: "What happens to the data?",
    text: "This site has no accounts and no tracking. Reactions are not stored: they are passed to the presenter's screen and then gone. The <a href='#/privacy'>privacy policy</a> has the details.",
  },
  {
    title: "How do I ask for a feature?",
    text: "Open an issue on <a href='https://github.com/larsbaunwall/plodo/issues'>GitHub</a> or send a pull request.",
  },
  {
    title: "Who makes plodo?",
    text: "<a href='https://github.com/larsbaunwall'>Lars Baunwall</a>, in Denmark.",
  },
];
</script>
