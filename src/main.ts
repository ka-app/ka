import { createApp } from "vue";
// L’axe de taille optique garde la largeur d’un libellé quand il s’épaissit.
import "@fontsource-variable/inter/opsz.css";
import App from "./App.vue";
import { applyTheme } from "./theme";
import "./style.css";
import "./workspace.css";
import "./voice.css";
import "./controls.css";
import "./fluid.css";
import "./icons-motion.css";
import "./theme-glass.css";
import { tooltips, vFluid } from "./fluid";
window.addEventListener("contextmenu", event => event.preventDefault());
applyTheme();
createApp(App).directive("fluid", vFluid).mount("#app");
tooltips();
