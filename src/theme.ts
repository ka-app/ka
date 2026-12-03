import { ref } from "vue";

// Préférence d'affichage seulement : elle reste sur cet ordinateur, hors du coffre.
function saved() {
  try {
    return localStorage.getItem("coffre-theme") === "light";
  } catch {
    return false;
  }
}
export const light = ref(saved());
export function applyTheme() {
  document.documentElement.dataset.theme = light.value ? "light" : "dark";
}
export function toggleTheme() {
  light.value = !light.value;
  applyTheme();
  try {
    localStorage.setItem("coffre-theme", light.value ? "light" : "dark");
  } catch {
    // Sans stockage, le choix vaut jusqu'à la fermeture.
  }
}
