// Load the command menu and its scorer on the first search interaction.
const platform = navigator.userAgentData?.platform ?? navigator.platform ?? navigator.userAgent;
const shortcut = /Mac|iPhone|iPad|iPod/i.test(platform) ? '⌘ K' : 'Ctrl K';
for (const hint of document.querySelectorAll('[data-command-key]')) hint.textContent = shortcut;

let bar;
let loading;
let pageGeneration = 0;
const firstInteraction = new AbortController();
function openSearch(query) {
  if (bar) {
    bar.open({query});
    return;
  }
  const generation = pageGeneration;
  loading ??= import('./search-dialog.js').then(module => {
    bar = module.bar;
    firstInteraction.abort(); // Qikbar now owns the page's clicks and shortcuts.
    if (generation === pageGeneration) bar.open({query});
  }).catch(error => {
    loading = undefined;
    console.error('Could not load Ferravex search', error);
  });
}

function isShortcut(event) {
  return !event.defaultPrevented && !event.isComposing && !event.altKey && !event.shiftKey
    && event.metaKey !== event.ctrlKey && (event.code === 'KeyK' || event.key?.toLowerCase() === 'k');
}

const initialEvents = {capture: true, signal: firstInteraction.signal};
document.addEventListener('click', event => {
  const trigger = event.target?.closest?.('[data-qikbar-open]');
  if (!trigger || (trigger.dataset.qikbarOpen && trigger.dataset.qikbarOpen !== 'ferravex-search')) return;
  event.preventDefault();
  openSearch(trigger.dataset.qikbarQuery);
}, initialEvents);
document.addEventListener('keydown', event => {
  if (!isShortcut(event)) return;
  event.preventDefault();
  openSearch();
}, initialEvents);

if (document.body.dataset.ferravexApi !== undefined) {
  const trigger = document.createElement('button');
  trigger.className = 'ferravex-api-search';
  trigger.dataset.qikbarOpen = '';
  trigger.type = 'button';
  trigger.textContent = `Search Ferravex  ${shortcut}`;
  trigger.setAttribute('aria-label', 'Search all Ferravex docs, examples and API');
  document.body.append(trigger);

  document.addEventListener('keydown', event => {
    if (bar?.isOpen && event.key === 'Escape') {
      event.preventDefault();
      event.stopImmediatePropagation();
      bar.close();
    }
  }, true);
}
window.addEventListener('pagehide', () => {
  pageGeneration++;
  bar?.close();
});

// A game iframe has its own document and cannot bubble its hotkey to the page.
function frameKey(event) {
  if (!isShortcut(event)) return;
  event.preventDefault();
  event.stopImmediatePropagation();
  if (bar) bar.toggle();
  else openSearch();
}
function connectFrame(frame) {
  if (frame instanceof HTMLIFrameElement && frame.closest('.player')) {
    frame.contentDocument?.addEventListener('keydown', frameKey, true);
  }
}
document.addEventListener('load', event => connectFrame(event.target), true);
document.querySelectorAll('.player iframe').forEach(connectFrame);
