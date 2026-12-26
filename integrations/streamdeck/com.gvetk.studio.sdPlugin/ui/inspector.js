const LINKS = {
  online: "Connected to Studio",
  offline: "Studio does not answer. Open Studio, then wait a few seconds.",
  code: "Studio asks for its access code.",
};

const byId = (id) => document.querySelector(`#${id}`);

/** The address that the plugin gave last. `null` before its first answer. */
let known = null;

function option(value, label) {
  const node = document.createElement("option");
  node.value = value;
  node.textContent = label;
  return node;
}

function group(label, scenes) {
  const node = document.createElement("optgroup");
  node.label = label;
  for (const scene of scenes) node.append(option(scene.key, scene.title === null ? scene.name : `${scene.title}: ${scene.name}`));
  return node;
}

function drawScenes(scenes, settings) {
  const select = byId("scene");
  // A new list under the pointer closes the open menu.
  const drawn = JSON.stringify([scenes, settings.scene]);
  if (select.dataset.drawn === drawn) return;
  select.dataset.drawn = drawn;
  const nodes = [option("", "Choose a scene")];
  const basic = scenes.filter((scene) => scene.kind === "basic");
  const stage = scenes.filter((scene) => scene.kind === "stage");
  if (basic.length > 0) nodes.push(group("Scenes", basic));
  if (stage.length > 0) nodes.push(group("Stage", stage));
  const chosen = settings.scene ?? "";
  // Studio can be closed, and the choice must stay.
  if (chosen !== "" && !scenes.some((scene) => scene.key === chosen)) nodes.push(option(chosen, settings.name ?? "Unknown scene"));
  select.replaceChildren(...nodes);
  select.value = chosen;
}

function drawLink(view) {
  const link = byId("link");
  link.className = view.link;
  link.textContent = LINKS[view.link] ?? "";
  byId("access").hidden = view.link !== "code";
  byId("problem").textContent = view.problem;
  if (known !== view.address) {
    known = view.address;
    byId("address").value = view.address;
    if (view.address !== "") byId("server").open = true;
  }
}

/** Stream Deck calls it when the pane opens. */
globalThis.connectElgatoStreamDeckSocket = (port, uuid, registerEvent, _info, actionInfo) => {
  const { action, payload } = JSON.parse(actionInfo);
  let settings = payload.settings ?? {};
  let scenes = [];
  const socket = new WebSocket(`ws://127.0.0.1:${port}`);
  const send = (event, body) => {
    socket.send(JSON.stringify({ event, context: uuid, action, payload: body }));
  };
  const save = (change) => {
    settings = { ...settings, ...change };
    send("setSettings", settings);
  };

  const name = action.slice(action.lastIndexOf(".") + 1);
  for (const node of document.querySelectorAll(".only")) node.classList.toggle("shown", node.dataset.action.split(" ").includes(name));
  for (const select of document.querySelectorAll("[data-setting]")) {
    const key = select.dataset.setting;
    if (settings[key] !== undefined) select.value = settings[key];
    select.addEventListener("change", () => {
      save({ [key]: select.value });
    });
  }
  byId("scene").addEventListener("change", (event) => {
    const key = event.target.value;
    save({ scene: key, name: scenes.find((scene) => scene.key === key)?.name ?? "" });
  });
  byId("address").addEventListener("change", (event) => {
    send("sendToPlugin", { address: event.target.value });
  });
  byId("code").addEventListener("input", (event) => {
    if (!/^\d{6}$/u.test(event.target.value)) return;
    send("sendToPlugin", { code: event.target.value });
    event.target.value = "";
  });
  drawScenes(scenes, settings);
  document.body.hidden = false;

  socket.addEventListener("open", () => {
    socket.send(JSON.stringify({ event: registerEvent, uuid }));
    send("sendToPlugin", {});
  });
  socket.addEventListener("message", (message) => {
    const { event, payload: view } = JSON.parse(message.data);
    if (event !== "sendToPropertyInspector") return;
    ({ scenes } = view);
    drawLink(view);
    drawScenes(scenes, settings);
  });
};
