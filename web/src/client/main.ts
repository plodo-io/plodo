import { createApp } from "vue";
import { createPinia } from "pinia";
import App from "./App.vue";
import { createAppRouter } from "./router";
import { redirectLegacyPath } from "./bootstrap";
import "./styles/plodo.css";

redirectLegacyPath();

const app = createApp(App);
app.use(createPinia());
app.use(createAppRouter());
app.mount("#app");

console.log(
  `Welcome to plodo ❤\nThis is version ${import.meta.env.VITE_APP_VERSION || "dev"} of plodo\nHave a look at the source at https://www.github.com/larsbaunwall/plodo`,
);
