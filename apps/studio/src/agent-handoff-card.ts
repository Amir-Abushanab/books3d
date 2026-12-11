/**
 * A one-time card pointing out that the book on screen can be handed straight to a coding agent.
 *
 * It docks at the stage's bottom-right corner, over the bar of buttons and clear of the panel.
 * Copying leaves it up (the button's own "Copied" is the feedback); only the close button dismisses
 * it, and that sticks. The same button is always in the panel's Share section, so nothing is lost once
 * the card is gone. Styles: studio.css.
 */
import { createAgentCopyButton } from "./agent-copy-button.ts";

const DISMISS_KEY = "books3d-studio:agent-card-dismissed";

/** localStorage throws in some partitioned or private contexts; never let that break the studio. */
function isDismissed(): boolean {
  try {
    return localStorage.getItem(DISMISS_KEY) === "1";
  } catch {
    return false;
  }
}
function rememberDismissed(): void {
  try {
    localStorage.setItem(DISMISS_KEY, "1");
  } catch {
    // Storage unavailable: the card comes back next session.
  }
}

/** Mounts the card unless it was dismissed before. `getBrief` is read on click. */
export function mountAgentHandoffCard(parent: HTMLElement, getBrief: () => string): void {
  if (isDismissed()) return;

  const el = document.createElement("aside");
  el.className = "b3-agent-card";
  el.setAttribute("aria-label", "Hand this book to a coding agent");

  const title = document.createElement("h3");
  title.textContent = "Building with an AI agent?";
  const body = document.createElement("p");
  body.textContent = "Copy this book plus the @books3d setup guide as one prompt. Paste it into your agent and it can put the book into your app.";

  const close = document.createElement("button");
  close.type = "button";
  close.className = "b3-agent-x";
  close.setAttribute("aria-label", "Dismiss");
  close.textContent = "✕";
  close.addEventListener("click", () => {
    rememberDismissed();
    el.classList.add("leaving");
    window.setTimeout(() => el.remove(), 220);
  });

  el.append(close, title, body, createAgentCopyButton(getBrief));
  parent.appendChild(el);
}
