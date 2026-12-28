import { createApp } from "vue";
import { createPinia } from "pinia";
import App from "./App.vue";
import { createAppRouter } from "./router";
import { followHashLinks, forwardHashLink } from "./router/forward-hash-link";
import { createRecovery } from "./lib/recover";
import "./styles/plodo.css";

const root = document.querySelector("#app")!;
const app = createApp(App);
// Read before Vue replaces it.
const recover = createRecovery(root, root.innerHTML);
app.config.errorHandler = (error) => void recover(error);
app.use(createPinia());
// Before the router is created, which reads the address.
forwardHashLink();
const router = createAppRouter();
followHashLinks(router);
app.use(router);
app.mount(root);

console.log(
  `Welcome to plodo ❤\nThis is version ${import.meta.env.VITE_APP_VERSION || "dev"} of plodo\nHave a look at the source at https://github.com/plodo-io/plodo`,
);
