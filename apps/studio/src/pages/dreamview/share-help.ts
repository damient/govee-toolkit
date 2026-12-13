// The dialog that tells why this browser cannot share its screen yet, and how to get there.

import { ask } from "../../components/modal/modal.ts";
import { LOCK, MAXIMIZE } from "../../components/icon/icon.ts";
import { t } from "../../core/i18n.ts";
import { server } from "../../core/prefs.ts";

/** The address of this page over the HTTPS listener of the server, or `null` when the server has none. */
function secureUrl(): string | null {
  const port = server()?.https;
  if (typeof port !== "number") return null;
  const url = new URL(location.href);
  url.protocol = "https:";
  url.port = port === 443 ? "" : String(port);
  return url.href;
}

/** Explain how to share the screen of this browser. Over HTTPS, the button opens the page there. */
export async function shareHelp(): Promise<void> {
  if (window.isSecureContext) {
    await ask({
      icon: MAXIMIZE,
      title: t("dreamview.share.device.title"),
      body: t("dreamview.share.device.body"),
      actions: [{ label: t("dreamview.share.ok"), value: null }],
    });
    return;
  }
  const url = secureUrl();
  if (url === null) {
    await ask({
      icon: LOCK,
      title: t("dreamview.share.https.title"),
      body: t("dreamview.share.none.body"),
      actions: [{ label: t("dreamview.share.ok"), value: null }],
    });
    return;
  }
  const open = await ask({
    icon: LOCK,
    title: t("dreamview.share.https.title"),
    body: t("dreamview.share.https.body"),
    actions: [
      { label: t("dreamview.share.later"), value: false },
      { label: t("dreamview.share.open"), value: true, primary: true },
    ],
  });
  if (open) location.href = url;
}
