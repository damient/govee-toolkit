import { type StageFavorite, loadStageFavorites, pressStageScene, setStageFavorite } from "../../core/stage-favorites.ts";
import { EDIT, STAGE, STAR, icon } from "../../components/icon/icon.ts";
import { MUSIC, actions, card, nameEnd } from "../library/cards.ts";
import { faultToast } from "../../components/toast/toast.ts";
import { go } from "../../core/router.ts";
import { liveHref } from "../stage/paths.ts";
import { markStageScene } from "../library/active.ts";
import { element } from "../../core/dom.ts";
import { seededArt } from "../../components/scene-art/scene-art.ts";
import { t } from "../../core/i18n.ts";

/** The Stage icon at the end of the name, and the note when the scene has music. */
function marks(item: StageFavorite): HTMLElement {
  const end = element("span", "library-marks");
  const stage = icon(STAGE);
  stage.setAttribute("aria-label", t("nav.stage"));
  end.append(stage);
  if (item.track !== null) {
    const note = icon(MUSIC);
    note.setAttribute("aria-label", t("scene.music"));
    end.append(note);
  }
  return end;
}

async function unfavor(item: StageFavorite): Promise<void> {
  try {
    await setStageFavorite(item.track, item.id, false);
    await loadStageFavorites();
  } catch (failure) {
    faultToast(failure, item.name);
  }
}

/** The card of a favorite Stage scene on Home: a click plays it, a second click pauses or resumes it. */
export function stageFavoriteCard(item: StageFavorite): HTMLLIElement {
  const open = (): void => {
    go(liveHref(item.room, { track: item.track, scene: item.id }));
  };
  const edit = { text: t("scene.edit"), icon: EDIT, run: open };
  const remove = { text: t("scene.favorite.remove"), icon: STAR, run: () => void unfavor(item) };
  const run = { label: t("library.play.name", { name: item.name }), run: () => pressStageScene(item) };
  // The picture of the card on the Stage page.
  const art = seededArt((item.track ?? "") + item.id);
  const node = card(art, item.name, "", actions(item.name, edit, remove), run);
  nameEnd(node, marks(item));
  markStageScene(node, item.track, item.id);
  return node;
}
