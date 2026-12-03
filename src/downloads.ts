import { ref } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { call } from "./api";
import { t, errorText } from "./i18n";

export const transfer = ref<{
  key: string;
  step: number;
  count: number;
  pct: number;
}>();
export const transferResult = ref("");
export const transferRevision = ref(0);
export async function downloadPacks(key?: string) {
  if (transfer.value) return;
  transfer.value = { key: key ?? "", step: 1, count: 1, pct: 0 };
  transferResult.value = "";
  const listeners: UnlistenFn[] = [];
  try {
    listeners.push(
      await listen<{ key: string; step: number; count: number }>(
        "pack-step",
        ({ payload }) => {
          transfer.value = { ...payload, pct: 0 };
        },
      ),
    );
    listeners.push(
      await listen<{ key: string; done: number; total: number }>(
        "download",
        ({ payload }) => {
          if (transfer.value?.key === payload.key)
            transfer.value.pct = Math.round(
              (100 * payload.done) / payload.total,
            );
        },
      ),
    );
    await call(key ? "install" : "install_all", key ? { key } : {});
    transferResult.value = key
      ? t("models.packReady")
      : t("models.allInstalled");
  } catch (e) {
    transferResult.value = errorText(e);
  } finally {
    listeners.forEach((stop) => stop());
    transfer.value = undefined;
    transferRevision.value++;
  }
}
