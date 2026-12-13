import "./title.css";
import { t } from "../../core/i18n.ts";
import { BACK, icon } from "../icon/icon.ts";
import { type PageId, pageIcon } from "../icon/pages.ts";


/** Enter leaves the field. */
export interface TitleEdit {
  label: string;
  maxLength: number;
  input: (value: string, field: HTMLInputElement) => void;
  blur?: (field: HTMLInputElement) => void;
}

export interface Title {
  text: string;
  /** The path of the back link, on the left of the title. */
  back?: string;
  page?: PageId;
  /** The content on the right: steps, buttons. */
  end?: Node[];
  edit?: TitleEdit;
}

function field(text: string, edit: TitleEdit): HTMLInputElement {
  const input = document.createElement("input");
  input.className = "page-title title-input";
  input.value = text;
  input.maxLength = edit.maxLength;
  input.setAttribute("aria-label", edit.label);
  input.addEventListener("input", () => {
    edit.input(input.value, input);
  });
  input.addEventListener("keydown", (event) => {
    if (event.key === "Enter") input.blur();
  });
  input.addEventListener("blur", () => {
    edit.blur?.(input);
  });
  return input;
}

export function title(head: Title): HTMLElement {
  const row = document.createElement("header");
  row.className = "page-head";
  if (head.back !== undefined) {
    const back = document.createElement("a");
    back.className = "icon-button page-back";
    back.href = head.back;
    back.setAttribute("aria-label", t("title.back"));
    back.title = t("title.back");
    back.append(icon(BACK));
    row.append(back);
  }
  if (head.edit === undefined) {
    const h1 = document.createElement("h1");
    h1.className = "page-title";
    if (head.page !== undefined) h1.append(pageIcon(head.page));
    h1.append(head.text);
    row.append(h1);
  } else row.append(field(head.text, head.edit));
  if (head.end !== undefined && head.end.length > 0) {
    const end = document.createElement("div");
    end.className = "page-end";
    end.append(...head.end);
    row.append(end);
  }
  return row;
}
