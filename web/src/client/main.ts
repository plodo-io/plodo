import { createApp } from "vue";
import { createPinia } from "pinia";
import App from "./App.vue";
import { createAppRouter } from "./router";
import { followHashLinks, forwardHashLink } from "./router/forward-hash-link";
import "./styles/plodo.css";

const app = createApp(App);
app.use(createPinia());
// Before the router is created, which reads the address.
forwardHashLink();
const router = createAppRouter();
followHashLinks(router);
app.use(router);
app.mount("#app");

console.log(
  `Welcome to plodo ❤\nThis is version ${import.meta.env.VITE_APP_VERSION || "dev"} of plodo\nHave a look at the source at https://github.com/plodo-io/plodo`,
);
