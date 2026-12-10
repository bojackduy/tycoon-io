(() => {
  "use strict";

  const { names, tokens, defaultPlayers } = globalThis.MonopolyData;
  const engine = globalThis.Monopoly;
  const bot = globalThis.MonopolyBot;
  const view = globalThis.MonopolyView;
  const dialogs = globalThis.MonopolyDialogs;
  const { q } = view;
  const dialog = q("#dialog");
  const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)");
  const saveKey = "monopoly-atlantic-v1";
  const phases = ["opening", "roll", "jail", "utility", "purchase", "auction", "card", "debt", "trade", "transfer", "end", "won"];
  let game = load() ?? engine.createGame();
  let muted = read("monopoly-sound") !== "on";
  let audio;
  let busy = false;
  let botTimer;
  let opener;
  const windows = [];
  const assetMoves = ["build", "sell", "clear", "mortgage", "redeem"];

  function read(key) {
    try { return localStorage.getItem(key); } catch { return null; }
  }

  function store(key, value) {
    try { localStorage.setItem(key, value); } catch { /* The game stays playable in memory. */ }
  }

  function load() {
    try {
      const data = JSON.parse(read(saveKey));
      if (data?.version === 1 && phases.includes(data.phase) && data.players?.length >= 2 && data.players?.length <= 6
        && data.players[data.turn] && data.titles?.length === 40 && Array.isArray(data.history)
        && Array.isArray(data.queue) && Array.isArray(data.decks?.chance) && Array.isArray(data.decks?.chest)) return data;
    } catch {
      // An unreadable save does not prevent starting a game.
    }
    return null;
  }

  function persist() {
    store(saveKey, JSON.stringify(game));
  }

  function selectCamera(mode) {
    q("#board-frame").classList.toggle("flat", mode === "2d");
    document.querySelectorAll('[data-ui="camera"]').forEach((button) =>
      button.setAttribute("aria-pressed", button.dataset.mode === mode));
    store("monopoly-camera", mode);
  }

  function showSound() {
    const control = q("#sound");
    control.setAttribute("aria-pressed", !muted);
    q("use", control).setAttribute("href", muted ? "#i-mute" : "#i-volume");
  }

  function playSound(kind) {
    if (muted) return;
    const Context = globalThis.AudioContext || globalThis.webkitAudioContext;
    if (!Context) return;
    try {
      audio ??= new Context();
      if (audio.state === "suspended") void audio.resume().catch(() => {});
      const notes = kind === "dice" ? [125, 188, 150] : kind === "win" ? [392, 494, 587, 784] : [510, 660];
      notes.forEach((frequency, index) => {
        const start = audio.currentTime + index * (kind === "dice" ? .06 : .085);
        const voice = audio.createOscillator();
        const envelope = audio.createGain();
        voice.type = kind === "dice" ? "triangle" : "sine";
        voice.frequency.value = frequency;
        envelope.gain.setValueAtTime(.0001, start);
        envelope.gain.exponentialRampToValueAtTime(.12, start + .008);
        envelope.gain.exponentialRampToValueAtTime(.0001, start + .1);
        voice.connect(envelope).connect(audio.destination);
        voice.start(start);
        voice.stop(start + .105);
      });
    } catch {
      // Audio is optional on platforms where playback is unavailable.
    }
  }

  function scheduleBot() {
    clearTimeout(botTimer);
    if (busy || dialog.open || document.hidden || !engine.actor(game).bot) return;
    const decision = bot.choose(game);
    if (!decision) return;
    botTimer = setTimeout(() => {
      if (!busy && !dialog.open && !document.hidden) perform(decision, { automated: true });
    }, reducedMotion.matches ? 310 : 520);
  }

  function dialogState() {
    return windows.at(-1);
  }

  function showDialog({ focus = true } = {}) {
    const state = dialogState();
    const scroll = dialog.scrollTop;
    dialogs.render(dialog, state, game, windows.length > 1);
    if (!dialog.open) dialog.showModal();
    dialog.scrollTop = focus ? 0 : scroll;
    if (focus) q("#dialog-title", dialog).focus({ preventScroll: true });
    scheduleBot();
  }

  function getFocus(element) {
    if (!element) return null;
    return { element, ...element.dataset };
  }

  function restoreFocus(previous) {
    if (!previous) return;
    if (previous.element.isConnected && !previous.element.disabled) {
      previous.element.focus({ preventScroll: true });
      return;
    }
    const replacement = [...document.querySelectorAll("[data-ui], [data-action]")].find((element) =>
      !element.disabled && element.dataset.ui === previous.ui && element.dataset.action === previous.action
      && element.dataset.player === previous.player && element.dataset.tile === previous.tile);
    (replacement ?? q("#turn-panel .turn-title"))?.focus({ preventScroll: true });
  }

  function getDefaultOwner() {
    const actor = engine.actor(game);
    return !actor.bot && !actor.out ? actor.id : game.players.find((p) => !p.bot && !p.out)?.id ?? actor.id;
  }

  function openWindow(type, element) {
    const requested = element.dataset.player === undefined ? undefined : Number(element.dataset.player);
    const state = { type };
    if (type === "new") {
      state.count = game.players.length;
      state.settings = names.map((name, id) => {
        const previous = game.players[id] ?? defaultPlayers[id];
        return { name: previous?.name ?? name, bot: previous?.bot ?? true, token: previous?.token ?? id };
      });
    }
    if (type === "directory") state.filter = "all";
    if (type === "tile" || type === "clear-buildings") state.id = Number(element.dataset.tile);
    if (type === "manage") state.player = requested ?? getDefaultOwner();
    if (type === "clear-buildings") state.player = requested;
    if (type === "trade") {
      const eligible = engine.active(game).filter((p) => !p.bot && engine.canManage(game, p.id));
      state.from = eligible.find((p) => p.id === requested)?.id
        ?? eligible.find((p) => p.id === getDefaultOwner())?.id ?? eligible[0]?.id;
      if (state.from === undefined) return;
      state.to = engine.active(game).find((p) => p.id !== state.from)?.id;
      if (state.to === undefined) return;
    }
    if (!dialog.open) opener = getFocus(element);
    windows.push(state);
    showDialog();
  }

  function goBack() {
    if (windows.length > 1) {
      windows.pop();
      showDialog();
    } else dialog.close();
  }

  function perform(action, { automated = false, trigger } = {}) {
    if (busy) return false;
    const oldPhase = game.phase;
    const focus = getFocus(trigger);
    if (!engine.dispatch(game, action)) return false;
    const motion = game.motion;
    game.motion = null;
    persist();
    const rolls = ["start", "roll", "utility"].includes(action.type);
    if (rolls) playSound("dice");
    else if (game.phase === "won" && oldPhase !== "won") playSound("win");
    else if (["buy", "build", "card", "accept"].includes(action.type)) playSound("confirm");

    const finish = () => {
      busy = false;
      const panel = q("#turn-panel");
      panel.classList.remove("rolling");
      panel.removeAttribute("aria-busy");
      view.render(game, motion);
      if (dialog.open) {
        if (assetMoves.includes(action.type) && oldPhase === game.phase) {
          if (dialogState().type === "clear-buildings") windows.pop();
          if (dialogState().type === "manage") dialogState().message = game.history[0].text;
          showDialog({ focus: false });
          const replacement = [...dialog.querySelectorAll("[data-action]")].find((item) =>
            item.dataset.action === action.type && Number(item.dataset.tile) === action.id);
          (replacement ?? q("#dialog-title", dialog)).focus({ preventScroll: true });
        } else dialog.close();
      } else if (!automated && focus && (focus.element === document.activeElement || document.activeElement === document.body)) {
        const next = q("#turn-panel .turn-actions .button:not(:disabled), #turn-panel .turn-actions input") ?? q("#turn-panel .turn-title");
        next.focus({ preventScroll: true });
      }
      scheduleBot();
    };
    if (rolls && !reducedMotion.matches) {
      busy = true;
      q("#turn-panel").classList.add("rolling");
      q("#turn-panel").setAttribute("aria-busy", "true");
      setTimeout(finish, 265);
    } else finish();
    return true;
  }

  function readSetup(form, state) {
    const data = new FormData(form);
    state.settings.slice(0, state.count).forEach((_, id) => {
      state.settings[id] = { name: data.get(`name-${id}`), bot: data.get(`bot-${id}`) === "1", token: Number(data.get(`token-${id}`)) };
    });
  }

  function reconcileTokens(settings, count) {
    const used = new Set();
    for (const entry of settings.slice(0, count)) {
      if (used.has(entry.token)) entry.token = tokens.findIndex((_, id) => !used.has(id));
      used.add(entry.token);
    }
  }

  function changeSelect(event) {
    const control = event.target;
    const value = control.value;
    const select = control.dataset.select;
    if (!select) return;
    const state = dialogState();
    if (!state) return;
    if (select === "count" || select === "token") {
      const id = Number(control.dataset.player);
      const before = state.settings[id]?.token;
      readSetup(q("#setup-form", dialog), state);
      if (select === "count") state.count = Number(value);
      else {
        const other = state.settings.slice(0, state.count).find((entry, index) => index !== id && entry.token === Number(value));
        if (other) other.token = before;
      }
      reconcileTokens(state.settings, state.count);
    } else if (select === "directory") state.filter = value;
    else if (select === "assets") {
      state.player = Number(value);
      state.message = "";
    } else if (select === "trade-from") {
      state.from = Number(value);
      if (state.to === state.from) state.to = engine.active(game).find((p) => p.id !== state.from).id;
    } else if (select === "trade-to") state.to = Number(value);
    showDialog({ focus: false });
    const updated = [...dialog.querySelectorAll("[data-select]")].find((item) =>
      item.dataset.select === select && item.dataset.player === control.dataset.player);
    updated?.focus({ preventScroll: true });
  }

  function submit(event) {
    const form = event.target;
    if (!["bid-form", "setup-form", "trade-form"].includes(form.id)) return;
    event.preventDefault();
    if (busy) return;
    if (form.id === "bid-form") {
      const data = new FormData(form);
      perform({ type: "bid", amount: Number(data.get("amount")), target: Number(data.get("target")) }, { trigger: event.submitter });
      return;
    }
    const state = dialogState();
    const error = q("#form-error", dialog);
    if (form.id === "setup-form") {
      readSetup(form, state);
      const settings = state.settings.slice(0, state.count);
      if (settings.every((p) => p.bot)) {
        error.textContent = "Chọn ít nhất một người chơi thật.";
        return;
      }
      game = engine.createGame(settings);
      persist();
      view.render(game);
      dialog.close();
      return;
    }
    const data = new FormData(form);
    const side = (name) => ({
      cash: Number(data.get(`${name}-cash`)),
      titles: data.getAll(`${name}-title`).map(Number),
      cards: data.getAll(`${name}-card`),
    });
    const deal = { a: state.from, b: state.to, left: side("left"), right: side("right") };
    const invalid = engine.tradeError(game, deal);
    if (invalid) {
      error.textContent = invalid;
      return;
    }
    perform({ type: "offer", deal }, { trigger: event.submitter });
  }

  document.addEventListener("click", (event) => {
    const button = event.target.closest("button[data-ui], button[data-action]");
    if (!button || button.disabled || busy) return;
    const { ui, action, player, tile, mode } = button.dataset;
    if (action) {
      perform({ type: action, player: Number(player), id: Number(tile) }, { trigger: button });
    } else if (ui === "sound") {
      muted = !muted;
      store("monopoly-sound", muted ? "off" : "on");
      showSound();
      playSound("confirm");
    } else if (ui === "camera") selectCamera(mode);
    else if (ui === "close") dialog.close();
    else if (ui === "back") goBack();
    else {
      if (ui === "tile" && !dialog.open) view.makeTileTabStop(Number(tile));
      openWindow(ui, button);
    }
  });
  document.addEventListener("submit", submit);
  dialog.addEventListener("change", changeSelect);
  dialog.addEventListener("close", () => {
    windows.length = 0;
    restoreFocus(opener);
    opener = null;
    scheduleBot();
  });
  document.addEventListener("visibilitychange", scheduleBot);

  view.prepareBoard();
  selectCamera(read("monopoly-camera") === "2d" ? "2d" : "3d");
  showSound();
  view.render(game);
  scheduleBot();
})();
